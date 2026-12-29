//! O plano de aposentadoria (RP8, RP9, RP11). Quem responde lê o total do
//! Wealth na hora e o passa ao RetirementPlan: ler outro Aggregate para
//! decidir é permitido; só o RetirementPlan é gravado.

use rust_decimal::Decimal;
use serde::Serialize;
use time::OffsetDateTime;
use wealth::{
    Money, Questionnaire, QuestionnaireInput, RepositoryError, RetirementPlan, RetirementPlanId,
    RetirementPlanRepository, WealthId, WealthRepository,
};

use crate::app::{App, AppError, two_places};
use crate::clock::Clock;
use crate::reactions::MAX_ATTEMPTS;
use crate::wealth_link::cents;

/// O que a tela envia: as 6 respostas. Percentuais em pontos (4 = 4%).
#[derive(Clone, Copy)]
pub struct RetirementQuestionnaireInput {
    pub current_age: u8,
    pub retirement_age: u8,
    /// Em reais de hoje.
    pub desired_monthly_income: Decimal,
    pub monthly_contribution: Decimal,
    pub annual_real_return: Decimal,
    pub withdrawal_rate: Decimal,
}

/// O plano como a tela o mostra, com as respostas para o formulário vir
/// preenchido. Valores em texto com 2 casas; percentuais sem zeros à
/// direita. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct RetirementPlanView {
    pub current_age: u8,
    pub retirement_age: u8,
    pub desired_monthly_income: String,
    pub monthly_contribution: String,
    pub annual_real_return: String,
    pub withdrawal_rate: String,
    pub target_amount: String,
    pub monthly_withdrawal: String,
    pub projected_amount: String,
    pub reaches_target: bool,
    /// O patrimônio do começo da projeção, como a aba Patrimônio o mostra.
    pub wealth_used: String,
    /// A data local do cálculo (AAAA-MM-DD).
    pub calculated_at: String,
    /// O saldo em cada idade, da atual à da aposentadoria (VS3).
    pub yearly_balances: Vec<String>,
}

impl RetirementPlanView {
    fn of(plan: &RetirementPlan, clock: &impl Clock) -> Self {
        let answers = plan.questionnaire().input();
        let result = plan.result();
        Self {
            current_age: answers.current_age,
            retirement_age: answers.retirement_age,
            desired_monthly_income: two_places(answers.desired_monthly_income),
            monthly_contribution: two_places(answers.monthly_contribution),
            annual_real_return: answers.annual_real_return.normalize().to_string(),
            withdrawal_rate: answers.withdrawal_rate.normalize().to_string(),
            target_amount: two_places(result.target_amount()),
            monthly_withdrawal: two_places(result.monthly_withdrawal()),
            projected_amount: two_places(result.projected_amount()),
            reaches_target: result.reaches_target(),
            wealth_used: cents(result.wealth_used()),
            calculated_at: clock.date_of(result.calculated_at()).to_string(),
            // O mesmo cálculo já passou ao criar ou restaurar o plano.
            yearly_balances: plan
                .yearly_balances()
                .unwrap_or_default()
                .into_iter()
                .map(two_places)
                .collect(),
        }
    }
}

fn questionnaire(input: RetirementQuestionnaireInput) -> Result<Questionnaire, AppError> {
    Questionnaire::new(QuestionnaireInput {
        current_age: input.current_age,
        retirement_age: input.retirement_age,
        desired_monthly_income: input.desired_monthly_income,
        monthly_contribution: input.monthly_contribution,
        annual_real_return: input.annual_real_return,
        withdrawal_rate: input.withdrawal_rate,
    })
    .map_err(|_| AppError::InvalidRetirementQuestionnaire)
}

fn storage(_: RepositoryError) -> AppError {
    AppError::StorageUnavailable
}

impl<C: Clock> App<C> {
    /// AnswerQuestionnaire com o patrimônio de agora: entrega antes o que
    /// estiver pendente e lê o total do Wealth (RP8).
    pub fn answer_retirement_questionnaire(
        &self,
        input: RetirementQuestionnaireInput,
    ) -> Result<RetirementPlanView, AppError> {
        let questionnaire = questionnaire(input)?;
        self.dispatch();
        self.answer_with(|_| Ok(questionnaire.clone()))
    }

    /// Responde de novo com as respostas guardadas e o patrimônio de agora
    /// (RP9).
    pub fn recalculate_retirement_plan(&self) -> Result<RetirementPlanView, AppError> {
        self.dispatch();
        self.answer_with(|plan| {
            plan.map(|p| p.questionnaire().clone())
                .ok_or(AppError::UnknownRetirementPlan)
        })
    }

    /// O plano guardado, ou nada. Só lê: não entrega nada.
    pub fn retirement_plan(&self) -> Result<Option<RetirementPlanView>, AppError> {
        Ok(self
            .retirement
            .by_id(&RetirementPlanId::single())
            .map_err(storage)?
            .as_ref()
            .map(|plan| RetirementPlanView::of(plan, &self.clock)))
    }

    fn answer_with(
        &self,
        answers: impl Fn(Option<&RetirementPlan>) -> Result<Questionnaire, AppError>,
    ) -> Result<RetirementPlanView, AppError> {
        answer(&*self.retirement, &*self.wealth, self.clock.now(), answers)
            .map(|plan| RetirementPlanView::of(&plan, &self.clock))
    }
}

fn wealth_total(wealth: &(impl WealthRepository + ?Sized)) -> Result<Money, AppError> {
    wealth
        .by_id(&WealthId::single())
        .map_err(storage)?
        .map(|w| w.total())
        .ok_or(AppError::StorageUnavailable)
}

/// Lê o plano, escolhe as respostas e responde com o patrimônio de agora;
/// num conflito de versão ou numa criação simultânea, relê e refaz (RP1,
/// RP11). As respostas são escolhidas a cada tentativa, sobre o plano relido.
fn answer(
    plans: &(impl RetirementPlanRepository + ?Sized),
    wealth: &(impl WealthRepository + ?Sized),
    now: OffsetDateTime,
    answers: impl Fn(Option<&RetirementPlan>) -> Result<Questionnaire, AppError>,
) -> Result<RetirementPlan, AppError> {
    let id = RetirementPlanId::single();
    let refused = |_| AppError::InvalidRetirementQuestionnaire;
    for _ in 0..MAX_ATTEMPTS {
        let stored = plans.by_id(&id).map_err(storage)?;
        let questionnaire = answers(stored.as_ref())?;
        let wealth_used = wealth_total(wealth)?;
        let outcome = match stored {
            Some(mut plan) => {
                plan.answer_questionnaire(questionnaire, wealth_used, now)
                    .map_err(refused)?;
                plans.save(&mut plan).map(|()| plan)
            }
            None => {
                let mut plan =
                    RetirementPlan::answered(id.clone(), questionnaire, wealth_used, now)
                        .map_err(refused)?;
                plans.add(&mut plan).map(|()| plan)
            }
        };
        match outcome {
            Ok(plan) => return Ok(plan),
            Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {}
            Err(e) => return Err(storage(e)),
        }
    }
    Err(AppError::StorageUnavailable)
}

/// A corrida entre duas respostas, encenada sem threads: o repositório faz o
/// outro gravar logo antes da nossa gravação.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::cell::Cell;

    use rust_decimal_macros::dec;
    use time::macros::datetime;
    use wealth::in_memory::{InMemoryRetirementPlanRepository, InMemoryWealthRepository};
    use wealth::{Wealth, WealthId};

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-22 12:00 UTC);

    fn questionnaire(rate: Decimal) -> Questionnaire {
        Questionnaire::new(QuestionnaireInput {
            current_age: 30,
            retirement_age: 33,
            desired_monthly_income: dec!(5000),
            monthly_contribution: dec!(1000),
            annual_real_return: dec!(10),
            withdrawal_rate: rate,
        })
        .unwrap()
    }

    fn wealth() -> InMemoryWealthRepository {
        let repo = InMemoryWealthRepository::default();
        repo.add(&mut Wealth::seeded(WealthId::single(), Vec::new(), NOW))
            .unwrap();
        repo
    }

    fn zero() -> Money {
        Money::new(dec!(0), "BRL").unwrap()
    }

    /// Na primeira gravação, outro grava antes com a taxa `other`.
    struct Racing {
        inner: InMemoryRetirementPlanRepository,
        other: Decimal,
        raced: Cell<bool>,
    }

    impl Racing {
        fn new(other: Decimal) -> Self {
            Self {
                inner: InMemoryRetirementPlanRepository::default(),
                other,
                raced: Cell::new(false),
            }
        }

        fn race(&self) {
            if self.raced.replace(true) {
                return;
            }
            let id = RetirementPlanId::single();
            match self.inner.by_id(&id).unwrap() {
                Some(mut p) => {
                    p.answer_questionnaire(questionnaire(self.other), zero(), NOW)
                        .unwrap();
                    self.inner.save(&mut p).unwrap();
                }
                None => {
                    let mut p =
                        RetirementPlan::answered(id, questionnaire(self.other), zero(), NOW)
                            .unwrap();
                    self.inner.add(&mut p).unwrap();
                }
            }
        }
    }

    impl RetirementPlanRepository for Racing {
        fn by_id(&self, id: &RetirementPlanId) -> Result<Option<RetirementPlan>, RepositoryError> {
            self.inner.by_id(id)
        }
        fn add(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError> {
            self.race();
            self.inner.add(plan)
        }
        fn save(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError> {
            self.race();
            self.inner.save(plan)
        }
    }

    fn stored(plans: &Racing) -> RetirementPlan {
        plans
            .inner
            .by_id(&RetirementPlanId::single())
            .unwrap()
            .unwrap()
    }

    #[test]
    fn a_creation_lost_to_another_answer_is_reread_and_redone() {
        let plans = Racing::new(dec!(5));
        let plan = answer(&plans, &wealth(), NOW, |_| Ok(questionnaire(dec!(4)))).unwrap();
        assert_eq!(plan.questionnaire().withdrawal_rate(), dec!(4));
        let kept = stored(&plans);
        assert_eq!(kept.version(), 2);
        assert_eq!(kept.result().target_amount(), dec!(1500000));
    }

    #[test]
    fn a_save_lost_to_another_answer_is_reread_and_redone() {
        let plans = Racing::new(dec!(5));
        plans.raced.set(true);
        answer(&plans, &wealth(), NOW, |_| Ok(questionnaire(dec!(3)))).unwrap();
        plans.raced.set(false);
        answer(&plans, &wealth(), NOW, |_| Ok(questionnaire(dec!(4)))).unwrap();
        let kept = stored(&plans);
        assert_eq!(kept.version(), 3);
        assert_eq!(kept.questionnaire().withdrawal_rate(), dec!(4));
    }

    #[test]
    fn recalculating_after_a_newer_answer_keeps_the_newer_answers() {
        let plans = Racing::new(dec!(5));
        plans.raced.set(true);
        answer(&plans, &wealth(), NOW, |_| Ok(questionnaire(dec!(3)))).unwrap();
        plans.raced.set(false);
        // O recálculo leu a taxa 3, mas a taxa 5 foi gravada antes dele.
        answer(&plans, &wealth(), NOW, |plan| {
            plan.map(|p| p.questionnaire().clone())
                .ok_or(AppError::UnknownRetirementPlan)
        })
        .unwrap();
        let kept = stored(&plans);
        assert_eq!(kept.version(), 3);
        assert_eq!(kept.questionnaire().withdrawal_rate(), dec!(5));
    }
}

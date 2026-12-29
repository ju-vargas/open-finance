//! Aggregate **RetirementPlan**: as respostas do questionário, com a taxa de
//! retirada, e o plano calculado a partir delas, mantidos juntos.

use std::str::FromStr;

use rust_decimal::{Decimal, RoundingStrategy};
use time::OffsetDateTime;

use crate::{Currency, Money, RetirementPlanError, RetirementPlanEvent, RetirementPlanId};

const MAX_AGE: u8 = 120;
const MONEY_PLACES: u32 = 2;
const RATE_PLACES: u32 = 4;

/// As chaves fixas das 6 perguntas, na ordem do questionário (RP2). Elas vão
/// para o banco: mudar uma torna ilegíveis os planos gravados.
const CURRENT_AGE: &str = "current_age";
const RETIREMENT_AGE: &str = "retirement_age";
const DESIRED_MONTHLY_INCOME: &str = "desired_monthly_income";
const MONTHLY_CONTRIBUTION: &str = "monthly_contribution";
const ANNUAL_REAL_RETURN: &str = "annual_real_return";
const WITHDRAWAL_RATE: &str = "withdrawal_rate";

/// As 6 respostas, como o usuário as dá. Percentuais em pontos (4 = 4%).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuestionnaireInput {
    pub current_age: u8,
    pub retirement_age: u8,
    /// Em reais de hoje.
    pub desired_monthly_income: Decimal,
    pub monthly_contribution: Decimal,
    pub annual_real_return: Decimal,
    pub withdrawal_rate: Decimal,
}

/// Uma resposta do questionário (Value Object).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionnaireAnswer {
    question: String,
    answer: String,
}

impl QuestionnaireAnswer {
    fn new(question: &str, answer: String) -> Self {
        Self {
            question: question.to_owned(),
            answer,
        }
    }

    pub fn question(&self) -> &str {
        &self.question
    }

    pub fn answer(&self) -> &str {
        &self.answer
    }
}

fn places_at_most(value: Decimal, places: u32) -> bool {
    value.normalize().scale() <= places
}

/// As respostas do questionário, incluindo a taxa de retirada (Value Object).
/// Só existe válido (RP3): a leitura do banco passa pelas mesmas regras.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "QuestionnaireRecord", into = "QuestionnaireRecord")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Questionnaire {
    answers: Vec<QuestionnaireAnswer>,
    withdrawal_rate: Decimal,
}

impl Questionnaire {
    pub fn new(input: QuestionnaireInput) -> Result<Self, RetirementPlanError> {
        if input.current_age > MAX_AGE || input.retirement_age > MAX_AGE {
            return Err(RetirementPlanError::InvalidAge);
        }
        if input.retirement_age <= input.current_age {
            return Err(RetirementPlanError::RetirementAgeNotAfterCurrent);
        }
        let income = input.desired_monthly_income;
        if income <= Decimal::ZERO || !places_at_most(income, MONEY_PLACES) {
            return Err(RetirementPlanError::InvalidIncome);
        }
        let contribution = input.monthly_contribution;
        if contribution < Decimal::ZERO || !places_at_most(contribution, MONEY_PLACES) {
            return Err(RetirementPlanError::InvalidContribution);
        }
        let r = input.annual_real_return;
        if r <= -Decimal::ONE_HUNDRED || r > Decimal::ONE_HUNDRED || !places_at_most(r, RATE_PLACES)
        {
            return Err(RetirementPlanError::InvalidReturn);
        }
        let rate = input.withdrawal_rate;
        if rate <= Decimal::ZERO
            || rate > Decimal::ONE_HUNDRED
            || !places_at_most(rate, RATE_PLACES)
        {
            return Err(RetirementPlanError::InvalidWithdrawalRate);
        }
        let text = |d: Decimal| d.normalize().to_string();
        Ok(Self {
            answers: vec![
                QuestionnaireAnswer::new(CURRENT_AGE, input.current_age.to_string()),
                QuestionnaireAnswer::new(RETIREMENT_AGE, input.retirement_age.to_string()),
                QuestionnaireAnswer::new(DESIRED_MONTHLY_INCOME, text(income)),
                QuestionnaireAnswer::new(MONTHLY_CONTRIBUTION, text(contribution)),
                QuestionnaireAnswer::new(ANNUAL_REAL_RETURN, text(r)),
                QuestionnaireAnswer::new(WITHDRAWAL_RATE, text(rate)),
            ],
            withdrawal_rate: rate.normalize(),
        })
    }

    /// Lê as respostas gravadas: as 6 chaves, sem repetição nem chave
    /// desconhecida, no texto que `new` produz, e a taxa igual à resposta.
    #[cfg(feature = "serde")]
    fn restore(stored: QuestionnaireRecord) -> Result<Self, RetirementPlanError> {
        let invalid = RetirementPlanError::InvalidSnapshot;
        let answer = |key: &str| -> Result<&str, RetirementPlanError> {
            let mut found = stored.answers.iter().filter(|a| a.question == key);
            match (found.next(), found.next()) {
                (Some(a), None) => Ok(a.answer.as_str()),
                _ => Err(invalid),
            }
        };
        let age = |key| answer(key)?.parse::<u8>().map_err(|_| invalid);
        let decimal = |key| Decimal::from_str(answer(key)?).map_err(|_| invalid);
        let input = QuestionnaireInput {
            current_age: age(CURRENT_AGE)?,
            retirement_age: age(RETIREMENT_AGE)?,
            desired_monthly_income: decimal(DESIRED_MONTHLY_INCOME)?,
            monthly_contribution: decimal(MONTHLY_CONTRIBUTION)?,
            annual_real_return: decimal(ANNUAL_REAL_RETURN)?,
            withdrawal_rate: decimal(WITHDRAWAL_RATE)?,
        };
        let rebuilt = Self::new(input).map_err(|_| invalid)?;
        if rebuilt.answers != stored.answers
            || rebuilt.withdrawal_rate.to_string() != stored.withdrawal_rate.to_string()
        {
            return Err(invalid);
        }
        Ok(rebuilt)
    }

    pub fn answers(&self) -> &[QuestionnaireAnswer] {
        &self.answers
    }

    pub fn withdrawal_rate(&self) -> Decimal {
        self.withdrawal_rate
    }

    /// As respostas de volta como números. Só existe válido, então as
    /// respostas sempre se leem.
    pub fn input(&self) -> QuestionnaireInput {
        let answer = |key: &str| {
            self.answers
                .iter()
                .find(|a| a.question == key)
                .map_or("", |a| a.answer.as_str())
        };
        let age = |key| answer(key).parse::<u8>().unwrap_or_default();
        let decimal = |key| Decimal::from_str(answer(key)).unwrap_or_default();
        QuestionnaireInput {
            current_age: age(CURRENT_AGE),
            retirement_age: age(RETIREMENT_AGE),
            desired_monthly_income: decimal(DESIRED_MONTHLY_INCOME),
            monthly_contribution: decimal(MONTHLY_CONTRIBUTION),
            annual_real_return: decimal(ANNUAL_REAL_RETURN),
            withdrawal_rate: self.withdrawal_rate,
        }
    }
}

/// O questionário como vai para o banco (RP12).
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct QuestionnaireRecord {
    answers: Vec<QuestionnaireAnswer>,
    withdrawal_rate: Decimal,
}

#[cfg(feature = "serde")]
impl TryFrom<QuestionnaireRecord> for Questionnaire {
    type Error = RetirementPlanError;
    fn try_from(record: QuestionnaireRecord) -> Result<Self, RetirementPlanError> {
        Self::restore(record)
    }
}

#[cfg(feature = "serde")]
impl From<Questionnaire> for QuestionnaireRecord {
    fn from(q: Questionnaire) -> Self {
        Self {
            answers: q.answers,
            withdrawal_rate: q.withdrawal_rate,
        }
    }
}

/// Resultado do cálculo de juros compostos e taxa de retirada (Value Object),
/// substituído por inteiro quando o questionário muda (RP7).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetirementProjection {
    target_amount: Decimal,
    monthly_withdrawal: Decimal,
    projected_amount: Decimal,
    reaches_target: bool,
    wealth_used: Money,
    calculated_at: OffsetDateTime,
}

/// Metade para cima, em centavos (RP5), sempre com 2 casas.
fn cents(value: Decimal) -> Decimal {
    let mut rounded =
        value.round_dp_with_strategy(MONEY_PLACES, RoundingStrategy::MidpointAwayFromZero);
    rounded.rescale(MONEY_PLACES);
    rounded
}

/// O saldo em cada idade, da atual à da aposentadoria, em centavos (RP4). A
/// conta parte do patrimônio sem arredondar.
fn yearly_balances(
    input: &QuestionnaireInput,
    wealth_used: Money,
) -> Result<Vec<Decimal>, RetirementPlanError> {
    let overflow = RetirementPlanError::Overflow;
    let growth = input
        .annual_real_return
        .checked_div(Decimal::ONE_HUNDRED)
        .and_then(|r| Decimal::ONE.checked_add(r))
        .ok_or(overflow)?;
    let yearly_contribution = input
        .monthly_contribution
        .checked_mul(Decimal::new(12, 0))
        .ok_or(overflow)?;
    let mut balance = wealth_used.amount();
    let mut balances = vec![cents(balance)];
    for _ in input.current_age..input.retirement_age {
        balance = balance
            .checked_mul(growth)
            .and_then(|v| v.checked_add(yearly_contribution))
            .map(cents)
            .ok_or(overflow)?;
        balances.push(balance);
    }
    Ok(balances)
}

impl RetirementProjection {
    /// As contas do RP4, a partir das respostas e do patrimônio usado.
    fn calculate(
        input: &QuestionnaireInput,
        wealth_used: Money,
        calculated_at: OffsetDateTime,
    ) -> Result<Self, RetirementPlanError> {
        if wealth_used.currency() != Currency::BRL || wealth_used.amount() < Decimal::ZERO {
            return Err(RetirementPlanError::InvalidWealth);
        }
        let overflow = RetirementPlanError::Overflow;
        // renda × 12 ÷ (taxa ÷ 100) = renda × 1200 ÷ taxa
        let twelve_hundred = Decimal::new(1200, 0);
        let target = input
            .desired_monthly_income
            .checked_mul(twelve_hundred)
            .and_then(|v| v.checked_div(input.withdrawal_rate))
            .ok_or(overflow)?;
        let monthly_withdrawal = target
            .checked_mul(input.withdrawal_rate)
            .and_then(|v| v.checked_div(twelve_hundred))
            .ok_or(overflow)?;
        let balance = yearly_balances(input, wealth_used)?
            .last()
            .copied()
            .ok_or(overflow)?;
        let target_amount = cents(target);
        let projected_amount = balance;
        Ok(Self {
            target_amount,
            monthly_withdrawal: cents(monthly_withdrawal),
            projected_amount,
            reaches_target: projected_amount >= target_amount,
            wealth_used,
            calculated_at,
        })
    }

    pub fn target_amount(&self) -> Decimal {
        self.target_amount
    }

    pub fn monthly_withdrawal(&self) -> Decimal {
        self.monthly_withdrawal
    }

    /// O valor projetado na idade da aposentadoria.
    pub fn projected_amount(&self) -> Decimal {
        self.projected_amount
    }

    pub fn reaches_target(&self) -> bool {
        self.reaches_target
    }

    /// O total do Wealth lido na hora da resposta, sem arredondar (RP8).
    pub fn wealth_used(&self) -> Money {
        self.wealth_used
    }

    pub fn calculated_at(&self) -> OffsetDateTime {
        self.calculated_at
    }
}

/// O estado do RetirementPlan, só dados (RP12).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetirementPlanSnapshot {
    pub id: RetirementPlanId,
    pub questionnaire: Questionnaire,
    pub result: RetirementProjection,
}

#[derive(Debug, Clone)]
pub struct RetirementPlan {
    id: RetirementPlanId,
    questionnaire: Questionnaire,
    /// Sempre calculado a partir de `questionnaire` (invariante).
    result: RetirementProjection,
    version: u64,
    events: Vec<RetirementPlanEvent>,
}

impl RetirementPlan {
    /// AnswerQuestionnaire na primeira vez: o plano nasce (RP1).
    pub fn answered(
        id: RetirementPlanId,
        questionnaire: Questionnaire,
        wealth_used: Money,
        now: OffsetDateTime,
    ) -> Result<Self, RetirementPlanError> {
        let result = RetirementProjection::calculate(&questionnaire.input(), wealth_used, now)?;
        let mut plan = Self {
            id,
            questionnaire,
            result,
            version: 0,
            events: Vec::new(),
        };
        plan.emit(now);
        Ok(plan)
    }

    /// AnswerQuestionnaire: troca as respostas e o resultado inteiro. Nada
    /// muda numa recusa.
    pub fn answer_questionnaire(
        &mut self,
        questionnaire: Questionnaire,
        wealth_used: Money,
        now: OffsetDateTime,
    ) -> Result<(), RetirementPlanError> {
        let result = RetirementProjection::calculate(&questionnaire.input(), wealth_used, now)?;
        self.questionnaire = questionnaire;
        self.result = result;
        self.emit(now);
        Ok(())
    }

    /// Reconstrói pelas mesmas regras, sem levantar evento: o resultado
    /// gravado tem de ser o que as respostas dão (RP7).
    pub fn restore(s: RetirementPlanSnapshot) -> Result<Self, RetirementPlanError> {
        let invalid = |_| RetirementPlanError::InvalidSnapshot;
        let questionnaire = s.questionnaire;
        let result = RetirementProjection::calculate(
            &questionnaire.input(),
            s.result.wealth_used,
            s.result.calculated_at,
        )
        .map_err(invalid)?;
        if result != s.result {
            return Err(RetirementPlanError::InvalidSnapshot);
        }
        Ok(Self {
            id: s.id,
            questionnaire,
            result,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn snapshot(&self) -> RetirementPlanSnapshot {
        RetirementPlanSnapshot {
            id: self.id.clone(),
            questionnaire: self.questionnaire.clone(),
            result: self.result.clone(),
        }
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events
            .push(RetirementPlanEvent::RetirementPlanGenerated {
                retirement_plan_id: self.id.clone(),
                occurred_on: now,
                result: self.result.clone(),
            });
    }

    pub fn id(&self) -> &RetirementPlanId {
        &self.id
    }

    pub fn questionnaire(&self) -> &Questionnaire {
        &self.questionnaire
    }

    pub fn result(&self) -> &RetirementProjection {
        &self.result
    }

    /// O saldo em cada idade, do patrimônio usado ao valor projetado (VS3).
    /// Recalculado das respostas, não gravado.
    pub fn yearly_balances(&self) -> Result<Vec<Decimal>, RetirementPlanError> {
        yearly_balances(&self.questionnaire.input(), self.result.wealth_used)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<RetirementPlanEvent> {
        std::mem::take(&mut self.events)
    }
}

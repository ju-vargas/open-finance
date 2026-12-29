//! Os pedidos à IA (AI9–AI11). Quem pede lê, na hora, o Wealth, o
//! RetirementPlan e o Goals (conformista), transforma tudo em números e
//! nomes separados, e só o AnalysisRequest é gravado.

use ai_advisor::{
    AnalysisData, AnalysisRequest, AnalysisRequestError, AnalysisRequestId, AnalysisType,
    FixedBillFigures, LocalNames, PositionFigures, RepositoryError, RetirementFigures,
    SavingsBoxFigures,
};
use goals::{FixedBillRepository, SavingsBoxRepository};
use serde::Serialize;
use wealth::{RetirementPlanId, WealthId};

use crate::app::{App, AppError, unavailable};
use crate::clock::Clock;
use crate::reactions::MAX_ATTEMPTS;

/// "Caixinha 1" = "Viagem": só no app, nunca no texto copiado (AI9).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct AnalysisLegendView {
    pub label: String,
    pub name: String,
}

/// Um pedido como a tela o mostra. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct AnalysisRequestView {
    pub id: String,
    pub analysis_type: AnalysisType,
    /// Data e hora locais (AAAA-MM-DD HH:MM).
    pub requested_at: String,
    /// O texto que o usuário confere e copia.
    pub text: String,
    pub legend: Vec<AnalysisLegendView>,
    pub response: Option<String>,
}

/// Data e hora locais (AAAA-MM-DD HH:MM).
pub(crate) fn local_minute(at: time::OffsetDateTime, clock: &impl Clock) -> String {
    let at = clock.local_time_of(at);
    format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute()
    )
}

impl AnalysisRequestView {
    fn of(r: &AnalysisRequest, clock: &impl Clock) -> Self {
        Self {
            id: r.id().as_str().to_owned(),
            analysis_type: r.analysis_type(),
            requested_at: local_minute(r.requested_at(), clock),
            text: r.aggregated_data().to_owned(),
            legend: r
                .legend()
                .iter()
                .map(|e| AnalysisLegendView {
                    label: e.label().to_owned(),
                    name: e.name().to_owned(),
                })
                .collect(),
            response: r.response().map(str::to_owned),
        }
    }
}

fn refused(e: AnalysisRequestError) -> AppError {
    match e {
        AnalysisRequestError::NothingToAnalyze | AnalysisRequestError::IdentifierInText => {
            AppError::NothingToAnalyze
        }
        AnalysisRequestError::InvalidResponse => AppError::InvalidAnalysisAnswer,
        AnalysisRequestError::InvalidLegend
        | AnalysisRequestError::Overflow
        | AnalysisRequestError::InvalidSnapshot => AppError::StorageUnavailable,
    }
}

fn request_id(id: &str) -> Result<AnalysisRequestId, AppError> {
    AnalysisRequestId::new(id).map_err(|_| AppError::UnknownAnalysisRequest)
}

impl<C: Clock> App<C> {
    /// RequestAnalysis por clique (AI6, AI11). Entrega antes o que estiver
    /// pendente, para ler o patrimônio e as caixinhas de agora. Um id que já
    /// existe devolve o pedido gravado (clique duplo).
    pub fn request_analysis(
        &self,
        id: &str,
        analysis_type: AnalysisType,
    ) -> Result<AnalysisRequestView, AppError> {
        let id = request_id(id)?;
        if let Some(stored) = self.analysis.by_id(&id).map_err(unavailable)? {
            return Ok(AnalysisRequestView::of(&stored, &self.clock));
        }
        self.dispatch();
        let (data, names) = self.analysis_data(analysis_type)?;
        let mut request = AnalysisRequest::request(id.clone(), &data, &names, self.clock.now())
            .map_err(refused)?;
        match self.analysis.add(&mut request) {
            Ok(()) => Ok(AnalysisRequestView::of(&request, &self.clock)),
            Err(RepositoryError::AlreadyExists) => self
                .analysis
                .by_id(&id)
                .map_err(unavailable)?
                .map(|r| AnalysisRequestView::of(&r, &self.clock))
                .ok_or(AppError::StorageUnavailable),
            Err(e) => Err(unavailable(e)),
        }
    }

    /// Guarda a resposta colada; num conflito de versão, relê e refaz (AI5,
    /// AI11).
    pub fn record_analysis_answer(
        &self,
        id: &str,
        response: &str,
    ) -> Result<AnalysisRequestView, AppError> {
        let id = request_id(id)?;
        for _ in 0..MAX_ATTEMPTS {
            let mut request = self
                .analysis
                .by_id(&id)
                .map_err(unavailable)?
                .ok_or(AppError::UnknownAnalysisRequest)?;
            request
                .answer(response, self.clock.now())
                .map_err(refused)?;
            match self.analysis.save(&mut request) {
                Ok(()) => return Ok(AnalysisRequestView::of(&request, &self.clock)),
                Err(RepositoryError::Conflict) => {}
                Err(RepositoryError::NotFound) => return Err(AppError::UnknownAnalysisRequest),
                Err(e) => return Err(unavailable(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// O histórico, do mais recente para o mais antigo. Só lê.
    pub fn analysis_requests(&self) -> Result<Vec<AnalysisRequestView>, AppError> {
        Ok(self
            .analysis
            .recent()
            .map_err(unavailable)?
            .iter()
            .map(|r| AnalysisRequestView::of(r, &self.clock))
            .collect())
    }

    fn analysis_data(
        &self,
        analysis_type: AnalysisType,
    ) -> Result<(AnalysisData, LocalNames), AppError> {
        let reference_month = self.clock.today();
        Ok(match analysis_type {
            AnalysisType::LongTermPlans => {
                let (savings_boxes, box_names) = self.box_figures()?;
                let data = AnalysisData::LongTermPlans {
                    reference_month,
                    wealth_total: self.wealth_figures()?.0,
                    retirement: self.retirement_figures()?,
                    savings_boxes,
                };
                (
                    data,
                    LocalNames {
                        savings_boxes: box_names,
                        fixed_bills: Vec::new(),
                    },
                )
            }
            AnalysisType::SavingsBoxBudget => {
                let (savings_boxes, box_names) = self.box_figures()?;
                let (fixed_bills, bill_names) = self.bill_figures()?;
                let data = AnalysisData::SavingsBoxBudget {
                    reference_month,
                    savings_boxes,
                    fixed_bills,
                };
                (
                    data,
                    LocalNames {
                        savings_boxes: box_names,
                        fixed_bills: bill_names,
                    },
                )
            }
            AnalysisType::StockResearch => (
                AnalysisData::StockResearch {
                    positions: self.wealth_figures()?.1,
                },
                LocalNames::default(),
            ),
        })
    }

    /// As caixinhas não encerradas, na ordem da aba: nome, depois id (AI10).
    pub(crate) fn box_figures(&self) -> Result<(Vec<SavingsBoxFigures>, Vec<String>), AppError> {
        let mut boxes = SavingsBoxRepository::all(&*self.goals).map_err(unavailable)?;
        boxes.retain(|b| !b.is_closed());
        boxes.sort_by(|a, b| (a.name(), a.id()).cmp(&(b.name(), b.id())));
        Ok(boxes
            .iter()
            .map(|b| {
                (
                    SavingsBoxFigures {
                        goal: b.goal().amount(),
                        saved: b.saved_amount().amount(),
                        deadline: b.deadline(),
                        monthly_contribution: b.monthly_contribution().amount(),
                    },
                    b.name().to_owned(),
                )
            })
            .unzip())
    }

    /// As contas não removidas, na ordem da aba: dia, descrição, id (AI10).
    pub(crate) fn bill_figures(&self) -> Result<(Vec<FixedBillFigures>, Vec<String>), AppError> {
        let mut bills = FixedBillRepository::all(&*self.goals).map_err(unavailable)?;
        bills.retain(|b| !b.is_removed());
        bills.sort_by(|a, b| {
            (a.due_day(), a.description(), a.id()).cmp(&(b.due_day(), b.description(), b.id()))
        });
        Ok(bills
            .iter()
            .map(|b| {
                (
                    FixedBillFigures {
                        amount: b.amount().amount(),
                        day: Some(b.due_day()),
                    },
                    b.description().to_owned(),
                )
            })
            .unzip())
    }

    /// O total e as posições do Wealth, sem os nomes dos ativos (AI1).
    pub(crate) fn wealth_figures(
        &self,
    ) -> Result<(rust_decimal::Decimal, Vec<PositionFigures>), AppError> {
        let w = self
            .wealth
            .by_id(&WealthId::single())
            .map_err(unavailable)?
            .ok_or(AppError::StorageUnavailable)?;
        let positions = w
            .positions()
            .iter()
            .map(|p| PositionFigures {
                ticker: (!p.ticker().is_empty()).then(|| p.ticker().to_owned()),
                value: p.value().amount(),
            })
            .collect();
        Ok((w.total().amount(), positions))
    }

    pub(crate) fn retirement_figures(&self) -> Result<Option<RetirementFigures>, AppError> {
        Ok(self
            .retirement
            .by_id(&RetirementPlanId::single())
            .map_err(unavailable)?
            .map(|plan| {
                let answers = plan.questionnaire().input();
                let result = plan.result();
                RetirementFigures {
                    current_age: answers.current_age,
                    retirement_age: answers.retirement_age,
                    desired_monthly_income: answers.desired_monthly_income,
                    monthly_contribution: answers.monthly_contribution,
                    annual_real_return: answers.annual_real_return,
                    withdrawal_rate: answers.withdrawal_rate,
                    target_amount: result.target_amount(),
                    projected_amount: result.projected_amount(),
                    reaches_target: result.reaches_target(),
                }
            }))
    }
}

/// A corrida entre duas respostas, encenada sem threads: o repositório faz o
/// outro gravar logo antes da nossa gravação.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ai_advisor::AnalysisRequestRepository;
    use ai_advisor::in_memory::InMemoryAnalysisRequestRepository;
    use rust_decimal_macros::dec;
    use time::macros::{date, datetime};
    use time::{Date, OffsetDateTime};

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-22 12:00 UTC);

    struct FixedClock;

    impl Clock for FixedClock {
        fn today(&self) -> Date {
            date!(2026 - 12 - 22)
        }
        fn now(&self) -> OffsetDateTime {
            NOW
        }
    }

    #[derive(Default)]
    struct ConflictOnce {
        inner: InMemoryAnalysisRequestRepository,
        raced: Mutex<bool>,
    }

    impl AnalysisRequestRepository for ConflictOnce {
        fn by_id(
            &self,
            id: &AnalysisRequestId,
        ) -> Result<Option<AnalysisRequest>, RepositoryError> {
            self.inner.by_id(id)
        }
        fn add(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError> {
            self.inner.add(request)
        }
        fn save(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError> {
            let mut raced = self.raced.lock().unwrap();
            if !*raced {
                *raced = true;
                let mut other = self.inner.by_id(request.id())?.expect("pedido");
                other.answer("a do outro", NOW).unwrap();
                self.inner.save(&mut other)?;
            }
            self.inner.save(request)
        }
        fn recent(&self) -> Result<Vec<AnalysisRequest>, RepositoryError> {
            self.inner.recent()
        }
    }

    #[test]
    fn a_conflicting_answer_rereads_and_retries() {
        let repo = Arc::new(ConflictOnce::default());
        let data = AnalysisData::StockResearch {
            positions: vec![PositionFigures {
                ticker: Some("VALE3".into()),
                value: dec!(1),
            }],
        };
        let mut r = AnalysisRequest::request(
            AnalysisRequestId::new("r1").unwrap(),
            &data,
            &LocalNames::default(),
            NOW,
        )
        .unwrap();
        repo.add(&mut r).unwrap();
        let mut app = App::in_memory(FixedClock);
        app.analysis = repo.clone();
        let view = app.record_analysis_answer("r1", "a minha").unwrap();
        assert_eq!(view.response.as_deref(), Some("a minha"));
        let stored = repo.by_id(r.id()).unwrap().unwrap();
        assert_eq!(stored.response(), Some("a minha"));
        assert_eq!(stored.version(), 3);
    }

    /// O pedido sai dos últimos 20 entre a leitura e a gravação.
    #[derive(Default)]
    struct GoneOnSave(InMemoryAnalysisRequestRepository);

    impl AnalysisRequestRepository for GoneOnSave {
        fn by_id(
            &self,
            id: &AnalysisRequestId,
        ) -> Result<Option<AnalysisRequest>, RepositoryError> {
            self.0.by_id(id)
        }
        fn add(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError> {
            self.0.add(request)
        }
        fn save(&self, _: &mut AnalysisRequest) -> Result<(), RepositoryError> {
            Err(RepositoryError::NotFound)
        }
        fn recent(&self) -> Result<Vec<AnalysisRequest>, RepositoryError> {
            self.0.recent()
        }
    }

    #[test]
    fn a_request_dropped_before_the_answer_is_unknown() {
        let repo = Arc::new(GoneOnSave::default());
        let data = AnalysisData::StockResearch {
            positions: vec![PositionFigures {
                ticker: Some("VALE3".into()),
                value: dec!(1),
            }],
        };
        let mut r = AnalysisRequest::request(
            AnalysisRequestId::new("r1").unwrap(),
            &data,
            &LocalNames::default(),
            NOW,
        )
        .unwrap();
        repo.add(&mut r).unwrap();
        let mut app = App::in_memory(FixedClock);
        app.analysis = repo;
        assert!(matches!(
            app.record_analysis_answer("r1", "ok"),
            Err(AppError::UnknownAnalysisRequest)
        ));
    }
}

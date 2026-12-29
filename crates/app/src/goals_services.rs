//! Caixinhas, contas fixas, empates e o dia padrão do aporte para a tela
//! (GW5–GW7).

use goals::{
    Candidate, FixedBill, FixedBillDetails, FixedBillId, FixedBillRepository, GoalsError,
    RepositoryError, SavingsBox, SavingsBoxDetails, SavingsBoxId, SavingsBoxRepository,
    SavingsBoxStatus, TransactionId, YearMonth,
};
use rust_decimal::Decimal;
use serde::Serialize;
use time::Date;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::goals_link::{ImportedForGoals, LinkError, link};
use crate::months::CURRENCY;
use crate::reactions::MAX_ATTEMPTS;

/// O que a tela envia para criar ou editar uma caixinha (G11).
#[derive(Clone, Copy)]
pub struct SavingsBoxInput<'a> {
    pub name: &'a str,
    pub goal: Decimal,
    pub deadline: Date,
    pub contribution_day: Option<u8>,
    pub match_keyword: Option<&'a str>,
}

/// O que a tela envia para cadastrar ou editar uma conta fixa.
#[derive(Clone, Copy)]
pub struct FixedBillInput<'a> {
    pub description: &'a str,
    pub amount: Decimal,
    pub due_day: u8,
    pub match_keyword: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SavingsBoxStatusView {
    InProgress,
    FulfilledThisMonth,
    DeadlinePassed,
    Concluded,
}

/// Uma caixinha como a interface a vê. Sem `Debug`: dados pessoais.
/// Valores em reais, com 2 casas.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SavingsBoxView {
    pub id: String,
    pub name: String,
    pub goal: String,
    /// AAAA-MM-DD.
    pub deadline: String,
    pub saved: String,
    pub monthly_contribution: String,
    pub contributed_this_month: String,
    pub contribution_day: Option<u8>,
    pub match_keyword: Option<String>,
    /// O grupo do banco que a caixinha segue (CX8).
    pub bank_group: Option<String>,
    pub status: SavingsBoxStatusView,
    /// O dia do aporte passou sem o aporte do mês, ainda não cumprido (AV8).
    pub contribution_missed: bool,
}

/// Uma conta fixa como a interface a vê. Sem `Debug`: dados pessoais.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct FixedBillView {
    pub id: String,
    pub description: String,
    pub amount: String,
    pub due_day: u8,
    pub match_keyword: Option<String>,
    pub paid_this_month: bool,
    /// Atrasada e ainda não paga neste mês (AV8).
    pub overdue: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GoalCandidateKind {
    FixedBill,
    Contribution,
    Withdrawal,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct GoalCandidateView {
    pub kind: GoalCandidateKind,
    pub id: String,
    /// O nome da caixinha ou a descrição da conta.
    pub name: String,
}

/// Um empate à espera da escolha (GW5). Sem `Debug`: dados da transação.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct GoalTieView {
    pub transaction_id: String,
    /// AAAA-MM-DD.
    pub date: String,
    /// Saída negativa, com 2 casas.
    pub amount: String,
    pub description: String,
    /// Na ordem do reconhecimento: contas fixas, depois caixinhas.
    pub candidates: Vec<GoalCandidateView>,
}

fn text(money: goals::Money) -> String {
    format!("{:.2}", money.amount())
}

fn money(amount: Decimal, invalid: AppError) -> Result<goals::Money, AppError> {
    goals::Money::new(amount, CURRENCY).map_err(|_| invalid)
}

fn box_error(e: GoalsError) -> AppError {
    match e {
        GoalsError::ZeroYield | GoalsError::NegativeSavedAmount => AppError::InvalidYield,
        GoalsError::InvalidSnapshot => AppError::StorageUnavailable,
        _ => AppError::InvalidSavingsBox,
    }
}

fn bill_error(e: GoalsError) -> AppError {
    match e {
        GoalsError::InvalidSnapshot => AppError::StorageUnavailable,
        _ => AppError::InvalidFixedBill,
    }
}

pub(crate) fn storage(e: RepositoryError) -> AppError {
    match e {
        RepositoryError::AlreadyExists => AppError::DuplicateId,
        _ => AppError::StorageUnavailable,
    }
}

fn status(b: &SavingsBox) -> Option<SavingsBoxStatusView> {
    Some(match b.status() {
        SavingsBoxStatus::InProgress => SavingsBoxStatusView::InProgress,
        SavingsBoxStatus::FulfilledThisMonth => SavingsBoxStatusView::FulfilledThisMonth,
        SavingsBoxStatus::DeadlinePassed => SavingsBoxStatusView::DeadlinePassed,
        SavingsBoxStatus::Concluded => SavingsBoxStatusView::Concluded,
        SavingsBoxStatus::Closed => return None,
    })
}

fn box_details<'a>(input: &SavingsBoxInput<'a>) -> Result<SavingsBoxDetails<'a>, AppError> {
    Ok(SavingsBoxDetails {
        name: input.name,
        goal: money(input.goal, AppError::InvalidSavingsBox)?,
        deadline: input.deadline,
        contribution_day: input.contribution_day,
        match_keyword: input.match_keyword,
    })
}

fn bill_details<'a>(input: &FixedBillInput<'a>) -> Result<FixedBillDetails<'a>, AppError> {
    Ok(FixedBillDetails {
        description: input.description,
        amount: money(input.amount, AppError::InvalidFixedBill)?,
        due_day: input.due_day,
        match_keyword: input.match_keyword,
    })
}

impl<C: Clock> App<C> {
    /// Lê, aplica e grava a caixinha; num conflito de versão, relê e refaz.
    /// Depois, entrega os eventos para o limite já mostrar a mudança (GW7).
    fn change_savings_box(
        &self,
        id: &str,
        command: impl Fn(&mut SavingsBox) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let id = SavingsBoxId::new(id).map_err(|_| AppError::UnknownSavingsBox)?;
        for _ in 0..MAX_ATTEMPTS {
            let mut b = SavingsBoxRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .ok_or(AppError::UnknownSavingsBox)?;
            command(&mut b)?;
            match SavingsBoxRepository::save(&*self.goals, &mut b) {
                Ok(()) => {
                    self.dispatch();
                    return Ok(());
                }
                Err(RepositoryError::Conflict) => {}
                Err(e) => return Err(storage(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    fn change_fixed_bill(
        &self,
        id: &str,
        command: impl Fn(&mut FixedBill) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        let id = FixedBillId::new(id).map_err(|_| AppError::UnknownFixedBill)?;
        for _ in 0..MAX_ATTEMPTS {
            let mut b = FixedBillRepository::by_id(&*self.goals, &id)
                .map_err(storage)?
                .ok_or(AppError::UnknownFixedBill)?;
            command(&mut b)?;
            match FixedBillRepository::save(&*self.goals, &mut b) {
                Ok(()) => {
                    self.dispatch();
                    return Ok(());
                }
                Err(RepositoryError::Conflict) => {}
                Err(e) => return Err(storage(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// As caixinhas abertas, em ordem de nome. Entrega antes o que estiver
    /// pendente, para mostrar a virada do mês (GW2).
    pub fn savings_boxes(&self) -> Result<Vec<SavingsBoxView>, AppError> {
        self.dispatch();
        let month = YearMonth::of(self.clock.today());
        let mut list: Vec<SavingsBoxView> = SavingsBoxRepository::all(&*self.goals)
            .map_err(storage)?
            .iter()
            .filter_map(|b| {
                let status = status(b)?;
                Some(SavingsBoxView {
                    contribution_missed: b.missed_contribution_in(month)
                        && status == SavingsBoxStatusView::InProgress,
                    status,
                    id: b.id().as_str().to_owned(),
                    name: b.name().to_owned(),
                    goal: text(b.goal()),
                    deadline: b.deadline().to_string(),
                    saved: text(b.saved_amount()),
                    monthly_contribution: text(b.monthly_contribution()),
                    contributed_this_month: text(b.contributed_in(month)),
                    contribution_day: b.contribution_day(),
                    match_keyword: b.match_keyword().map(str::to_owned),
                    bank_group: b.group().map(|g| g.as_str().to_owned()),
                })
            })
            .collect();
        list.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        Ok(list)
    }

    /// CreateSavingsBox (G11). `id` vem da tela (UI15).
    pub fn create_savings_box(
        &self,
        id: &str,
        input: SavingsBoxInput<'_>,
        initial_amount: Decimal,
    ) -> Result<(), AppError> {
        let id = SavingsBoxId::new(id).map_err(|_| AppError::InvalidSavingsBox)?;
        let initial = money(initial_amount, AppError::InvalidSavingsBox)?;
        let mut b = SavingsBox::create(
            id,
            box_details(&input)?,
            initial,
            self.clock.today(),
            self.clock.now(),
        )
        .map_err(box_error)?;
        SavingsBoxRepository::add(&*self.goals, &mut b).map_err(storage)?;
        self.dispatch();
        Ok(())
    }

    /// UpdateSavingsBox (G7, G10).
    pub fn update_savings_box(&self, id: &str, input: SavingsBoxInput<'_>) -> Result<(), AppError> {
        let now = self.clock.now();
        self.change_savings_box(id, |b| {
            b.update(box_details(&input)?, now).map_err(box_error)
        })
    }

    /// CloseSavingsBox (G7, G9). Encerrar de novo não muda nada.
    pub fn close_savings_box(&self, id: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        self.change_savings_box(id, |b| b.close(now).map_err(box_error))
    }

    /// RecordSavingsBoxYield (G14): positivo rende, negativo perde.
    pub fn record_savings_box_yield(&self, id: &str, amount: Decimal) -> Result<(), AppError> {
        let amount = money(amount, AppError::InvalidYield)?;
        let (today, now) = (self.clock.today(), self.clock.now());
        self.change_savings_box(id, |b| {
            b.record_yield(amount, today, now).map_err(box_error)
        })
    }

    /// As contas fixas ativas, pelo dia de vencimento.
    pub fn fixed_bills(&self) -> Result<Vec<FixedBillView>, AppError> {
        self.dispatch();
        let month = YearMonth::of(self.clock.today());
        let mut list: Vec<FixedBillView> = FixedBillRepository::all(&*self.goals)
            .map_err(storage)?
            .iter()
            .filter(|b| !b.is_removed())
            .map(|b| FixedBillView {
                id: b.id().as_str().to_owned(),
                description: b.description().to_owned(),
                amount: text(b.amount()),
                due_day: b.due_day(),
                match_keyword: b.match_keyword().map(str::to_owned),
                paid_this_month: b.is_paid_in(month),
                overdue: b.is_overdue_in(month) && !b.is_paid_in(month),
            })
            .collect();
        list.sort_by(|a, b| {
            (a.due_day, &a.description, &a.id).cmp(&(b.due_day, &b.description, &b.id))
        });
        Ok(list)
    }

    /// RegisterFixedBill. `id` vem da tela (UI15).
    pub fn register_fixed_bill(&self, id: &str, input: FixedBillInput<'_>) -> Result<(), AppError> {
        let id = FixedBillId::new(id).map_err(|_| AppError::InvalidFixedBill)?;
        let mut b =
            FixedBill::register(id, bill_details(&input)?, self.clock.now()).map_err(bill_error)?;
        FixedBillRepository::add(&*self.goals, &mut b).map_err(storage)?;
        self.dispatch();
        Ok(())
    }

    /// UpdateFixedBill (G7).
    pub fn update_fixed_bill(&self, id: &str, input: FixedBillInput<'_>) -> Result<(), AppError> {
        let now = self.clock.now();
        self.change_fixed_bill(id, |b| {
            b.update(bill_details(&input)?, now).map_err(bill_error)
        })
    }

    /// RemoveFixedBill (G7, G9). Remover de novo não muda nada.
    pub fn remove_fixed_bill(&self, id: &str) -> Result<(), AppError> {
        let now = self.clock.now();
        self.change_fixed_bill(id, |b| b.remove(now).map_err(bill_error))
    }

    /// Os empates à espera da escolha, com a transação lida no Ingestion (GW5).
    pub fn goal_ties(&self) -> Result<Vec<GoalTieView>, AppError> {
        self.dispatch();
        let unavailable = |_| AppError::StorageUnavailable;
        let ties = self.ties.ties().map_err(|_| AppError::StorageUnavailable)?;
        let mut views = Vec::with_capacity(ties.len());
        for tie in ties {
            let Some(tx) = self.imported(&tie.transaction_id)? else {
                continue;
            };
            let mut candidates = Vec::with_capacity(tie.candidates.len());
            for c in &tie.candidates {
                let (kind, id, name) = match c {
                    Candidate::FixedBill(id) => (
                        GoalCandidateKind::FixedBill,
                        id.as_str(),
                        FixedBillRepository::by_id(&*self.goals, id)
                            .map_err(unavailable)?
                            .map(|b| b.description().to_owned()),
                    ),
                    Candidate::Contribution(id) | Candidate::Withdrawal(id) => (
                        if matches!(c, Candidate::Contribution(_)) {
                            GoalCandidateKind::Contribution
                        } else {
                            GoalCandidateKind::Withdrawal
                        },
                        id.as_str(),
                        SavingsBoxRepository::by_id(&*self.goals, id)
                            .map_err(unavailable)?
                            .map(|b| b.name().to_owned()),
                    ),
                };
                candidates.push(GoalCandidateView {
                    kind,
                    id: id.to_owned(),
                    name: name.unwrap_or_default(),
                });
            }
            views.push(GoalTieView {
                transaction_id: tie.transaction_id.as_str().to_owned(),
                date: tx.date.to_string(),
                amount: text(tx.amount),
                description: tx.description,
                candidates,
            });
        }
        Ok(views)
    }

    /// A transação no Ingestion, como o Goals a lê.
    fn imported(&self, id: &TransactionId) -> Result<Option<ImportedForGoals>, AppError> {
        let Ok(ingestion_id) = ingestion::TransactionId::new(id.as_str()) else {
            return Ok(None);
        };
        let Some(tx) = self
            .ingestion
            .transaction_by_id(&ingestion_id)
            .map_err(|_| AppError::StorageUnavailable)?
        else {
            return Ok(None);
        };
        Ok(Some(ImportedForGoals {
            transaction_id: id.clone(),
            date: tx.date(),
            amount: money(tx.amount().amount(), AppError::StorageUnavailable)?,
            description: tx.description().to_owned(),
        }))
    }

    /// A escolha de um candidato do empate (GW5). Só quem tira o empate da
    /// fila segue; se o comando não acontecer, o empate volta.
    pub fn resolve_goal_tie(
        &self,
        transaction_id: &str,
        kind: GoalCandidateKind,
        id: &str,
    ) -> Result<(), AppError> {
        let tx_id = TransactionId::new(transaction_id).map_err(|_| AppError::UnknownTie)?;
        let tie = self
            .ties
            .take_tie(&tx_id)
            .map_err(|_| AppError::StorageUnavailable)?
            .ok_or(AppError::UnknownTie)?;
        let result = self.link_choice(&tie, kind, id);
        if result.is_err() && self.ties.add_tie(&tie).is_err() {
            return Err(AppError::StorageUnavailable);
        }
        result?;
        self.dispatch();
        Ok(())
    }

    fn link_choice(
        &self,
        tie: &crate::goals_link::PendingTie,
        kind: GoalCandidateKind,
        id: &str,
    ) -> Result<(), AppError> {
        let refused = |_| AppError::TieChoiceRefused;
        let chosen = match kind {
            GoalCandidateKind::FixedBill => {
                Candidate::FixedBill(FixedBillId::new(id).map_err(refused)?)
            }
            GoalCandidateKind::Contribution => {
                Candidate::Contribution(SavingsBoxId::new(id).map_err(refused)?)
            }
            GoalCandidateKind::Withdrawal => {
                Candidate::Withdrawal(SavingsBoxId::new(id).map_err(refused)?)
            }
        };
        if !tie.candidates.contains(&chosen) {
            return Err(AppError::TieChoiceRefused);
        }
        let tx = self
            .imported(&tie.transaction_id)?
            .ok_or(AppError::TieChoiceRefused)?;
        for _ in 0..MAX_ATTEMPTS {
            match link(&*self.goals, &chosen, tie.how, &tx, self.clock.now()) {
                Ok(()) => return Ok(()),
                Err(LinkError::Conflict) => {}
                Err(LinkError::Refused(_)) => return Err(AppError::TieChoiceRefused),
                Err(LinkError::Technical) => return Err(AppError::StorageUnavailable),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// Descarta o empate: a transação fica sem ligação (GW5).
    pub fn dismiss_goal_tie(&self, transaction_id: &str) -> Result<(), AppError> {
        let tx_id = TransactionId::new(transaction_id).map_err(|_| AppError::UnknownTie)?;
        self.ties
            .take_tie(&tx_id)
            .map_err(|_| AppError::StorageUnavailable)?
            .map(|_| ())
            .ok_or(AppError::UnknownTie)
    }

    /// O dia padrão do aporte (GW6).
    pub fn default_contribution_day(&self) -> Result<u8, AppError> {
        self.goals_settings
            .default_contribution_day()
            .map_err(|_| AppError::StorageUnavailable)
    }

    /// Muda o dia padrão do aporte, de 1 a 31 (G5, GW6).
    pub fn set_default_contribution_day(&self, day: u8) -> Result<(), AppError> {
        if !(1..=31).contains(&day) {
            return Err(AppError::InvalidContributionDay);
        }
        self.goals_settings
            .set_default_contribution_day(day)
            .map_err(|_| AppError::StorageUnavailable)
    }
}

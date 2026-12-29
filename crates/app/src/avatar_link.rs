//! Avatar ligado ao Daily Limit e ao Goals (AV2–AV13). Os contextos não
//! dependem um do outro: as traduções e as reações acontecem aqui. O Avatar
//! é conformista: lê os eventos como eles vêm.

use ::avatar::{Avatar, AvatarId, AvatarRepository, AvatarState, RepositoryError};
use daily_limit::DailyLimitEvent;
use daily_limit::in_memory::InMemoryDailyLimitRepository;
use goals::GoalsEvent;
use serde::Serialize;
use time::Date;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::reactions::{Failure, MAX_ATTEMPTS, RefusalReason};

/// Os eventos do Daily Limit na outbox, com número de sequência crescente.
pub trait DailyLimitEventLog: Send + Sync {
    /// Até `max` eventos com número maior que `after`, em ordem.
    fn read_daily_limit_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, DailyLimitEvent)>, daily_limit::RepositoryError>;
}

impl DailyLimitEventLog for InMemoryDailyLimitRepository {
    fn read_daily_limit_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, DailyLimitEvent)>, daily_limit::RepositoryError> {
        Ok((1u64..)
            .zip(self.outbox()?)
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .collect())
    }
}

/// O Avatar como a tela o mostra (AV7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvatarView {
    #[serde(serialize_with = "state_value")]
    pub state: AvatarState,
    pub daily_limit_met: bool,
    pub overdue_fixed_bills: usize,
    pub missed_contributions: usize,
}

fn state_value<S: serde::Serializer>(state: &AvatarState, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(state.value())
}

impl AvatarView {
    fn of(a: &Avatar) -> Self {
        Self {
            state: a.state(),
            daily_limit_met: a.daily_limit_met(),
            overdue_fixed_bills: a.overdue_fixed_bills().len(),
            missed_contributions: a.missed_contributions().len(),
        }
    }
}

impl<C: Clock> App<C> {
    /// Como está o avatar? Entrega antes o que estiver pendente e mostra a
    /// virada de hoje sem gravar nada (AV13).
    pub fn avatar(&self) -> Result<AvatarView, AppError> {
        self.dispatch();
        let today = self.clock.today();
        let mut a = self
            .avatars
            .by_id(&AvatarId::single())
            .map_err(|_| AppError::StorageUnavailable)?
            .unwrap_or_else(|| Avatar::start(AvatarId::single(), today));
        a.turn(today);
        Ok(AvatarView::of(&a))
    }
}

// ---------- traduções ----------

/// Um evento já lido na língua do Avatar.
#[derive(Clone)]
pub(crate) enum AvatarInbound {
    DailyLimit { date: Date, met: bool },
    BillOverdue(::avatar::FixedBillId, ::avatar::YearMonth),
    BillPaid(::avatar::FixedBillId, ::avatar::YearMonth),
    BillRemoved(::avatar::FixedBillId),
    ContributionMissed(::avatar::SavingsBoxId, ::avatar::YearMonth),
    ContributionRecorded(::avatar::SavingsBoxId, ::avatar::YearMonth),
    BoxClosed(::avatar::SavingsBoxId),
}

fn refused<E>(_: E) -> Failure {
    Failure::Refused(RefusalReason::Translation)
}

/// Gasto ≤ limite: o app compara, o Avatar só recebe o resultado (AV11).
/// Com o limite negativo, o dia sem gasto ainda está cumprido.
fn met(spent: daily_limit::Money, limit: daily_limit::Money) -> bool {
    spent.amount() <= limit.amount().max(rust_decimal::Decimal::ZERO)
}

/// `None`: evento que não muda o avatar. `ExcessDiluted` não muda nada,
/// porque o `ExpenseDeducted` do mesmo gasto já traz o dia (AV2). Do
/// `DailyLimitCalculated` vale só o dia de hoje (AV11).
pub(crate) fn translate_daily_limit(event: &DailyLimitEvent, today: Date) -> Option<AvatarInbound> {
    match event {
        DailyLimitEvent::DailyLimitCalculated { days, .. } => days
            .iter()
            .find(|d| d.date() == today)
            .map(|d| AvatarInbound::DailyLimit {
                date: d.date(),
                met: met(d.spent(), d.limit()),
            }),
        DailyLimitEvent::ExpenseDeducted {
            date, limit, spent, ..
        } => Some(AvatarInbound::DailyLimit {
            date: *date,
            met: met(*spent, *limit),
        }),
        DailyLimitEvent::ExcessDiluted { .. } => None,
    }
}

fn month(m: goals::YearMonth) -> ::avatar::YearMonth {
    ::avatar::YearMonth::new(m.year(), m.month())
}

/// `None`: evento do Goals que não muda o avatar.
pub(crate) fn translate_goals(event: &GoalsEvent) -> Result<Option<AvatarInbound>, Failure> {
    let bill = |id: &goals::FixedBillId| ::avatar::FixedBillId::new(id.as_str()).map_err(refused);
    let sbox = |id: &goals::SavingsBoxId| ::avatar::SavingsBoxId::new(id.as_str()).map_err(refused);
    Ok(Some(match event {
        GoalsEvent::FixedBillOverdue {
            fixed_bill_id,
            month: m,
            ..
        } => AvatarInbound::BillOverdue(bill(fixed_bill_id)?, month(*m)),
        GoalsEvent::FixedBillPaid {
            fixed_bill_id,
            month_status,
            ..
        } => AvatarInbound::BillPaid(bill(fixed_bill_id)?, month(month_status.month)),
        GoalsEvent::FixedBillRemoved { fixed_bill_id, .. } => {
            AvatarInbound::BillRemoved(bill(fixed_bill_id)?)
        }
        GoalsEvent::ContributionMissed {
            savings_box_id,
            month: m,
            ..
        } => AvatarInbound::ContributionMissed(sbox(savings_box_id)?, month(*m)),
        GoalsEvent::ContributionRecorded {
            savings_box_id,
            month: m,
            ..
        } => AvatarInbound::ContributionRecorded(sbox(savings_box_id)?, month(*m)),
        GoalsEvent::SavingsBoxClosed { savings_box_id, .. } => {
            AvatarInbound::BoxClosed(sbox(savings_box_id)?)
        }
        GoalsEvent::SavingsBoxCreated { .. }
        | GoalsEvent::MonthlyContributionRecalculated { .. }
        | GoalsEvent::SavingsBoxUpdated { .. }
        | GoalsEvent::SavingsBoxBalanceUpdated { .. }
        | GoalsEvent::FixedBillRegistered { .. }
        | GoalsEvent::FixedBillUpdated { .. }
        | GoalsEvent::SavingsGroupCreated { .. }
        | GoalsEvent::GroupMovementDetected { .. }
        | GoalsEvent::GroupMovementAssigned { .. }
        | GoalsEvent::GroupMovementReturned { .. }
        | GoalsEvent::GroupMovementSplit { .. }
        | GoalsEvent::SavingsGroupShared { .. }
        | GoalsEvent::GroupShareMoved { .. }
        | GoalsEvent::SavingsGroupRemoved { .. } => return Ok(None),
    }))
}

// ---------- reação ----------

/// O único avatar reage ao evento (AV2). O primeiro evento cria o avatar
/// (AV6); num conflito ou numa criação simultânea, relê e refaz.
pub(crate) fn react_avatar(
    repo: &(impl AvatarRepository + ?Sized),
    input: &AvatarInbound,
    today: Date,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let stored = repo
            .by_id(&AvatarId::single())
            .map_err(|_| Failure::Technical)?;
        let is_new = stored.is_none();
        let mut a = stored.unwrap_or_else(|| Avatar::start(AvatarId::single(), today));
        apply(&mut a, input.clone(), today);
        let saved = if is_new {
            repo.add(&mut a)
        } else {
            repo.save(&mut a)
        };
        match saved {
            Ok(()) => return Ok(()),
            Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

fn apply(a: &mut Avatar, input: AvatarInbound, today: Date) {
    match input {
        AvatarInbound::DailyLimit { date, met } => a.record_daily_limit(date, met, today),
        AvatarInbound::BillOverdue(id, m) => a.fixed_bill_overdue(id, m, today),
        AvatarInbound::BillPaid(id, m) => a.fixed_bill_paid(id, m, today),
        AvatarInbound::BillRemoved(id) => a.fixed_bill_removed(id, today),
        AvatarInbound::ContributionMissed(id, m) => a.contribution_missed(id, m, today),
        AvatarInbound::ContributionRecorded(id, m) => a.contribution_recorded(id, m, today),
        AvatarInbound::BoxClosed(id) => a.savings_box_closed(id, today),
    }
}

//! Goals ligado a Ingestion e ao Daily Limit (GW1–GW6). Os três contextos não
//! dependem um do outro: as traduções e as reações acontecem aqui.

use std::sync::Mutex;

use daily_limit::DailyLimitRepository;
use goals::in_memory::InMemoryGoalsStore;
use goals::{
    Candidate, FixedBillRepository, GoalsError, GoalsEvent, MatchKind, PositionReading,
    Recognition, SavingsBoxRepository, SavingsGroup, SavingsGroupId, SavingsGroupRepository,
    TransactionToMatch, recognize,
};
use ingestion::{IngestionEvent, TransactionRepository};
use time::{Date, OffsetDateTime};

use crate::months::{CURRENCY, current_daily_limit};
use crate::open_finance::SettingsError;
use crate::reactions::{Failure, MAX_ATTEMPTS, RefusalReason};

/// Dia padrão do aporte até o usuário mudar (G5).
pub const DEFAULT_CONTRIBUTION_DAY: u8 = 10;

// ---------- portas ----------

/// Os eventos do Goals na outbox, com número de sequência crescente.
pub trait GoalsEventLog {
    /// Até `max` eventos com número maior que `after`, em ordem.
    fn read_goals_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, GoalsEvent)>, goals::RepositoryError>;
}

impl GoalsEventLog for InMemoryGoalsStore {
    fn read_goals_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, GoalsEvent)>, goals::RepositoryError> {
        Ok((1u64..)
            .zip(self.outbox()?)
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .collect())
    }
}

/// Tudo o que o Goals guarda, mais a sua outbox.
pub trait GoalsStorage:
    SavingsBoxRepository + FixedBillRepository + SavingsGroupRepository + GoalsEventLog + Send + Sync
{
}

impl<T> GoalsStorage for T where
    T: SavingsBoxRepository
        + FixedBillRepository
        + SavingsGroupRepository
        + GoalsEventLog
        + Send
        + Sync
        + ?Sized
{
}

/// Onde fica o dia padrão do aporte (GW6).
pub trait GoalsSettings: Send + Sync {
    /// O dia gravado, ou 10 se nunca foi mudado.
    fn default_contribution_day(&self) -> Result<u8, SettingsError>;
    fn set_default_contribution_day(&self, day: u8) -> Result<(), SettingsError>;
}

#[derive(Default)]
pub struct InMemoryGoalsSettings(Mutex<Option<u8>>);

impl GoalsSettings for InMemoryGoalsSettings {
    fn default_contribution_day(&self) -> Result<u8, SettingsError> {
        Ok(self
            .0
            .lock()
            .map_err(|_| SettingsError)?
            .unwrap_or(DEFAULT_CONTRIBUTION_DAY))
    }

    fn set_default_contribution_day(&self, day: u8) -> Result<(), SettingsError> {
        *self.0.lock().map_err(|_| SettingsError)? = Some(day);
        Ok(())
    }
}

/// Um empate do reconhecimento à espera da escolha do usuário (GW5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTie {
    pub transaction_id: goals::TransactionId,
    pub how: MatchKind,
    pub candidates: Vec<Candidate>,
}

/// O armazenamento não respondeu. Sem detalhes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TieStoreError;

/// Onde ficam os empates (GW5). Um por transação.
pub trait TieStore: Send + Sync {
    /// Guarda o empate; se a transação já tem um, não faz nada.
    fn add_tie(&self, tie: &PendingTie) -> Result<(), TieStoreError>;
    /// Todos, em ordem de id da transação.
    fn ties(&self) -> Result<Vec<PendingTie>, TieStoreError>;
    /// Tira o empate e o devolve. Entre chamadas simultâneas, só uma o recebe.
    fn take_tie(
        &self,
        transaction_id: &goals::TransactionId,
    ) -> Result<Option<PendingTie>, TieStoreError>;
}

#[derive(Default)]
pub struct InMemoryTieStore(Mutex<Vec<PendingTie>>);

impl TieStore for InMemoryTieStore {
    fn add_tie(&self, tie: &PendingTie) -> Result<(), TieStoreError> {
        let mut ties = self.0.lock().map_err(|_| TieStoreError)?;
        if !ties.iter().any(|t| t.transaction_id == tie.transaction_id) {
            ties.push(tie.clone());
            ties.sort_by(|a, b| a.transaction_id.cmp(&b.transaction_id));
        }
        Ok(())
    }

    fn ties(&self) -> Result<Vec<PendingTie>, TieStoreError> {
        Ok(self.0.lock().map_err(|_| TieStoreError)?.clone())
    }

    fn take_tie(
        &self,
        transaction_id: &goals::TransactionId,
    ) -> Result<Option<PendingTie>, TieStoreError> {
        let mut ties = self.0.lock().map_err(|_| TieStoreError)?;
        let position = ties
            .iter()
            .position(|t| &t.transaction_id == transaction_id);
        Ok(position.map(|i| ties.remove(i)))
    }
}

// ---------- Ingestion → Goals ----------

/// Uma transação importada como o Goals a lê (conformista). Sem `Debug`:
/// leva valor e descrição (C3).
#[derive(Clone)]
pub(crate) struct ImportedForGoals {
    pub transaction_id: goals::TransactionId,
    pub date: Date,
    /// Saída de dinheiro tem valor negativo.
    pub amount: goals::Money,
    pub description: String,
}

/// `None`: evento que não interessa ao Goals. Só BRL (I5).
pub(crate) fn translate_for_goals(
    event: &IngestionEvent,
) -> Result<Option<ImportedForGoals>, Failure> {
    fn refused<E>(_: E) -> Failure {
        Failure::Refused(RefusalReason::Translation)
    }
    let IngestionEvent::TransactionImported {
        transaction_id,
        date,
        amount,
        description,
        ..
    } = event
    else {
        return Ok(None);
    };
    if amount.currency().as_str() != CURRENCY {
        return Err(Failure::Refused(RefusalReason::Translation));
    }
    Ok(Some(ImportedForGoals {
        transaction_id: goals::TransactionId::new(transaction_id.as_str()).map_err(refused)?,
        date: *date,
        amount: goals::Money::new(amount.amount(), CURRENCY).map_err(refused)?,
        description: description.clone(),
    }))
}

/// Por que a ligação de uma transação a um item não aconteceu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkError {
    /// Outro gravou o item depois da leitura: releia e reconheça de novo.
    Conflict,
    Refused(GoalsError),
    Technical,
}

fn saved(result: Result<(), goals::RepositoryError>) -> Result<(), LinkError> {
    result.map_err(|e| match e {
        goals::RepositoryError::Conflict => LinkError::Conflict,
        _ => LinkError::Technical,
    })
}

/// Manda o comando ao item escolhido: um só Aggregate.
pub(crate) fn link(
    goals: &(impl GoalsStorage + ?Sized),
    candidate: &Candidate,
    how: MatchKind,
    tx: &ImportedForGoals,
    now: OffsetDateTime,
) -> Result<(), LinkError> {
    let refused = LinkError::Refused;
    let tx_id = tx.transaction_id.clone();
    match candidate {
        Candidate::FixedBill(id) => {
            let mut bill = FixedBillRepository::by_id(goals, id)
                .map_err(|_| LinkError::Technical)?
                .ok_or(LinkError::Technical)?;
            bill.mark_paid(goals::YearMonth::of(tx.date), tx_id, now)
                .map_err(refused)?;
            saved(FixedBillRepository::save(goals, &mut bill))
        }
        Candidate::Contribution(id) | Candidate::Withdrawal(id) => {
            let mut b = SavingsBoxRepository::by_id(goals, id)
                .map_err(|_| LinkError::Technical)?
                .ok_or(LinkError::Technical)?;
            let amount = tx.amount.abs();
            if matches!(candidate, Candidate::Contribution(_)) {
                b.record_contribution(tx_id, tx.date, amount, how, now)
            } else {
                b.record_withdrawal(tx_id, tx.date, amount, now)
            }
            .map_err(refused)?;
            saved(SavingsBoxRepository::save(goals, &mut b))
        }
    }
}

/// FixedBill e SavingsBox reagem a TransactionImported (GW1). Num conflito,
/// relê tudo e reconhece de novo.
pub(crate) fn react_goals(
    goals: &(impl GoalsStorage + ?Sized),
    ties: &(impl TieStore + ?Sized),
    tx: &ImportedForGoals,
    default_contribution_day: u8,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let bills = FixedBillRepository::all(goals).map_err(|_| Failure::Technical)?;
        let boxes = SavingsBoxRepository::all(goals).map_err(|_| Failure::Technical)?;
        let to_match = TransactionToMatch {
            transaction_id: &tx.transaction_id,
            date: tx.date,
            amount: tx.amount,
            description: &tx.description,
        };
        match recognize(&to_match, &bills, &boxes, default_contribution_day) {
            Recognition::Nothing | Recognition::Already(_) => return Ok(()),
            Recognition::Tie { candidates, how } => {
                let tie = PendingTie {
                    transaction_id: tx.transaction_id.clone(),
                    how,
                    candidates,
                };
                return ties.add_tie(&tie).map_err(|_| Failure::Technical);
            }
            Recognition::One { candidate, how } => match link(goals, &candidate, how, tx, now) {
                Ok(()) => return Ok(()),
                Err(LinkError::Conflict) => {}
                Err(LinkError::Refused(e)) => {
                    return Err(Failure::Refused(RefusalReason::Goals(e)));
                }
                Err(LinkError::Technical) => return Err(Failure::Technical),
            },
        }
    }
    Err(Failure::Technical)
}

/// Uma transação de Ingestion como o Goals a lê. `None`: fora de BRL ou com
/// id que o Goals não aceita.
pub(crate) fn read_for_goals(t: &ingestion::Transaction) -> Option<ImportedForGoals> {
    if t.amount().currency().as_str() != CURRENCY {
        return None;
    }
    Some(ImportedForGoals {
        transaction_id: goals::TransactionId::new(t.transaction_id().as_str()).ok()?,
        date: t.date(),
        amount: goals::Money::new(t.amount().amount(), CURRENCY).ok()?,
        description: t.description().to_owned(),
    })
}

/// FixedBill reage ao próprio cadastro ou edição: procura o pagamento do mês
/// do evento entre as transações já importadas (PB1–PB4). Só liga à própria
/// conta; um pagamento claro vale mais que um empate. Conta paga no mês,
/// removida ou sumida não aparece no `recognize`, e nada acontece.
pub(crate) fn react_catch_up(
    goals: &(impl GoalsStorage + ?Sized),
    ties: &(impl TieStore + ?Sized),
    transactions: &(impl TransactionRepository + ?Sized),
    event: &GoalsEvent,
    default_contribution_day: u8,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let (GoalsEvent::FixedBillRegistered {
        fixed_bill_id,
        occurred_on,
        ..
    }
    | GoalsEvent::FixedBillUpdated {
        fixed_bill_id,
        occurred_on,
        ..
    }) = event
    else {
        return Ok(());
    };
    let month = goals::YearMonth::of(occurred_on.date());
    let day = |d: u8| Date::from_calendar_date(month.year(), month.month(), d);
    let (Ok(from), Ok(to)) = (day(1), day(month.last_day())) else {
        return Err(Failure::Technical);
    };
    let mut imported: Vec<ImportedForGoals> = transactions
        .transactions_between(from, to)
        .map_err(|_| Failure::Technical)?
        .iter()
        .filter_map(read_for_goals)
        .collect();
    imported.sort_by(|a, b| (a.date, &a.transaction_id).cmp(&(b.date, &b.transaction_id)));
    let target = Candidate::FixedBill(fixed_bill_id.clone());

    for _ in 0..MAX_ATTEMPTS {
        let bills = FixedBillRepository::all(goals).map_err(|_| Failure::Technical)?;
        let boxes = SavingsBoxRepository::all(goals).map_err(|_| Failure::Technical)?;
        let mut tied = Vec::new();
        let mut clear = None;
        for tx in &imported {
            let to_match = TransactionToMatch {
                transaction_id: &tx.transaction_id,
                date: tx.date,
                amount: tx.amount,
                description: &tx.description,
            };
            match recognize(&to_match, &bills, &boxes, default_contribution_day) {
                Recognition::One { candidate, how } if candidate == target => {
                    clear = Some((tx, how));
                    break;
                }
                Recognition::Tie { candidates, how } if candidates.contains(&target) => {
                    tied.push(PendingTie {
                        transaction_id: tx.transaction_id.clone(),
                        how,
                        candidates,
                    });
                }
                _ => {}
            }
        }
        let Some((tx, how)) = clear else {
            for tie in &tied {
                ties.add_tie(tie).map_err(|_| Failure::Technical)?;
            }
            return Ok(());
        };
        match link(goals, &target, how, tx, now) {
            Ok(()) | Err(LinkError::Refused(GoalsError::AlreadyPaidThisMonth)) => return Ok(()),
            Err(LinkError::Conflict) => {}
            Err(LinkError::Refused(e)) => return Err(Failure::Refused(RefusalReason::Goals(e))),
            Err(LinkError::Technical) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

/// Virada do dia (G5, OV1–OV5): conta atrasada e aporte perdido, um
/// Aggregate por transação. Num conflito, relê e confere de novo.
pub(crate) fn check_overdue(
    goals: &(impl GoalsStorage + ?Sized),
    today: Date,
    default_contribution_day: u8,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let month = goals::YearMonth::of(today);
    let bills = FixedBillRepository::all(goals).map_err(|_| Failure::Technical)?;
    for id in bills.iter().map(|b| b.id().clone()) {
        retry_on_conflict(|| {
            let Some(mut b) = FixedBillRepository::by_id(goals, &id)? else {
                return Ok(());
            };
            let before = b.is_overdue_in(month);
            b.check_overdue(today, now);
            if b.is_overdue_in(month) == before {
                return Ok(());
            }
            FixedBillRepository::save(goals, &mut b)
        })?;
    }
    let boxes = SavingsBoxRepository::all(goals).map_err(|_| Failure::Technical)?;
    for id in boxes.iter().map(|b| b.id().clone()) {
        retry_on_conflict(|| {
            let Some(mut b) = SavingsBoxRepository::by_id(goals, &id)? else {
                return Ok(());
            };
            let before = b.missed_contribution_in(month);
            b.check_contribution(today, default_contribution_day, now);
            if b.missed_contribution_in(month) == before {
                return Ok(());
            }
            SavingsBoxRepository::save(goals, &mut b)
        })?;
    }
    Ok(())
}

fn retry_on_conflict(
    mut attempt: impl FnMut() -> Result<(), goals::RepositoryError>,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        match attempt() {
            Ok(()) => return Ok(()),
            Err(goals::RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

/// Vira o mês de cada caixinha, uma por transação (GW2).
pub(crate) fn turn_months(
    goals: &(impl GoalsStorage + ?Sized),
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let month = goals::YearMonth::of(today);
    let boxes = SavingsBoxRepository::all(goals).map_err(|_| Failure::Technical)?;
    for id in boxes
        .iter()
        .filter(|b| b.month() < month)
        .map(|b| b.id().clone())
    {
        let mut turned = false;
        for _ in 0..MAX_ATTEMPTS {
            let mut b = SavingsBoxRepository::by_id(goals, &id)
                .map_err(|_| Failure::Technical)?
                .ok_or(Failure::Technical)?;
            if b.month() >= month {
                turned = true;
                break;
            }
            b.turn_month(today, now).map_err(|_| Failure::Technical)?;
            match SavingsBoxRepository::save(goals, &mut b) {
                Ok(()) => {
                    turned = true;
                    break;
                }
                Err(goals::RepositoryError::Conflict) => {}
                Err(_) => return Err(Failure::Technical),
            }
        }
        if !turned {
            return Err(Failure::Technical);
        }
    }
    Ok(())
}

// ---------- grupos do banco (CX10) ----------

/// Uma aplicação do Ingestion como o Goals a lê (conformista). Sem `Debug`:
/// leva valores.
pub(crate) struct PositionForGoals {
    position_id: String,
    asset_name: String,
    value: goals::Money,
    applied: goals::Money,
}

/// `None`: evento que não é de aplicação, fora de BRL ou sem o valor
/// aplicado (gravado antes do CX6).
pub(crate) fn translate_position_for_goals(event: &IngestionEvent) -> Option<PositionForGoals> {
    let IngestionEvent::InvestmentPositionUpdated {
        investment_position_id,
        asset_name,
        value,
        applied: Some(applied),
        ..
    } = event
    else {
        return None;
    };
    if value.currency().as_str() != CURRENCY || applied.currency().as_str() != CURRENCY {
        return None;
    }
    Some(PositionForGoals {
        position_id: investment_position_id.as_str().to_owned(),
        asset_name: asset_name.clone(),
        value: goals::Money::new(value.amount(), CURRENCY).ok()?,
        applied: goals::Money::new(applied.amount(), CURRENCY).ok()?,
    })
}

/// Lê, aplica e grava o grupo; num conflito, relê e refaz. Só grava se o
/// grupo mudou. Grupo sumido: nada a fazer.
pub(crate) fn change_group(
    goals: &(impl GoalsStorage + ?Sized),
    id: &SavingsGroupId,
    command: impl Fn(&mut SavingsGroup) -> Result<(), GoalsError>,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let Some(mut g) =
            SavingsGroupRepository::by_id(goals, id).map_err(|_| Failure::Technical)?
        else {
            return Ok(());
        };
        let before = g.snapshot();
        command(&mut g).map_err(|e| Failure::Refused(RefusalReason::Goals(e)))?;
        if g.snapshot() == before {
            return Ok(());
        }
        match SavingsGroupRepository::save(goals, &mut g) {
            Ok(()) => return Ok(()),
            Err(goals::RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

/// Cada grupo lê a aplicação; só o do mesmo nome muda (CX7).
pub(crate) fn react_groups(
    goals: &(impl GoalsStorage + ?Sized),
    position: &PositionForGoals,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let reading = PositionReading {
        position_id: &position.position_id,
        asset_name: &position.asset_name,
        value: position.value,
        applied: position.applied,
    };
    let Ok(id) = SavingsGroup::id_for(&position.asset_name) else {
        return Ok(());
    };
    change_group(goals, &id, |g| g.observe(&reading, today, now))
}

/// Como a caixinha respondeu a um comando vindo do grupo.
enum BoxAnswer {
    Done,
    /// Recusou por regra, ou não existe: o grupo desfaz o que segurou.
    Refused,
}

fn change_box_for_group(
    goals: &(impl GoalsStorage + ?Sized),
    id: &goals::SavingsBoxId,
    command: impl Fn(&mut goals::SavingsBox) -> Result<(), GoalsError>,
) -> Result<BoxAnswer, Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let Some(mut b) = SavingsBoxRepository::by_id(goals, id).map_err(|_| Failure::Technical)?
        else {
            return Ok(BoxAnswer::Refused);
        };
        if command(&mut b).is_err() {
            return Ok(BoxAnswer::Refused);
        }
        match SavingsBoxRepository::save(goals, &mut b) {
            Ok(()) => return Ok(BoxAnswer::Done),
            Err(goals::RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

/// As caixinhas reagem ao grupo, e o grupo às caixinhas (CX10). A recusa da
/// caixinha vira devolução: o movimento volta e a parte sai do grupo.
pub(crate) fn react_group_events(
    goals: &(impl GoalsStorage + ?Sized),
    event: &GoalsEvent,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    match event {
        GoalsEvent::SavingsGroupShared {
            savings_group_id,
            version,
            shares,
            ..
        } => {
            for share in shares {
                let answer = change_box_for_group(goals, &share.savings_box_id, |b| {
                    b.apply_group_share(savings_group_id, *version, share, now)
                })?;
                if let BoxAnswer::Refused = answer {
                    change_group(goals, savings_group_id, |g| {
                        g.release_box(&share.savings_box_id, now)
                    })?;
                }
            }
            Ok(())
        }
        GoalsEvent::GroupMovementAssigned {
            savings_group_id,
            movement,
            assigned: Some(assigned),
            ..
        } => {
            let box_id = &assigned.share.savings_box_id;
            let answer = change_box_for_group(goals, box_id, |b| {
                b.record_group_movement(savings_group_id, movement, assigned, now)
            })?;
            if let BoxAnswer::Refused = answer {
                change_group(goals, savings_group_id, |g| {
                    g.return_movement(movement.number, now)?;
                    g.release_box(box_id, now)
                })?;
            }
            Ok(())
        }
        // MV2: a caixinha fica com a parte nova; se recusar, ela volta ao fora.
        GoalsEvent::GroupShareMoved {
            savings_group_id,
            assigned,
            ..
        } => {
            let box_id = &assigned.share.savings_box_id;
            let answer = change_box_for_group(goals, box_id, |b| {
                b.apply_group_move(savings_group_id, assigned, now)
            })?;
            if let BoxAnswer::Refused = answer {
                change_group(goals, savings_group_id, |g| g.release_box(box_id, now))?;
            }
            Ok(())
        }
        // UG2: só as caixinhas do evento, e só se ainda seguem o grupo.
        GoalsEvent::SavingsGroupRemoved {
            savings_group_id,
            savings_box_ids,
            ..
        } => {
            for box_id in savings_box_ids {
                change_box_for_group(goals, box_id, |b| b.unlink_group(savings_group_id, now))?;
            }
            Ok(())
        }
        GoalsEvent::SavingsBoxClosed { savings_box_id, .. } => {
            let groups = SavingsGroupRepository::all(goals).map_err(|_| Failure::Technical)?;
            for g in groups.iter().filter(|g| {
                g.shares()
                    .iter()
                    .any(|s| &s.savings_box_id == savings_box_id)
            }) {
                change_group(goals, g.id(), |g| g.release_box(savings_box_id, now))?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

// ---------- Goals → Daily Limit ----------

/// Um evento do Goals na forma em que o Daily Limit o recebe
/// (Customer/Supplier).
#[derive(Clone)]
pub(crate) enum DailyLimitFromGoals {
    Contribution {
        savings_box_id: daily_limit::SavingsBoxId,
        monthly: daily_limit::Money,
    },
    Contributed {
        savings_box_id: daily_limit::SavingsBoxId,
        transaction_id: daily_limit::TransactionId,
        amount: daily_limit::Money,
        month: daily_limit::YearMonth,
    },
    Bill {
        fixed_bill_id: daily_limit::FixedBillId,
        amount: daily_limit::Money,
        due_day: u8,
    },
    BillPaid {
        fixed_bill_id: daily_limit::FixedBillId,
        transaction_id: daily_limit::TransactionId,
        month: daily_limit::YearMonth,
    },
    BillRemoved(daily_limit::FixedBillId),
    BoxClosed(daily_limit::SavingsBoxId),
}

fn dl_money(m: &goals::Money) -> Result<daily_limit::Money, Failure> {
    daily_limit::Money::new(m.amount(), m.currency().as_str())
        .map_err(|_| Failure::Refused(RefusalReason::Translation))
}

fn dl_month(m: goals::YearMonth) -> daily_limit::YearMonth {
    daily_limit::YearMonth::new(m.year(), m.month())
}

fn dl_id<T, E>(result: Result<T, E>) -> Result<T, Failure> {
    result.map_err(|_| Failure::Refused(RefusalReason::Translation))
}

/// `None`: evento que não muda o limite (G10).
pub(crate) fn translate_for_daily_limit(
    event: &GoalsEvent,
) -> Result<Option<DailyLimitFromGoals>, Failure> {
    let box_id = |id: &goals::SavingsBoxId| dl_id(daily_limit::SavingsBoxId::new(id.as_str()));
    let bill_id = |id: &goals::FixedBillId| dl_id(daily_limit::FixedBillId::new(id.as_str()));
    let tx_id = |id: &goals::TransactionId| dl_id(daily_limit::TransactionId::new(id.as_str()));
    Ok(Some(match event {
        GoalsEvent::SavingsBoxCreated {
            savings_box_id,
            monthly_contribution,
            ..
        }
        | GoalsEvent::SavingsBoxUpdated {
            savings_box_id,
            monthly_contribution,
            ..
        }
        | GoalsEvent::MonthlyContributionRecalculated {
            savings_box_id,
            monthly_contribution,
            ..
        } => DailyLimitFromGoals::Contribution {
            savings_box_id: box_id(savings_box_id)?,
            monthly: dl_money(monthly_contribution)?,
        },
        GoalsEvent::ContributionRecorded {
            savings_box_id,
            amount,
            transaction_id,
            month,
            ..
        } => DailyLimitFromGoals::Contributed {
            savings_box_id: box_id(savings_box_id)?,
            transaction_id: tx_id(transaction_id)?,
            amount: dl_money(amount)?,
            month: dl_month(*month),
        },
        GoalsEvent::FixedBillRegistered {
            fixed_bill_id,
            amount,
            due_day,
            ..
        }
        | GoalsEvent::FixedBillUpdated {
            fixed_bill_id,
            amount,
            due_day,
            ..
        } => DailyLimitFromGoals::Bill {
            fixed_bill_id: bill_id(fixed_bill_id)?,
            amount: dl_money(amount)?,
            due_day: *due_day,
        },
        GoalsEvent::FixedBillPaid {
            fixed_bill_id,
            month_status,
            transaction_id,
            ..
        } => DailyLimitFromGoals::BillPaid {
            fixed_bill_id: bill_id(fixed_bill_id)?,
            transaction_id: tx_id(transaction_id)?,
            month: dl_month(month_status.month),
        },
        GoalsEvent::FixedBillRemoved { fixed_bill_id, .. } => {
            DailyLimitFromGoals::BillRemoved(bill_id(fixed_bill_id)?)
        }
        GoalsEvent::SavingsBoxClosed { savings_box_id, .. } => {
            DailyLimitFromGoals::BoxClosed(box_id(savings_box_id)?)
        }
        GoalsEvent::SavingsBoxBalanceUpdated { .. }
        | GoalsEvent::FixedBillOverdue { .. }
        | GoalsEvent::ContributionMissed { .. }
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

/// O DailyLimit do mês de hoje reage ao evento do Goals (GW1, GW4).
pub(crate) fn react_daily_limit_from_goals(
    repo: &(impl DailyLimitRepository + ?Sized),
    input: &DailyLimitFromGoals,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let mut dl = current_daily_limit(repo, today, now)?;
        match input.clone() {
            DailyLimitFromGoals::Contribution {
                savings_box_id,
                monthly,
            } => dl.set_goal_contribution(savings_box_id, monthly, now),
            DailyLimitFromGoals::Contributed {
                savings_box_id,
                transaction_id,
                amount,
                month,
            } => dl.record_goal_contribution(savings_box_id, transaction_id, amount, month, now),
            DailyLimitFromGoals::Bill {
                fixed_bill_id,
                amount,
                due_day,
            } => dl.register_fixed_bill(fixed_bill_id, amount, due_day, now),
            DailyLimitFromGoals::BillPaid {
                fixed_bill_id,
                transaction_id,
                month,
            } => dl.mark_fixed_bill_paid(fixed_bill_id, transaction_id, month, now),
            DailyLimitFromGoals::BillRemoved(id) => dl.remove_fixed_bill(id, now),
            DailyLimitFromGoals::BoxClosed(id) => dl.remove_goal_contribution(id, now),
        }
        .map_err(|e| Failure::Refused(RefusalReason::DailyLimit(e)))?;
        match repo.save(&mut dl) {
            Ok(()) => return Ok(()),
            Err(daily_limit::RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

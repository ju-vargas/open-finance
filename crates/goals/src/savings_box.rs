//! Aggregate SavingsBox: meta, prazo, valor guardado, aportes e aporte mensal.

use std::collections::BTreeSet;

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use crate::text::{MAX_TEXT_LEN, keyword, valid_day, validated};
use crate::{
    AssignedShare, BoxShare, GoalsError, GoalsEvent, GroupMovement, GroupMovementKind, Money,
    SavingsBoxId, SavingsGroupId, TransactionId, YearMonth,
};

type Result<T> = std::result::Result<T, GoalsError>;

/// Os dados que o usuário informa ao criar ou editar uma caixinha.
#[derive(Debug, Clone)]
pub struct SavingsBoxDetails<'a> {
    pub name: &'a str,
    pub goal: Money,
    pub deadline: Date,
    /// Sem dia próprio, vale o padrão dos ajustes (G5).
    pub contribution_day: Option<u8>,
    pub match_keyword: Option<&'a str>,
}

/// Como uma transação foi ligada ao item (G4, G12).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Keyword,
    AmountAndDate,
    /// Movimento do grupo do banco que o usuário atribuiu (CX8).
    Assigned,
}

/// Aporte reconhecido numa transação de Ingestion.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub month: YearMonth,
    pub amount: Money,
    pub transaction_id: TransactionId,
    pub how: MatchKind,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementKind {
    Contribution,
    Withdrawal,
    Yield,
}

/// Movimento do valor guardado (G2).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavingsBoxMovement {
    pub kind: MovementKind,
    pub month: YearMonth,
    /// Positivo; num rendimento, negativo é perda (G14).
    pub amount: Money,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
/// Resgate reconhecido numa transação de Ingestion (G2, G13).
pub struct Withdrawal {
    pub month: YearMonth,
    pub amount: Money,
    pub transaction_id: TransactionId,
}

/// O estado de uma caixinha, só dados (P6).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavingsBoxSnapshot {
    pub id: SavingsBoxId,
    pub name: String,
    pub goal: Money,
    pub deadline: Date,
    pub contribution_day: Option<u8>,
    pub match_keyword: Option<String>,
    pub saved_amount: Money,
    pub month: YearMonth,
    pub monthly_contribution: Money,
    pub contributions: Vec<Contribution>,
    pub withdrawals: Vec<Withdrawal>,
    pub yields_this_month: Money,
    pub closed: bool,
    /// `None` quando a linha não tem a data: checada normalmente (OV3).
    #[cfg_attr(feature = "serde", serde(default))]
    pub created_on: Option<Date>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeSet::is_empty")
    )]
    pub missed_months: BTreeSet<YearMonth>,
    /// O grupo do banco que a caixinha segue (CX8).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub group: Option<SavingsGroupId>,
    /// A última versão das partes do grupo aplicada (CX8).
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub group_version: u64,
}

#[cfg(feature = "serde")]
fn is_zero(n: &u64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavingsBoxStatus {
    InProgress,
    /// G3: os aportes do mês somam o aporte mensal.
    FulfilledThisMonth,
    /// G1: o mês do prazo já passou.
    DeadlinePassed,
    /// O valor guardado chegou à meta.
    Concluded,
    Closed,
}

#[derive(Debug, Clone)]
pub struct SavingsBox {
    id: SavingsBoxId,
    name: String,
    goal: Money,
    deadline: Date,
    contribution_day: Option<u8>,
    match_keyword: Option<String>,
    saved_amount: Money,
    /// O mês a que `monthly_contribution` se refere.
    month: YearMonth,
    monthly_contribution: Money,
    contributions: Vec<Contribution>,
    withdrawals: Vec<Withdrawal>,
    /// Rendimentos do mês atual; só contam para a base do aporte (G10).
    yields_this_month: Money,
    closed: bool,
    created_on: Option<Date>,
    /// Os meses em que o `ContributionMissed` já foi levantado (OV2).
    missed_months: BTreeSet<YearMonth>,
    group: Option<SavingsGroupId>,
    group_version: u64,
    version: u64,
    events: Vec<GoalsEvent>,
}

struct Checked {
    name: String,
    goal: Money,
    deadline: Date,
    contribution_day: Option<u8>,
    match_keyword: Option<String>,
}

/// Só BRL (I5).
const CURRENCY: &str = "BRL";

fn check(details: &SavingsBoxDetails<'_>, month: YearMonth) -> Result<Checked> {
    if details.goal.currency().as_str() != CURRENCY {
        return Err(GoalsError::CurrencyMismatch);
    }
    if !details.goal.is_positive() {
        return Err(GoalsError::NonPositiveGoal);
    }
    if YearMonth::of(details.deadline) < month {
        return Err(GoalsError::DeadlineInPast);
    }
    Ok(Checked {
        name: validated(details.name, MAX_TEXT_LEN)?,
        goal: details.goal,
        deadline: details.deadline,
        contribution_day: details.contribution_day.map(valid_day).transpose()?,
        match_keyword: keyword(details.match_keyword)?,
    })
}

impl SavingsBox {
    /// CreateSavingsBox.
    pub fn create(
        id: SavingsBoxId,
        details: SavingsBoxDetails<'_>,
        initial_amount: Money,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<Self> {
        let month = YearMonth::of(today);
        let c = check(&details, month)?;
        if initial_amount.currency() != c.goal.currency() {
            return Err(GoalsError::CurrencyMismatch);
        }
        if initial_amount.is_negative() {
            return Err(GoalsError::NegativeAmount);
        }
        let zero = Money::zero(c.goal.currency());
        let mut b = Self {
            id,
            name: c.name,
            goal: c.goal,
            deadline: c.deadline,
            contribution_day: c.contribution_day,
            match_keyword: c.match_keyword,
            saved_amount: initial_amount,
            month,
            monthly_contribution: zero,
            contributions: Vec::new(),
            withdrawals: Vec::new(),
            yields_this_month: zero,
            closed: false,
            created_on: Some(today),
            missed_months: BTreeSet::new(),
            group: None,
            group_version: 0,
            version: 0,
            events: Vec::new(),
        };
        b.monthly_contribution = b.compute_monthly()?;
        b.events.push(GoalsEvent::SavingsBoxCreated {
            savings_box_id: b.id.clone(),
            occurred_on: now,
            goal: b.goal,
            deadline: b.deadline,
            monthly_contribution: b.monthly_contribution,
        });
        Ok(b)
    }

    /// UpdateSavingsBox (G7): recalcula o aporte do mês sobre a mesma base (G10).
    pub fn update(&mut self, details: SavingsBoxDetails<'_>, now: OffsetDateTime) -> Result<()> {
        self.ensure_open()?;
        let c = check(&details, self.month)?;
        if c.goal.currency() != self.goal.currency() {
            return Err(GoalsError::CurrencyMismatch);
        }
        let mut next = self.clone();
        next.name = c.name;
        next.goal = c.goal;
        next.deadline = c.deadline;
        next.contribution_day = c.contribution_day;
        next.match_keyword = c.match_keyword;
        next.monthly_contribution = next.compute_monthly()?;
        next.events.push(GoalsEvent::SavingsBoxUpdated {
            savings_box_id: next.id.clone(),
            occurred_on: now,
            monthly_contribution: next.monthly_contribution,
        });
        *self = next;
        Ok(())
    }

    /// CloseSavingsBox (G7). Encerrar de novo não faz nada.
    pub fn close(&mut self, now: OffsetDateTime) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        self.monthly_contribution = Money::zero(self.goal.currency());
        self.events.push(GoalsEvent::SavingsBoxClosed {
            savings_box_id: self.id.clone(),
            occurred_on: now,
        });
        Ok(())
    }

    /// Virada do mês: recalcula o aporte (MonthlyContributionRecalculated).
    /// Virar para o mesmo mês, ou para trás, não faz nada.
    pub fn turn_month(&mut self, today: Date, now: OffsetDateTime) -> Result<()> {
        let month = YearMonth::of(today);
        if month <= self.month {
            return Ok(());
        }
        let mut next = self.clone();
        next.month = month;
        next.yields_this_month = Money::zero(self.goal.currency());
        if next.closed {
            *self = next;
            return Ok(());
        }
        next.monthly_contribution = next.compute_monthly()?;
        next.events
            .push(GoalsEvent::MonthlyContributionRecalculated {
                savings_box_id: next.id.clone(),
                occurred_on: now,
                monthly_contribution: next.monthly_contribution,
            });
        *self = next;
        Ok(())
    }

    /// Reação a TransactionImported: aporte reconhecido (G3, G4, G12).
    /// A mesma transação nunca conta duas vezes.
    pub fn record_contribution(
        &mut self,
        transaction_id: TransactionId,
        date: Date,
        amount: Money,
        how: MatchKind,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.add_contribution(transaction_id, date, amount, how, now)?;
        self.settle_concluded(now);
        Ok(())
    }

    fn add_contribution(
        &mut self,
        transaction_id: TransactionId,
        date: Date,
        amount: Money,
        how: MatchKind,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.ensure_open()?;
        self.ensure_currency(amount)?;
        if !amount.is_positive() {
            return Err(GoalsError::NonPositiveAmount);
        }
        if self.holds(&transaction_id) {
            return Ok(());
        }
        if !self.existed_on(date) {
            return Err(GoalsError::BeforeCreation);
        }
        let month = YearMonth::of(date);
        if how == MatchKind::AmountAndDate && self.linked_by_amount_in(month) {
            return Err(GoalsError::AlreadyLinkedThisMonth);
        }
        let saved = self.saved_amount.checked_add(amount)?;
        self.saved_amount = saved;
        self.contributions.push(Contribution {
            month,
            amount,
            transaction_id: transaction_id.clone(),
            how,
        });
        self.events.push(GoalsEvent::ContributionRecorded {
            savings_box_id: self.id.clone(),
            occurred_on: now,
            amount,
            transaction_id,
            month,
        });
        Ok(())
    }

    /// Reação a TransactionImported: resgate reconhecido pela palavra-chave
    /// (G2, G13). Não desfaz o aporte cumprido do mês.
    pub fn record_withdrawal(
        &mut self,
        transaction_id: TransactionId,
        date: Date,
        amount: Money,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.ensure_open()?;
        self.ensure_currency(amount)?;
        if !amount.is_positive() {
            return Err(GoalsError::NonPositiveAmount);
        }
        if self.holds(&transaction_id) {
            return Ok(());
        }
        if !self.existed_on(date) {
            return Err(GoalsError::BeforeCreation);
        }
        let saved = self.saved_amount.checked_sub(amount)?;
        if saved.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        let month = YearMonth::of(date);
        self.saved_amount = saved;
        self.withdrawals.push(Withdrawal {
            month,
            amount,
            transaction_id,
        });
        self.push_balance(MovementKind::Withdrawal, month, amount, now);
        Ok(())
    }

    /// RecordSavingsBoxYield (G2, G14): ganho ou perda, diferente de zero.
    pub fn record_yield(&mut self, amount: Money, today: Date, now: OffsetDateTime) -> Result<()> {
        self.ensure_open()?;
        if self.group.is_some() {
            return Err(GoalsError::LinkedToGroup);
        }
        self.ensure_currency(amount)?;
        if amount.amount().is_zero() {
            return Err(GoalsError::ZeroYield);
        }
        let saved = self.saved_amount.checked_add(amount)?;
        if saved.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        let month = YearMonth::of(today);
        if month == self.month {
            self.yields_this_month = self.yields_this_month.checked_add(amount)?;
        }
        self.saved_amount = saved;
        self.push_balance(MovementKind::Yield, month, amount, now);
        self.settle_concluded(now);
        Ok(())
    }

    /// Reação a SavingsGroupShared (CX8). A primeira parte liga a caixinha
    /// ao grupo e vira o valor guardado, como numa edição (G7, G10). Depois,
    /// a parte de uma versão nova vira o guardado, e a diferença é rendimento
    /// (G14). Versão já vista e caixinha encerrada não mudam nada.
    pub fn apply_group_share(
        &mut self,
        group: &SavingsGroupId,
        version: u64,
        share: &BoxShare,
        now: OffsetDateTime,
    ) -> Result<()> {
        if self.closed {
            return Ok(());
        }
        self.ensure_currency(share.amount)?;
        if share.amount.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        match &self.group {
            Some(mine) if mine != group => Err(GoalsError::OtherGroup),
            Some(_) if version <= self.group_version => Ok(()),
            Some(_) => {
                let change = share.amount.checked_sub(self.saved_amount)?;
                self.group_version = version;
                if change.amount().is_zero() {
                    return Ok(());
                }
                self.saved_amount = share.amount;
                self.yields_this_month = self.yields_this_month.checked_add(change)?;
                self.push_balance(MovementKind::Yield, self.month, change, now);
                self.settle_concluded(now);
                Ok(())
            }
            None => {
                let mut next = self.clone();
                next.rebase(group, share.amount, now)?;
                next.group_version = version;
                *self = next;
                Ok(())
            }
        }
    }

    /// Reação a GroupMovementAssigned (CX8). Liga a caixinha se ainda não
    /// estiver ligada; a aplicação vira aporte do mês e o resgate baixa o
    /// guardado; no fim, o guardado é a parte do evento. O movimento de antes
    /// da criação já estava no valor inicial (SL5): só a parte vale. Versão já
    /// vista não muda nada.
    pub fn record_group_movement(
        &mut self,
        group: &SavingsGroupId,
        movement: &GroupMovement,
        assigned: &AssignedShare,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.ensure_open()?;
        match &self.group {
            Some(mine) if mine != group => return Err(GoalsError::OtherGroup),
            Some(_) if assigned.version <= self.group_version => return Ok(()),
            _ => {}
        }
        let share = assigned.share.amount;
        self.ensure_currency(share)?;
        if share.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        let mut next = self.clone();
        if !next.existed_on(movement.date) {
            next.rebase(group, share, now)?;
        } else {
            let signed = match movement.kind {
                GroupMovementKind::Application => movement.amount,
                GroupMovementKind::Withdrawal => movement.amount.negated(),
            };
            if next.group.is_none() {
                next.rebase(group, share.checked_sub(signed)?, now)?;
            }
            let transaction_id = group_movement_id(group, movement.number)?;
            match movement.kind {
                GroupMovementKind::Application => next.add_contribution(
                    transaction_id,
                    movement.date,
                    movement.amount,
                    MatchKind::Assigned,
                    now,
                )?,
                GroupMovementKind::Withdrawal => {
                    next.record_withdrawal(transaction_id, movement.date, movement.amount, now)?;
                }
            }
            let change = share.checked_sub(next.saved_amount)?;
            if !change.amount().is_zero() {
                next.saved_amount = share;
                next.yields_this_month = next.yields_this_month.checked_add(change)?;
                next.push_balance(MovementKind::Yield, next.month, change, now);
            }
            next.settle_concluded(now);
        }
        next.group_version = assigned.version;
        *self = next;
        Ok(())
    }

    /// Reação a GroupShareMoved (MV2): a parte nova vira o valor guardado
    /// como numa edição, sem aporte nem rendimento; a caixinha sem grupo passa
    /// a seguir este. Versão já vista não muda nada.
    pub fn apply_group_move(
        &mut self,
        group: &SavingsGroupId,
        assigned: &AssignedShare,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.ensure_open()?;
        match &self.group {
            Some(mine) if mine != group => return Err(GoalsError::OtherGroup),
            Some(_) if assigned.version <= self.group_version => return Ok(()),
            _ => {}
        }
        self.ensure_currency(assigned.share.amount)?;
        let mut next = self.clone();
        next.rebase(group, assigned.share.amount, now)?;
        next.group_version = assigned.version;
        *self = next;
        Ok(())
    }

    /// Reação a SavingsGroupRemoved (UG2): a caixinha que segue o grupo volta
    /// a ser manual, com o valor de hoje e o aporte do mês igual. De outro
    /// grupo, já solta ou encerrada: nada muda.
    pub fn unlink_group(&mut self, group: &SavingsGroupId, _now: OffsetDateTime) -> Result<()> {
        if self.closed || self.group.as_ref() != Some(group) {
            return Ok(());
        }
        self.group = None;
        self.group_version = 0;
        Ok(())
    }

    /// Liga ao grupo com um novo valor guardado, como numa edição (G7, G10).
    fn rebase(&mut self, group: &SavingsGroupId, saved: Money, now: OffsetDateTime) -> Result<()> {
        if saved.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        self.group = Some(group.clone());
        self.saved_amount = saved;
        self.monthly_contribution = self.compute_monthly()?;
        self.events.push(GoalsEvent::SavingsBoxUpdated {
            savings_box_id: self.id.clone(),
            occurred_on: now,
            monthly_contribution: self.monthly_contribution,
        });
        Ok(())
    }

    pub fn group(&self) -> Option<&SavingsGroupId> {
        self.group.as_ref()
    }

    /// Virada do dia (G5, OV2, OV3): o dia do aporte passou e o aporte do
    /// mês não está cumprido. Uma vez por mês; nunca no mês da criação se a
    /// caixinha nasceu depois do dia.
    pub fn check_contribution(&mut self, today: Date, default_day: u8, now: OffsetDateTime) {
        let month = YearMonth::of(today);
        let day = self.contribution_day.unwrap_or(default_day);
        let born_late = self
            .created_on
            .is_some_and(|c| YearMonth::of(c) == month && c.day() > day);
        let missed = self.month == month
            && self.status() == SavingsBoxStatus::InProgress
            && self.monthly_contribution.is_positive()
            && today.day() > day
            && !born_late
            && !self.missed_months.contains(&month);
        if !missed {
            return;
        }
        self.missed_months.insert(month);
        self.events.push(GoalsEvent::ContributionMissed {
            savings_box_id: self.id.clone(),
            occurred_on: now,
            month,
        });
    }

    pub fn missed_contribution_in(&self, month: YearMonth) -> bool {
        self.missed_months.contains(&month)
    }

    pub fn snapshot(&self) -> SavingsBoxSnapshot {
        SavingsBoxSnapshot {
            id: self.id.clone(),
            name: self.name.clone(),
            goal: self.goal,
            deadline: self.deadline,
            contribution_day: self.contribution_day,
            match_keyword: self.match_keyword.clone(),
            saved_amount: self.saved_amount,
            month: self.month,
            monthly_contribution: self.monthly_contribution,
            contributions: self.contributions.clone(),
            withdrawals: self.withdrawals.clone(),
            yields_this_month: self.yields_this_month,
            closed: self.closed,
            created_on: self.created_on,
            missed_months: self.missed_months.clone(),
            group: self.group.clone(),
            group_version: self.group_version,
        }
    }

    /// Reconstrói a partir de um snapshot, validando tudo de novo e sem
    /// levantar evento (P6). O aporte do mês vem do snapshot (G10).
    pub fn restore(s: SavingsBoxSnapshot) -> Result<Self> {
        if s.goal.currency().as_str() != CURRENCY {
            return Err(GoalsError::CurrencyMismatch);
        }
        let currency = s.goal.currency();
        let same = |m: &Money| {
            if m.currency() == currency {
                Ok(())
            } else {
                Err(GoalsError::CurrencyMismatch)
            }
        };
        if !s.goal.is_positive() {
            return Err(GoalsError::NonPositiveGoal);
        }
        same(&s.saved_amount)?;
        same(&s.monthly_contribution)?;
        same(&s.yields_this_month)?;
        if validated(&s.name, MAX_TEXT_LEN)? != s.name {
            return Err(GoalsError::InvalidText);
        }
        if keyword(s.match_keyword.as_deref())? != s.match_keyword {
            return Err(GoalsError::InvalidText);
        }
        s.contribution_day.map(valid_day).transpose()?;
        if s.saved_amount.is_negative() {
            return Err(GoalsError::NegativeSavedAmount);
        }
        if s.group.is_none() && s.group_version != 0 {
            return Err(GoalsError::InvalidSnapshot);
        }
        if s.monthly_contribution.is_negative() {
            return Err(GoalsError::NegativeAmount);
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut by_amount = std::collections::BTreeSet::new();
        for c in &s.contributions {
            same(&c.amount)?;
            if !c.amount.is_positive() {
                return Err(GoalsError::NonPositiveAmount);
            }
            let fresh = seen.insert(c.transaction_id.clone());
            let once = c.how != MatchKind::AmountAndDate || by_amount.insert(c.month);
            if !(fresh && once) {
                return Err(GoalsError::InvalidSnapshot);
            }
        }
        for w in &s.withdrawals {
            same(&w.amount)?;
            if !w.amount.is_positive() {
                return Err(GoalsError::NonPositiveAmount);
            }
            if !seen.insert(w.transaction_id.clone()) {
                return Err(GoalsError::InvalidSnapshot);
            }
        }
        Ok(Self {
            id: s.id,
            name: s.name,
            goal: s.goal,
            deadline: s.deadline,
            contribution_day: s.contribution_day,
            match_keyword: s.match_keyword,
            saved_amount: s.saved_amount,
            month: s.month,
            monthly_contribution: s.monthly_contribution,
            contributions: s.contributions,
            withdrawals: s.withdrawals,
            yields_this_month: s.yields_this_month,
            closed: s.closed,
            created_on: s.created_on,
            missed_months: s.missed_months,
            group: s.group,
            group_version: s.group_version,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn id(&self) -> &SavingsBoxId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn goal(&self) -> Money {
        self.goal
    }

    pub fn deadline(&self) -> Date {
        self.deadline
    }

    pub fn contribution_day(&self) -> Option<u8> {
        self.contribution_day
    }

    pub fn match_keyword(&self) -> Option<&str> {
        self.match_keyword.as_deref()
    }

    pub fn saved_amount(&self) -> Money {
        self.saved_amount
    }

    pub fn month(&self) -> YearMonth {
        self.month
    }

    pub fn monthly_contribution(&self) -> Money {
        self.monthly_contribution
    }

    pub fn contributions(&self) -> &[Contribution] {
        &self.contributions
    }

    /// Soma dos aportes reconhecidos em `month` (G3).
    /// A caixinha já existia nesse dia? Sem data de criação gravada (caixinhas
    /// antigas), sim. O dia da criação conta (SL5).
    pub fn existed_on(&self, date: Date) -> bool {
        self.created_on.is_none_or(|created| date >= created)
    }

    pub fn contributed_in(&self, month: YearMonth) -> Money {
        self.contributions
            .iter()
            .filter(|c| c.month == month)
            .try_fold(Money::zero(self.goal.currency()), |acc, c| {
                acc.checked_add(c.amount)
            })
            .unwrap_or(Money::zero(self.goal.currency()))
    }

    pub fn status(&self) -> SavingsBoxStatus {
        if self.closed {
            return SavingsBoxStatus::Closed;
        }
        if self.saved_amount.amount() >= self.goal.amount() {
            return SavingsBoxStatus::Concluded;
        }
        if YearMonth::of(self.deadline) < self.month {
            return SavingsBoxStatus::DeadlinePassed;
        }
        let monthly = self.monthly_contribution.amount();
        if monthly > Decimal::ZERO && self.contributed_in(self.month).amount() >= monthly {
            return SavingsBoxStatus::FulfilledThisMonth;
        }
        SavingsBoxStatus::InProgress
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// A transação já é um aporte desta caixinha.
    pub fn holds_contribution(&self, transaction_id: &TransactionId) -> bool {
        self.contributions
            .iter()
            .any(|c| &c.transaction_id == transaction_id)
    }

    /// A transação já é um resgate desta caixinha.
    pub fn holds_withdrawal(&self, transaction_id: &TransactionId) -> bool {
        self.withdrawals
            .iter()
            .any(|w| &w.transaction_id == transaction_id)
    }

    fn holds(&self, transaction_id: &TransactionId) -> bool {
        self.holds_contribution(transaction_id) || self.holds_withdrawal(transaction_id)
    }

    /// Já há um aporte ligado por valor e data em `month` (G12).
    pub fn linked_by_amount_in(&self, month: YearMonth) -> bool {
        self.contributions
            .iter()
            .any(|c| c.month == month && c.how == MatchKind::AmountAndDate)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<GoalsEvent> {
        std::mem::take(&mut self.events)
    }

    fn ensure_open(&self) -> Result<()> {
        if self.closed {
            Err(GoalsError::Closed)
        } else {
            Ok(())
        }
    }

    fn ensure_currency(&self, amount: Money) -> Result<()> {
        if amount.currency() == self.goal.currency() {
            Ok(())
        } else {
            Err(GoalsError::CurrencyMismatch)
        }
    }

    fn push_balance(
        &mut self,
        kind: MovementKind,
        month: YearMonth,
        amount: Money,
        now: OffsetDateTime,
    ) {
        self.events.push(GoalsEvent::SavingsBoxBalanceUpdated {
            savings_box_id: self.id.clone(),
            occurred_on: now,
            movement: SavingsBoxMovement {
                kind,
                month,
                amount,
            },
            saved_amount: self.saved_amount,
        });
    }

    /// O guardado no começo do mês: o atual menos os movimentos do mês (G10).
    fn saved_at_month_start(&self) -> Result<Money> {
        let zero = Money::zero(self.goal.currency());
        let contributed = self.contributed_in(self.month);
        let withdrawn = self
            .withdrawals
            .iter()
            .filter(|w| w.month == self.month)
            .try_fold(zero, |acc, w| acc.checked_add(w.amount))?;
        Ok(self
            .saved_amount
            .checked_sub(contributed)?
            .checked_add(withdrawn)?
            .checked_sub(self.yields_this_month)?)
    }

    /// (meta − guardado no começo do mês) / meses restantes, contando o mês
    /// atual e o do prazo, para cima em centavos (G1, G10). Zero se a
    /// caixinha já concluiu sem o aporte do mês (CO1).
    fn compute_monthly(&self) -> Result<Money> {
        let zero = Money::zero(self.goal.currency());
        if self.closed {
            return Ok(zero);
        }
        let Some(months) = self
            .month
            .months_until_inclusive(YearMonth::of(self.deadline))
        else {
            return Ok(zero);
        };
        let missing = self.goal.checked_sub(self.saved_at_month_start()?)?;
        if !missing.is_positive() || months == 0 {
            return Ok(zero);
        }
        let monthly = missing.div_ceil_cents(Decimal::from(months))?;
        Ok(if self.concluded_owing(monthly) {
            zero
        } else {
            monthly
        })
    }

    /// O guardado já chegou à meta, mas os aportes do mês não somam `monthly`:
    /// foi o rendimento que completou, e não há mais o que aportar (CO1).
    fn concluded_owing(&self, monthly: Money) -> bool {
        self.saved_amount.amount() >= self.goal.amount()
            && self.contributed_in(self.month).amount() < monthly.amount()
    }

    /// Depois de o guardado mudar: a caixinha concluída não tem aporte a
    /// fazer (CO1).
    fn settle_concluded(&mut self, now: OffsetDateTime) {
        if !self.concluded_owing(self.monthly_contribution) {
            return;
        }
        self.monthly_contribution = Money::zero(self.goal.currency());
        self.events
            .push(GoalsEvent::MonthlyContributionRecalculated {
                savings_box_id: self.id.clone(),
                occurred_on: now,
                monthly_contribution: self.monthly_contribution,
            });
    }
}

/// O id que um movimento do grupo usa no lugar da transação (CX8).
pub fn group_movement_id(group: &SavingsGroupId, number: u64) -> Result<TransactionId> {
    TransactionId::new(&format!("grupo:{}:{number}", group.as_str()))
        .map_err(|_| GoalsError::InvalidText)
}

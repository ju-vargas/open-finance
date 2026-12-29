//! Aggregate FixedBill: a conta fixa cadastrada e a situação dela no mês.

use std::collections::{BTreeMap, BTreeSet};

use time::{Date, OffsetDateTime};

use crate::text::{MAX_TEXT_LEN, keyword, valid_day, validated};
use crate::{FixedBillId, GoalsError, GoalsEvent, Money, TransactionId, YearMonth};

type Result<T> = std::result::Result<T, GoalsError>;

/// Só BRL (I5).
const CURRENCY: &str = "BRL";
/// Dias de tolerância depois do vencimento, pela compensação (G5).
const OVERDUE_TOLERANCE_DAYS: u16 = 2;

#[derive(Debug, Clone)]
pub struct FixedBillDetails<'a> {
    pub description: &'a str,
    pub amount: Money,
    pub due_day: u8,
    pub match_keyword: Option<&'a str>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillState {
    ToPay,
    Paid,
}

/// Situação da conta num mês. A falta de pagamento no mês quer dizer "a pagar" (D9).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedBillStatus {
    pub month: YearMonth,
    pub value: BillState,
}

/// O estado de uma conta fixa, só dados (P6).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedBillSnapshot {
    pub id: FixedBillId,
    pub description: String,
    pub amount: Money,
    pub due_day: u8,
    pub match_keyword: Option<String>,
    pub payments: BTreeMap<YearMonth, TransactionId>,
    pub removed: bool,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeSet::is_empty")
    )]
    pub overdue_months: BTreeSet<YearMonth>,
}

#[derive(Debug, Clone)]
pub struct FixedBill {
    id: FixedBillId,
    description: String,
    amount: Money,
    due_day: u8,
    match_keyword: Option<String>,
    /// A transação do pagamento em cada mês pago (G4: uma por mês).
    payments: BTreeMap<YearMonth, TransactionId>,
    removed: bool,
    /// Os meses em que o `FixedBillOverdue` já foi levantado (OV1).
    overdue_months: BTreeSet<YearMonth>,
    version: u64,
    events: Vec<GoalsEvent>,
}

struct Checked {
    description: String,
    amount: Money,
    due_day: u8,
    match_keyword: Option<String>,
}

fn check(details: &FixedBillDetails<'_>) -> Result<Checked> {
    if details.amount.currency().as_str() != CURRENCY {
        return Err(GoalsError::CurrencyMismatch);
    }
    if !details.amount.is_positive() {
        return Err(GoalsError::NonPositiveAmount);
    }
    Ok(Checked {
        description: validated(details.description, MAX_TEXT_LEN)?,
        amount: details.amount,
        due_day: valid_day(details.due_day)?,
        match_keyword: keyword(details.match_keyword)?,
    })
}

impl FixedBill {
    /// RegisterFixedBill: o único jeito de criar uma conta fixa (invariante).
    pub fn register(
        id: FixedBillId,
        details: FixedBillDetails<'_>,
        now: OffsetDateTime,
    ) -> Result<Self> {
        let c = check(&details)?;
        let mut b = Self {
            id,
            description: c.description,
            amount: c.amount,
            due_day: c.due_day,
            match_keyword: c.match_keyword,
            payments: BTreeMap::new(),
            removed: false,
            overdue_months: BTreeSet::new(),
            version: 0,
            events: Vec::new(),
        };
        b.events.push(GoalsEvent::FixedBillRegistered {
            fixed_bill_id: b.id.clone(),
            occurred_on: now,
            amount: b.amount,
            due_day: b.due_day,
        });
        Ok(b)
    }

    /// UpdateFixedBill (G7).
    pub fn update(&mut self, details: FixedBillDetails<'_>, now: OffsetDateTime) -> Result<()> {
        self.ensure_active()?;
        let c = check(&details)?;
        self.description = c.description;
        self.amount = c.amount;
        self.due_day = c.due_day;
        self.match_keyword = c.match_keyword;
        self.events.push(GoalsEvent::FixedBillUpdated {
            fixed_bill_id: self.id.clone(),
            occurred_on: now,
            amount: self.amount,
            due_day: self.due_day,
        });
        Ok(())
    }

    /// RemoveFixedBill (G7). A conta fica marcada como removida (G9).
    pub fn remove(&mut self, now: OffsetDateTime) -> Result<()> {
        if self.removed {
            return Ok(());
        }
        self.removed = true;
        self.events.push(GoalsEvent::FixedBillRemoved {
            fixed_bill_id: self.id.clone(),
            occurred_on: now,
        });
        Ok(())
    }

    /// Reação a TransactionImported: o pagamento do mês foi reconhecido (G4).
    /// A mesma transação de novo não faz nada; outra no mesmo mês é recusada.
    pub fn mark_paid(
        &mut self,
        month: YearMonth,
        transaction_id: TransactionId,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.ensure_active()?;
        match self.payments.get(&month) {
            Some(t) if *t == transaction_id => return Ok(()),
            Some(_) => return Err(GoalsError::AlreadyPaidThisMonth),
            None => {}
        }
        self.payments.insert(month, transaction_id.clone());
        self.events.push(GoalsEvent::FixedBillPaid {
            fixed_bill_id: self.id.clone(),
            occurred_on: now,
            amount: self.amount,
            month_status: self.status_in(month),
            transaction_id,
        });
        Ok(())
    }

    /// Virada do dia (G5, OV1): sem pagamento até 2 dias depois do
    /// vencimento, a conta fica atrasada, uma vez por mês.
    pub fn check_overdue(&mut self, today: Date, now: OffsetDateTime) {
        let month = YearMonth::of(today);
        let late = u16::from(today.day()) > u16::from(self.due_day) + OVERDUE_TOLERANCE_DAYS;
        if self.removed || !late || self.is_paid_in(month) || self.overdue_months.contains(&month) {
            return;
        }
        self.overdue_months.insert(month);
        self.events.push(GoalsEvent::FixedBillOverdue {
            fixed_bill_id: self.id.clone(),
            occurred_on: now,
            month,
        });
    }

    pub fn is_overdue_in(&self, month: YearMonth) -> bool {
        self.overdue_months.contains(&month)
    }

    pub fn snapshot(&self) -> FixedBillSnapshot {
        FixedBillSnapshot {
            id: self.id.clone(),
            description: self.description.clone(),
            amount: self.amount,
            due_day: self.due_day,
            match_keyword: self.match_keyword.clone(),
            payments: self.payments.clone(),
            removed: self.removed,
            overdue_months: self.overdue_months.clone(),
        }
    }

    /// Reconstrói a partir de um snapshot, validando tudo de novo e sem
    /// levantar evento (P6).
    pub fn restore(s: FixedBillSnapshot) -> Result<Self> {
        let c = check(&FixedBillDetails {
            description: &s.description,
            amount: s.amount,
            due_day: s.due_day,
            match_keyword: s.match_keyword.as_deref(),
        })?;
        if c.description != s.description || c.match_keyword != s.match_keyword {
            return Err(GoalsError::InvalidText);
        }
        let distinct: std::collections::BTreeSet<_> = s.payments.values().collect();
        if distinct.len() != s.payments.len() {
            return Err(GoalsError::InvalidSnapshot);
        }
        Ok(Self {
            id: s.id,
            description: s.description,
            amount: s.amount,
            due_day: s.due_day,
            match_keyword: s.match_keyword,
            payments: s.payments,
            removed: s.removed,
            overdue_months: s.overdue_months,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn id(&self) -> &FixedBillId {
        &self.id
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn amount(&self) -> Money {
        self.amount
    }

    pub fn due_day(&self) -> u8 {
        self.due_day
    }

    pub fn match_keyword(&self) -> Option<&str> {
        self.match_keyword.as_deref()
    }

    pub fn is_paid_in(&self, month: YearMonth) -> bool {
        self.payments.contains_key(&month)
    }

    pub fn paid_transaction(&self, month: YearMonth) -> Option<&TransactionId> {
        self.payments.get(&month)
    }

    /// A transação é o pagamento desta conta em algum mês.
    pub fn holds(&self, transaction_id: &TransactionId) -> bool {
        self.payments.values().any(|t| t == transaction_id)
    }

    pub fn status_in(&self, month: YearMonth) -> FixedBillStatus {
        FixedBillStatus {
            month,
            value: if self.is_paid_in(month) {
                BillState::Paid
            } else {
                BillState::ToPay
            },
        }
    }

    pub fn is_removed(&self) -> bool {
        self.removed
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

    fn ensure_active(&self) -> Result<()> {
        if self.removed {
            Err(GoalsError::Removed)
        } else {
            Ok(())
        }
    }
}

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects
)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Mutex;

use app::{Clock, EventLog};
use daily_limit::{DailyLimit, DailyLimitRepository, RepositoryError, YearMonth};
use ingestion::{
    AccountKind, IngestionEvent, OpenFinanceSource, SourceAccount, SourceError, SourceSnapshot,
    SourceTransaction,
};
use rust_decimal::Decimal;
use time::{Date, OffsetDateTime, macros::date, macros::datetime};

pub const NOW: OffsetDateTime = datetime!(2026-12-17 13:00 UTC);
pub const TODAY: Date = date!(2026 - 12 - 17);

pub fn december() -> YearMonth {
    YearMonth::of(TODAY)
}

// ---------- relógio ----------

pub struct ManualClock(Mutex<(Date, OffsetDateTime)>);

impl ManualClock {
    pub fn at(today: Date) -> Self {
        Self(Mutex::new((today, NOW)))
    }
    pub fn set(&self, today: Date) {
        self.0.lock().unwrap().0 = today;
    }
    /// Muda o dia e o momento juntos: o momento vai para a mesma hora do dia.
    pub fn move_to(&self, today: Date) {
        let mut moment = self.0.lock().unwrap();
        moment.0 = today;
        moment.1 = moment.1.replace_date(today);
    }
    /// Avança só o momento, no mesmo dia.
    pub fn advance(&self, by: time::Duration) {
        let mut moment = self.0.lock().unwrap();
        moment.1 = moment.1.checked_add(by).unwrap();
    }
}

impl Clock for ManualClock {
    fn today(&self) -> Date {
        self.0.lock().unwrap().0
    }
    fn now(&self) -> OffsetDateTime {
        self.0.lock().unwrap().1
    }
}

// ---------- eventos de Ingestion ----------

pub fn ing_brl(amount: Decimal) -> ingestion::Money {
    ingestion::Money::new(amount, "BRL").unwrap()
}

pub fn balance_updated(account: &str, amount: Decimal) -> IngestionEvent {
    IngestionEvent::AccountBalanceUpdated {
        account_id: ingestion::AccountId::new(account).unwrap(),
        occurred_on: NOW,
        balance: ing_brl(amount),
        kind: AccountKind::Checking,
    }
}

pub fn imported(id: &str, date: Date, amount: Decimal, category: &str) -> IngestionEvent {
    IngestionEvent::TransactionImported {
        transaction_id: ingestion::TransactionId::new(id).unwrap(),
        occurred_on: NOW,
        date,
        amount: ing_brl(amount),
        description: format!("COMPRA {id}"),
        category: category.into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: None,
        card_id: None,
        was_future_installment: false,
    }
}

pub fn reclassified(id: &str, date: Date, amount: Decimal, internal: bool) -> IngestionEvent {
    IngestionEvent::TransactionReclassified {
        transaction_id: ingestion::TransactionId::new(id).unwrap(),
        occurred_on: NOW,
        date,
        amount: ing_brl(amount),
        category: "Mercado".into(),
        is_internal_transfer: internal,
        is_cash_withdrawal: false,
    }
}

/// Outbox simples: o número de sequência é a posição no vetor, a partir de 1.
pub struct VecLog(pub Vec<IngestionEvent>);

impl EventLog for VecLog {
    fn read_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, IngestionEvent)>, ingestion::RepositoryError> {
        Ok((1u64..)
            .zip(self.0.iter().cloned())
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .collect())
    }
}

/// Outbox com buracos na numeração, como a do SQLite pode ter.
pub struct GappyLog(pub Vec<(u64, IngestionEvent)>);

impl EventLog for GappyLog {
    fn read_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, IngestionEvent)>, ingestion::RepositoryError> {
        Ok(self
            .0
            .iter()
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .cloned()
            .collect())
    }
}

// ---------- repositório que falha ----------

/// Repetidor de DailyLimit que devolve os erros da fila nas próximas gravações.
pub struct FlakyDailyLimits<R> {
    pub inner: R,
    pub save_failures: Mutex<VecDeque<RepositoryError>>,
}

impl<R> FlakyDailyLimits<R> {
    pub fn new(inner: R, failures: &[RepositoryError]) -> Self {
        Self {
            inner,
            save_failures: Mutex::new(failures.iter().copied().collect()),
        }
    }
}

impl<R: DailyLimitRepository> DailyLimitRepository for FlakyDailyLimits<R> {
    fn by_month(&self, month: YearMonth) -> Result<Option<DailyLimit>, RepositoryError> {
        self.inner.by_month(month)
    }
    fn add(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError> {
        self.inner.add(daily_limit)
    }
    fn save(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError> {
        if let Some(e) = self.save_failures.lock().unwrap().pop_front() {
            return Err(e);
        }
        self.inner.save(daily_limit)
    }
}

// ---------- fonte do Open Finance ----------

pub struct FakeSource(RefCell<SourceSnapshot>);

impl FakeSource {
    pub fn new(snapshot: SourceSnapshot) -> Self {
        Self(RefCell::new(snapshot))
    }
    pub fn set(&self, snapshot: SourceSnapshot) {
        *self.0.borrow_mut() = snapshot;
    }
}

impl OpenFinanceSource for FakeSource {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(self.0.borrow().clone())
    }
}

pub fn src_account(id: &str, balance: Decimal) -> SourceAccount {
    SourceAccount {
        id: id.into(),
        name: format!("Conta {id}"),
        kind: AccountKind::Checking,
        balance,
        currency: "BRL".into(),
    }
}

pub fn src_tx(
    id: &str,
    account: &str,
    date: Date,
    amount: Decimal,
    desc: &str,
) -> SourceTransaction {
    SourceTransaction {
        id: id.into(),
        account_id: Some(account.into()),
        card_id: None,
        date,
        amount,
        currency: "BRL".into(),
        description: desc.into(),
        category: Some("Mercado".into()),
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

pub fn snapshot(
    accounts: Vec<SourceAccount>,
    transactions: Vec<SourceTransaction>,
) -> SourceSnapshot {
    SourceSnapshot {
        accounts,
        cards: vec![],
        transactions,
        positions: Some(vec![]),
        updated_at: None,
        former_dates: std::collections::BTreeMap::new(),
    }
}

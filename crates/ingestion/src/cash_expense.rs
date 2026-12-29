//! Aggregate **CashExpense**: gasto em dinheiro físico registrado à mão.
//! Sem deduplicação por hash: registros iguais são distintos (modeling-decisions).

use std::fmt;

use time::{Date, OffsetDateTime};

use crate::error::{IngestionError, RepositoryError};
use crate::events::{ExpenseId, IngestionEvent};
use crate::repository::CashExpenseRepository;
use crate::text;
use crate::{CashExpenseId, Money};

const MAX_DESCRIPTION_LEN: usize = 200;
const MAX_CATEGORY_LEN: usize = 100;

/// Dados do formulário de gasto em dinheiro. O id é gerado pela tela, um por
/// envio do formulário (I9).
#[derive(Clone)]
pub struct NewCashExpense {
    pub cash_expense_id: CashExpenseId,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
}

impl fmt::Debug for NewCashExpense {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewCashExpense")
            .field("cash_expense_id", &self.cash_expense_id)
            .finish_non_exhaustive()
    }
}

/// O estado de um CashExpense, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashExpenseSnapshot {
    pub cash_expense_id: CashExpenseId,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CashExpense {
    id: CashExpenseId,
    date: Date,
    amount: Money,
    description: String,
    category: String,
    note: Option<String>,
    version: u64,
    events: Vec<IngestionEvent>,
}

impl CashExpense {
    pub fn snapshot(&self) -> CashExpenseSnapshot {
        CashExpenseSnapshot {
            cash_expense_id: self.id.clone(),
            date: self.date,
            amount: self.amount,
            description: self.description.clone(),
            category: self.category.clone(),
            note: self.note.clone(),
        }
    }

    /// Reconstrói pelas mesmas validações do registro, sem levantar evento.
    pub fn restore(s: CashExpenseSnapshot) -> Result<Self, IngestionError> {
        let date = s.date;
        let new = NewCashExpense {
            cash_expense_id: s.cash_expense_id,
            date: s.date,
            amount: s.amount,
            description: s.description,
            category: s.category,
        };
        let note = s.note.as_deref().map(text::note).transpose()?.flatten();
        let mut cash = Self::record(new, date, OffsetDateTime::UNIX_EPOCH)?;
        cash.note = note;
        cash.events.clear();
        Ok(cash)
    }

    /// RecordCashExpense. `today` é a data local de hoje (D3).
    pub fn record(
        new: NewCashExpense,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        if !new.amount.is_positive() {
            return Err(IngestionError::NonPositiveAmount);
        }
        if new.date > today {
            return Err(IngestionError::DateInFuture);
        }
        let description = text::required(&new.description, MAX_DESCRIPTION_LEN)?;
        let category = text::required(&new.category, MAX_CATEGORY_LEN)?;
        let mut cash = Self {
            id: new.cash_expense_id,
            date: new.date,
            amount: new.amount,
            description,
            category,
            note: None,
            version: 0,
            events: Vec::new(),
        };
        cash.events.push(IngestionEvent::CashExpenseRecorded {
            cash_expense_id: cash.id.clone(),
            occurred_on: now,
            date: cash.date,
            amount: cash.amount,
            category: cash.category.clone(),
        });
        Ok(cash)
    }

    /// ChangeCategory (TC1). Só levanta evento se a categoria mudou.
    pub fn change_category(
        &mut self,
        category: &str,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        let category = text::required(category, MAX_CATEGORY_LEN)?;
        if text::same_category(&category, &self.category) {
            return Ok(());
        }
        let previous_category = std::mem::replace(&mut self.category, category.clone());
        self.events.push(IngestionEvent::CategoryChanged {
            expense_id: ExpenseId::CashExpense(self.id.clone()),
            occurred_on: now,
            date: self.date,
            amount: self.amount,
            previous_category,
            category,
        });
        Ok(())
    }

    pub fn annotate(&mut self, note: &str) -> Result<(), IngestionError> {
        self.note = text::note(note)?;
        Ok(())
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub fn cash_expense_id(&self) -> &CashExpenseId {
        &self.id
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn amount(&self) -> Money {
        self.amount
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<IngestionEvent> {
        std::mem::take(&mut self.events)
    }
}

/// Resultado de um comando que pode chegar repetido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordOutcome {
    Recorded,
    /// O mesmo envio já tinha sido registrado: nada mudou.
    AlreadyRecorded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordCashExpenseError {
    Invalid(IngestionError),
    Repository(RepositoryError),
}

/// Comando RecordCashExpense: valida, registra e põe o evento na outbox.
/// Repetir o mesmo envio (mesmo id) não cria outro gasto.
pub fn record_cash_expense<R: CashExpenseRepository + ?Sized>(
    repository: &R,
    new: NewCashExpense,
    today: Date,
    now: OffsetDateTime,
) -> Result<RecordOutcome, RecordCashExpenseError> {
    let mut cash = CashExpense::record(new, today, now).map_err(RecordCashExpenseError::Invalid)?;
    match repository.add(&mut cash) {
        Ok(()) => Ok(RecordOutcome::Recorded),
        Err(RepositoryError::AlreadyExists) => Ok(RecordOutcome::AlreadyRecorded),
        Err(e) => Err(RecordCashExpenseError::Repository(e)),
    }
}

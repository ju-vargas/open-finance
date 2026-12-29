//! A aba Extrato: tudo o que foi importado das contas e dos cartões, num mês
//! por vez (EX1–EX3).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use daily_limit::YearMonth;
use ingestion::{Transaction, TransactionSource};
use time::{Date, PrimitiveDateTime};

use crate::app::{App, AppError};
use crate::category_change::ExpenseKey;
use crate::clock::Clock;
use crate::months::{chosen_month, recent_months};

/// O extrato de um mês. Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct StatementView {
    /// AAAA-MM, do mais antigo para o atual (EX2).
    pub months: Vec<String>,
    /// O mês mostrado: um de `months`.
    pub month: String,
    /// As contas e os cartões com alguma transação em `months`; as contas
    /// primeiro, por nome.
    pub sources: Vec<StatementSourceView>,
    /// Do dia mais novo para o mais antigo.
    pub entries: Vec<StatementEntryView>,
    /// Quando o Meu Pluggy leu o banco, na hora local (EX3).
    pub bank_updated_at: Option<PrimitiveDateTime>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StatementSourceView {
    /// Diferente entre uma conta e um cartão, mesmo com o mesmo id no banco.
    pub id: String,
    pub name: String,
    pub is_card: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StatementEntryView {
    /// Para trocar a categoria (TC3): só num gasto.
    pub expense: Option<ExpenseKey>,
    /// O nome que a troca alcança (RN1). `None`: só este gasto.
    pub rule_name: Option<String>,
    pub note: Option<String>,
    pub has_own_category: bool,
    /// O `id` de um [`StatementSourceView`].
    pub source: String,
    pub day: u8,
    pub description: String,
    pub category: String,
    /// Saída negativa, entrada positiva.
    pub amount: String,
    pub mark: StatementMark,
}

/// Como a transação conta (EX1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementMark {
    /// Entra no gasto da categoria.
    Expense,
    Inflow,
    /// Pagamento de fatura, aplicação ou transferência entre as contas (I3).
    Internal,
    Withdrawal,
}

fn mark(t: &Transaction) -> StatementMark {
    if t.is_cash_withdrawal() {
        StatementMark::Withdrawal
    } else if t.is_internal_transfer() {
        StatementMark::Internal
    } else if t.is_expense() {
        StatementMark::Expense
    } else {
        StatementMark::Inflow
    }
}

fn source_key(source: &TransactionSource) -> String {
    match source {
        TransactionSource::Account(id) => format!("account:{}", id.as_str()),
        TransactionSource::Card(id) => format!("card:{}", id.as_str()),
    }
}

fn entry(t: &Transaction) -> StatementEntryView {
    StatementEntryView {
        expense: t
            .is_expense()
            .then(|| ExpenseKey::Transaction(t.transaction_id().as_str().to_owned())),
        rule_name: ingestion::category_rule_name(t.description()),
        note: t.note().filter(|_| t.is_expense()).map(str::to_owned),
        has_own_category: t.has_own_category(),
        source: source_key(t.source()),
        day: t.date().day(),
        description: t.description().to_owned(),
        category: t.category().to_owned(),
        amount: format!("{:.2}", t.amount().amount()),
        mark: mark(t),
    }
}

pub(crate) fn first_day(month: YearMonth) -> Result<Date, AppError> {
    Date::from_calendar_date(month.year(), month.month(), 1)
        .map_err(|_| AppError::StorageUnavailable)
}

pub(crate) fn last_day(month: YearMonth) -> Result<Date, AppError> {
    Date::from_calendar_date(month.year(), month.month(), month.last_day())
        .map_err(|_| AppError::StorageUnavailable)
}

impl<C: Clock> App<C> {
    /// O extrato de `month` (AAAA-MM). Sem mês, ou com um fora dos 4 últimos,
    /// é o do mês atual (EX2).
    pub fn statement(&self, month: Option<&str>) -> Result<StatementView, AppError> {
        let current = YearMonth::of(self.clock.today());
        let months = recent_months(current);
        let shown = chosen_month(month, &months, current);
        let from = first_day(months.first().copied().unwrap_or(current))?;
        let mut transactions = self
            .ingestion
            .transactions_between(from, last_day(current)?)
            .map_err(|_| AppError::StorageUnavailable)?;
        transactions.sort_by_cached_key(|t| (Reverse(t.date()), t.transaction_id().clone()));

        let mut sources = BTreeMap::new();
        for t in &transactions {
            let key = source_key(t.source());
            if !sources.contains_key(&key) {
                sources.insert(key.clone(), self.statement_source(key, t.source())?);
            }
        }
        let mut sources: Vec<StatementSourceView> = sources.into_values().collect();
        sources.sort_by_cached_key(|s| (s.is_card, s.name.to_lowercase()));

        Ok(StatementView {
            months: months.into_iter().map(String::from).collect(),
            month: shown.into(),
            sources,
            entries: transactions
                .iter()
                .filter(|t| shown.contains(t.date()))
                .map(entry)
                .collect(),
            bank_updated_at: self
                .connections
                .bank_updated_at()
                .map_err(|_| AppError::StorageUnavailable)?
                .map(|at| self.clock.local_time_of(at)),
        })
    }

    fn statement_source(
        &self,
        id: String,
        source: &TransactionSource,
    ) -> Result<StatementSourceView, AppError> {
        let storage = |_| AppError::StorageUnavailable;
        let (name, is_card) = match source {
            TransactionSource::Account(id) => {
                let account = self.ingestion.account_by_id(id).map_err(storage)?;
                (account.map(|a| a.name().to_owned()), false)
            }
            TransactionSource::Card(id) => {
                let card = self.ingestion.card_by_id(id).map_err(storage)?;
                (card.map(|c| c.name().to_owned()), true)
            }
        };
        let fallback = if is_card { "Cartão" } else { "Conta" };
        Ok(StatementSourceView {
            id,
            name: name.unwrap_or_else(|| fallback.to_owned()),
            is_card,
        })
    }
}

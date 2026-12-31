//! Aggregate **SpendingCategory**: histórico de uma categoria, sua média móvel
//! dos 3 meses anteriores e os desvios acima de 20% da média (D12).

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use crate::SpendingCategoryId;
use crate::inbound::{
    CashExpenseRecorded, CategoryChanged, ExpenseRef, TransactionDateCorrected,
    TransactionImported, TransactionReclassified,
};
use crate::money::{Currency, Money, MoneyError};
use crate::year_month::YearMonth;

const MAX_NAME_LEN: usize = 100;
const WINDOW_MONTHS: usize = 3;
/// 1,2 = média + 20%.
const DEVIATION_FACTOR: Decimal = Decimal::from_parts(12, 0, 0, false, 1);

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpendingCategoryError {
    InvalidName,
    InvalidCurrency,
    CurrencyMismatch,
    Overflow,
    NonPositiveAmount,
    WrongCategory,
}

impl From<MoneyError> for SpendingCategoryError {
    fn from(e: MoneyError) -> Self {
        match e {
            MoneyError::InvalidCurrency => Self::InvalidCurrency,
            MoneyError::CurrencyMismatch => Self::CurrencyMismatch,
            MoneyError::Overflow => Self::Overflow,
        }
    }
}

type Result<T> = std::result::Result<T, SpendingCategoryError>;

fn exceeds(total: Money, average: Money) -> Result<bool> {
    Ok(total.amount() > average.checked_mul(DEVIATION_FACTOR)?.amount())
}

/// Total gasto na categoria num mês (Value Object).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthlySpending {
    month: YearMonth,
    total: Money,
}

impl MonthlySpending {
    pub fn month(&self) -> YearMonth {
        self.month
    }

    pub fn total(&self) -> Money {
        self.total
    }
}

/// Desvio detectado (Value Object).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deviation {
    detected_at: Date,
    spent: Money,
    average: Money,
}

impl Deviation {
    pub fn detected_at(&self) -> Date {
        self.detected_at
    }

    pub fn spent(&self) -> Money {
        self.spent
    }

    pub fn average(&self) -> Money {
        self.average
    }
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpendingCategoryEvent {
    SpendingDeviationDetected {
        spending_category_id: SpendingCategoryId,
        occurred_on: OffsetDateTime,
        name: String,
        spent: Money,
        average: Money,
    },
}

/// Desvio guardado (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviationSnapshot {
    pub detected_at: Date,
    pub spent: Money,
    pub average: Money,
}

/// Gasto que está no total do mês agora (D17).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountedExpense {
    pub source: ExpenseRef,
    pub month: YearMonth,
    pub amount: Money,
}

/// O estado de uma SpendingCategory, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpendingCategorySnapshot {
    pub id: SpendingCategoryId,
    pub name: String,
    pub currency: Currency,
    pub monthly: BTreeMap<YearMonth, Money>,
    pub deviations: Vec<DeviationSnapshot>,
    pub processed: BTreeSet<ExpenseRef>,
    pub counted: Vec<CountedExpense>,
}

#[derive(Debug, Clone)]
pub struct SpendingCategory {
    id: SpendingCategoryId,
    name: String,
    currency: Currency,
    version: u64,
    monthly: BTreeMap<YearMonth, Money>,
    deviations: Vec<Deviation>,
    processed: BTreeSet<ExpenseRef>,
    /// Gastos que estão no total agora, com mês e valor, para poder tirá-los (D17).
    counted: BTreeMap<ExpenseRef, (YearMonth, Money)>,
    events: Vec<SpendingCategoryEvent>,
}

impl SpendingCategory {
    pub fn new(id: SpendingCategoryId, name: &str, currency: &str) -> Result<Self> {
        let name = name.trim();
        if name.is_empty()
            || name.chars().count() > MAX_NAME_LEN
            || name.chars().any(char::is_control)
        {
            return Err(SpendingCategoryError::InvalidName);
        }
        Ok(Self {
            id,
            name: name.to_owned(),
            currency: Currency::parse(currency)?,
            version: 0,
            monthly: BTreeMap::new(),
            deviations: Vec::new(),
            processed: BTreeSet::new(),
            counted: BTreeMap::new(),
            events: Vec::new(),
        })
    }

    pub fn snapshot(&self) -> SpendingCategorySnapshot {
        SpendingCategorySnapshot {
            id: self.id.clone(),
            name: self.name.clone(),
            currency: self.currency,
            monthly: self.monthly.clone(),
            deviations: self
                .deviations
                .iter()
                .map(|d| DeviationSnapshot {
                    detected_at: d.detected_at,
                    spent: d.spent,
                    average: d.average,
                })
                .collect(),
            processed: self.processed.clone(),
            counted: self
                .counted
                .iter()
                .map(|(source, (month, amount))| CountedExpense {
                    source: source.clone(),
                    month: *month,
                    amount: *amount,
                })
                .collect(),
        }
    }

    /// Reconstrói a partir de um snapshot, validando tudo de novo (P1).
    pub fn restore(s: SpendingCategorySnapshot) -> Result<Self> {
        let mut category = Self::new(s.id, &s.name, s.currency.as_str())?;
        let monies = s
            .monthly
            .values()
            .chain(s.deviations.iter().flat_map(|d| [&d.spent, &d.average]))
            .chain(s.counted.iter().map(|c| &c.amount));
        for m in monies {
            category.check_currency(*m)?;
        }
        for c in &s.counted {
            if !c.amount.is_positive() {
                return Err(SpendingCategoryError::NonPositiveAmount);
            }
        }
        category.monthly = s.monthly;
        category.deviations = s
            .deviations
            .into_iter()
            .map(|d| Deviation {
                detected_at: d.detected_at,
                spent: d.spent,
                average: d.average,
            })
            .collect();
        category.processed = s.processed;
        category.counted = s
            .counted
            .into_iter()
            .map(|c| (c.source, (c.month, c.amount)))
            .collect();
        Ok(category)
    }

    pub fn id(&self) -> &SpendingCategoryId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Nome para a regra de unicidade: sem diferenciar maiúsculas.
    pub fn normalized_name(&self) -> String {
        normalize(&self.name)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn monthly_spending(&self) -> Vec<MonthlySpending> {
        self.monthly
            .iter()
            .map(|(month, total)| MonthlySpending {
                month: *month,
                total: *total,
            })
            .collect()
    }

    pub fn deviations(&self) -> &[Deviation] {
        &self.deviations
    }

    pub fn take_events(&mut self) -> Vec<SpendingCategoryEvent> {
        std::mem::take(&mut self.events)
    }

    /// Média móvel dos 3 meses anteriores a `month`, contando só meses a partir
    /// do primeiro em que a categoria apareceu (D12). `None` sem histórico.
    pub fn historical_average(&self, month: YearMonth) -> Option<Money> {
        let first = *self.monthly.keys().next()?;
        let window: Vec<YearMonth> = std::iter::successors(month.previous(), YearMonth::previous)
            .take(WINDOW_MONTHS)
            .filter(|m| *m >= first)
            .collect();
        if window.is_empty() {
            return None;
        }
        let zero = Money::zero(self.currency);
        let totals: Vec<Money> = window
            .iter()
            .map(|m| *self.monthly.get(m).unwrap_or(&zero))
            .collect();
        let sum = Money::sum(self.currency, &totals).ok()?;
        let count = Decimal::from(u32::try_from(window.len()).ok()?);
        let avg = sum.amount().checked_div(count)?;
        Some(Money::of(avg, self.currency))
    }

    /// Total gasto em `month`; zero sem gasto.
    pub fn month_total(&self, month: YearMonth) -> Money {
        *self
            .monthly
            .get(&month)
            .unwrap_or(&Money::zero(self.currency))
    }

    /// Os gastos que estão no total de `month` agora: somam o `month_total` (VS1).
    pub fn expenses_in(&self, month: YearMonth) -> Vec<CountedExpense> {
        self.counted
            .iter()
            .filter(|(_, (counted_month, _))| *counted_month == month)
            .map(|(source, (month, amount))| CountedExpense {
                source: source.clone(),
                month: *month,
                amount: *amount,
            })
            .collect()
    }

    /// O total de `month` passa de 1,2 × a média histórica (D12), pela mesma
    /// regra do alerta. Sem média, não há desvio.
    pub fn deviates_in(&self, month: YearMonth) -> Result<bool> {
        match self.historical_average(month) {
            Some(average) => exceeds(self.month_total(month), average),
            None => Ok(false),
        }
    }

    /// Reação a TransactionImported: só saídas que não são transferência interna.
    /// `today` é a data local de hoje: só o mês corrente gera desvio (D12).
    pub fn apply_transaction_imported(
        &mut self,
        tx: TransactionImported,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        if tx.is_internal_transfer || !tx.amount.is_negative() {
            return Ok(());
        }
        self.check_category(&tx.category)?;
        self.record(
            ExpenseRef::Transaction(tx.transaction_id),
            tx.date,
            tx.amount.negated(),
            today,
            now,
        )
    }

    /// Reação a TransactionReclassified (D17). Uma transação que virou interna
    /// sai do total do mês; uma que deixou de ser interna entra e pode gerar
    /// desvio. Um desvio já emitido não é desfeito. Idempotente; se chegar antes
    /// da importação, vale ela, e o TransactionImported que vier depois é ignorado.
    pub fn apply_transaction_reclassified(
        &mut self,
        tx: TransactionReclassified,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        self.check_category(&tx.category)?;
        let key = ExpenseRef::Transaction(tx.transaction_id);
        let counts = !tx.is_internal_transfer && tx.amount.is_negative();
        match (counts, self.counted.get(&key).copied()) {
            (true, None) => self.add(key, tx.date, tx.amount.negated(), today, now),
            (false, Some(_)) => self.remove(key),
            _ => {
                self.processed.insert(key);
                Ok(())
            }
        }
    }

    /// Reação a TransactionDateCorrected (HR4): o gasto que esta categoria conta
    /// passa para o mês certo. Um desvio já emitido não é desfeito (D17).
    pub fn apply_transaction_date_corrected(
        &mut self,
        tx: TransactionDateCorrected,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        self.check_category(&tx.category)?;
        let key = ExpenseRef::Transaction(tx.transaction_id);
        match self.counted.get(&key).copied() {
            Some((month, amount)) if month != YearMonth::of(tx.date) => {
                self.remove(key.clone())?;
                self.add(key, tx.date, amount, today, now)
            }
            _ => Ok(()),
        }
    }

    /// Reação a CategoryChanged (TC2): a categoria antiga perde o gasto, e a
    /// nova o ganha e pode gerar desvio. Idempotente: tirar o que já saiu ou pôr
    /// o que já entrou não muda nada.
    pub fn apply_category_changed(
        &mut self,
        change: CategoryChanged,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(change.amount)?;
        if !change.amount.is_positive() {
            return Err(SpendingCategoryError::NonPositiveAmount);
        }
        let counted = self.counted.contains_key(&change.expense);
        if self.check_category(&change.category).is_ok() {
            if counted {
                return Ok(());
            }
            return self.add(change.expense, change.date, change.amount, today, now);
        }
        self.check_category(&change.previous_category)?;
        self.remove(change.expense)
    }

    pub fn apply_cash_expense_recorded(
        &mut self,
        cash: CashExpenseRecorded,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(cash.amount)?;
        if !cash.amount.is_positive() {
            return Err(SpendingCategoryError::NonPositiveAmount);
        }
        self.check_category(&cash.category)?;
        self.record(
            ExpenseRef::CashExpense(cash.cash_expense_id),
            cash.date,
            cash.amount,
            today,
            now,
        )
    }

    fn check_currency(&self, money: Money) -> Result<()> {
        if money.currency() == self.currency {
            Ok(())
        } else {
            Err(SpendingCategoryError::CurrencyMismatch)
        }
    }

    fn check_category(&self, category: &str) -> Result<()> {
        if normalize(category) == self.normalized_name() {
            Ok(())
        } else {
            Err(SpendingCategoryError::WrongCategory)
        }
    }

    fn record(
        &mut self,
        key: ExpenseRef,
        date: Date,
        amount: Money,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        if self.processed.contains(&key) {
            return Ok(());
        }
        self.add(key, date, amount, today, now)
    }

    /// Tira o gasto do total do mês dele, se está lá. Fica como já visto: uma
    /// importação que chegue depois não o conta de novo.
    fn remove(&mut self, key: ExpenseRef) -> Result<()> {
        if let Some((month, amount)) = self.counted.get(&key).copied() {
            let total = self.month_total(month).checked_sub(amount)?;
            self.monthly.insert(month, total);
            self.counted.remove(&key);
        }
        self.processed.insert(key);
        Ok(())
    }

    /// Soma o gasto ao total do mês e confere o desvio (D12).
    fn add(
        &mut self,
        key: ExpenseRef,
        date: Date,
        amount: Money,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        let month = YearMonth::of(date);
        let current = *self
            .monthly
            .get(&month)
            .unwrap_or(&Money::zero(self.currency));
        let total = current.checked_add(amount)?;

        // Histórico importado de meses passados não gera alerta (D12).
        let is_current_month = month == YearMonth::of(today);
        let deviation = match self.historical_average(month) {
            Some(average)
                if is_current_month
                    && exceeds(total, average)?
                    && !self
                        .deviations
                        .iter()
                        .any(|d| YearMonth::of(d.detected_at) == month) =>
            {
                Some(Deviation {
                    detected_at: date,
                    spent: total,
                    average,
                })
            }
            _ => None,
        };

        self.counted.insert(key.clone(), (month, amount));
        self.processed.insert(key);
        self.monthly.insert(month, total);
        if let Some(d) = deviation {
            self.events
                .push(SpendingCategoryEvent::SpendingDeviationDetected {
                    spending_category_id: self.id.clone(),
                    occurred_on: now,
                    name: self.name.clone(),
                    spent: d.spent,
                    average: d.average,
                });
            self.deviations.push(d);
        }
        Ok(())
    }
}

pub(crate) fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

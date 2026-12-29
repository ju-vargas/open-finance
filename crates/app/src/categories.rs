//! A aba Categorias: o gasto do mês de cada categoria perto da média do D12
//! (DV1–DV6), os meses anteriores e os gastos de cada uma (VS1, VS2).

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet};

use daily_limit::inbound::ExpenseRef;
use daily_limit::{CountedExpense, SpendingCategory, YearMonth};
use ingestion::{
    CashExpenseId, CategoryRules, FutureInstallment, TransactionId, TransactionSource,
};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use time::Date;

use crate::app::{App, AppError, two_places};
use crate::category_change::ExpenseKey;
use crate::clock::Clock;
use crate::months::{next_months, recent_months};
use crate::statement::{first_day, last_day};

/// Uma linha da aba. Sem `average`, a categoria não tem histórico. Com média
/// zero, `percent_of_average` fica vazio (DV3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategorySpendingView {
    pub name: String,
    pub month_total: String,
    pub average: Option<String>,
    /// Arredondada para cima (DV5).
    pub percent_of_average: Option<u64>,
    /// A regra do D12, calculada agora (DV4).
    pub above_average: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SpendingHistoryView {
    /// AAAA-MM, do mais antigo para o mais novo. Os depois de `current` têm
    /// só as parcelas que o banco já informa (PI2).
    pub months: Vec<String>,
    /// A posição do mês atual em `months`.
    pub current: usize,
    /// As categorias com gasto em algum desses meses, por nome.
    pub categories: Vec<CategoryHistoryView>,
    /// A comparação do mês atual com a média (DV2–DV6).
    pub comparison: Vec<CategorySpendingView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryHistoryView {
    pub name: String,
    /// Um total por mês de `months`, na mesma ordem.
    pub totals: Vec<String>,
    /// De onde saiu cada total (DC1).
    pub paid_with: Vec<PaidWithView>,
}

/// Quanto saiu da conta (débito e Pix), do cartão e da carteira.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaidWithView {
    pub account: String,
    pub card: String,
    pub wallet: String,
}

#[derive(Clone, Default)]
struct MonthSpending {
    total: Decimal,
    card: Decimal,
    wallet: Decimal,
}

impl MonthSpending {
    fn paid_with(&self) -> PaidWithView {
        let account = self
            .total
            .saturating_sub(self.card)
            .saturating_sub(self.wallet);
        PaidWithView {
            account: two_places(account),
            card: two_places(self.card),
            wallet: two_places(self.wallet),
        }
    }
}

fn month_spending(
    category: &SpendingCategory,
    month: YearMonth,
    card_purchases: &BTreeSet<String>,
) -> MonthSpending {
    let mut spending = MonthSpending {
        total: category.month_total(month).amount(),
        ..MonthSpending::default()
    };
    for expense in category.expenses_in(month) {
        let sum = match &expense.source {
            ExpenseRef::CashExpense(_) => &mut spending.wallet,
            ExpenseRef::Transaction(id) if card_purchases.contains(id.as_str()) => {
                &mut spending.card
            }
            ExpenseRef::Transaction(_) => continue,
        };
        *sum = sum.saturating_add(expense.amount.amount());
    }
    spending
}

/// Um gasto da categoria (VS1). Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct CategoryExpenseView {
    /// Para trocar a categoria (TC3). Falta numa parcela futura e num gasto que
    /// o Ingestion não tem.
    pub expense: Option<ExpenseKey>,
    /// O nome que a troca alcança (RN1). `None`: só este gasto.
    pub rule_name: Option<String>,
    pub note: Option<String>,
    pub has_own_category: bool,
    /// O dia do mês e a descrição faltam se o Ingestion não tem o gasto.
    pub day: Option<u8>,
    pub description: Option<String>,
    pub amount: String,
}

pub(crate) struct ExpenseSource {
    pub(crate) date: Date,
    description: String,
    note: Option<String>,
    has_own_category: bool,
}

/// Ordem da DV6: média zero com gasto, depois as com média, depois as sem
/// histórico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    ZeroAverage,
    WithAverage,
    NoHistory,
}

struct Row {
    view: CategorySpendingView,
    group: Group,
    ratio: Decimal,
}

/// Como o `SpendingCategory::normalized_name`.
fn normalized(name: &str) -> String {
    name.trim().to_lowercase()
}

fn row(category: &SpendingCategory, month: YearMonth) -> Result<Option<Row>, AppError> {
    let total = category.month_total(month).amount();
    let average = category.historical_average(month).map(|a| a.amount());
    let shown = total > Decimal::ZERO || average.is_some_and(|a| a > Decimal::ZERO);
    if !shown {
        return Ok(None);
    }
    let above_average = category
        .deviates_in(month)
        .map_err(|_| AppError::StorageUnavailable)?;
    let ratio = match average {
        Some(a) if a > Decimal::ZERO => total.checked_div(a),
        _ => None,
    };
    let group = match (average, ratio) {
        (None, _) => Group::NoHistory,
        (Some(_), None) => Group::ZeroAverage,
        (Some(_), Some(_)) => Group::WithAverage,
    };
    let percent = ratio
        .and_then(|r| r.checked_mul(Decimal::ONE_HUNDRED))
        .and_then(|p| p.ceil().to_u64());
    Ok(Some(Row {
        view: CategorySpendingView {
            name: category.name().to_owned(),
            month_total: two_places(total),
            average: average.map(two_places),
            percent_of_average: percent,
            above_average,
        },
        group,
        ratio: ratio.unwrap_or(Decimal::ZERO),
    }))
}

fn order(a: &Row, b: &Row) -> Ordering {
    a.group
        .cmp(&b.group)
        .then_with(|| b.ratio.cmp(&a.ratio))
        .then_with(|| a.view.name.to_lowercase().cmp(&b.view.name.to_lowercase()))
}

/// As linhas do mês, na ordem da DV6.
fn comparison(
    categories: &[SpendingCategory],
    month: YearMonth,
) -> Result<Vec<CategorySpendingView>, AppError> {
    let mut rows = Vec::new();
    for category in categories {
        if let Some(r) = row(category, month)? {
            rows.push(r);
        }
    }
    rows.sort_by(order);
    Ok(rows.into_iter().map(|r| r.view).collect())
}

impl<C: Clock> App<C> {
    pub(crate) fn all_categories(&self) -> Result<Vec<SpendingCategory>, AppError> {
        self.dispatch();
        self.categories
            .all()
            .map_err(|_| AppError::StorageUnavailable)
    }

    /// As categorias do mês atual, na ordem da DV6. Entrega antes o que
    /// estiver pendente.
    pub fn spending_categories(&self) -> Result<Vec<CategorySpendingView>, AppError> {
        comparison(&self.all_categories()?, YearMonth::of(self.clock.today()))
    }

    /// O mês atual, os 3 anteriores (VS2) e os 2 seguintes (PI2). Entrega
    /// antes o que estiver pendente.
    pub fn spending_history(&self) -> Result<SpendingHistoryView, AppError> {
        let current = YearMonth::of(self.clock.today());
        let past = recent_months(current);
        let next = next_months(current);
        let months_shown = past.len().saturating_add(next.len());
        let all = self.all_categories()?;
        let card_purchases = self.card_purchase_ids(&past)?;
        // Por nome sem maiúsculas: o nome para mostrar e o gasto de cada mês.
        let mut spending: BTreeMap<String, (String, Vec<MonthSpending>)> = BTreeMap::new();
        for c in &all {
            let mut by_month: Vec<MonthSpending> = past
                .iter()
                .map(|m| month_spending(c, *m, &card_purchases))
                .collect();
            by_month.resize(months_shown, MonthSpending::default());
            spending.insert(c.normalized_name(), (c.name().to_owned(), by_month));
        }
        for i in self.known_installments()? {
            let month = YearMonth::of(i.date);
            let Some(at) = next.iter().position(|m| *m == month) else {
                continue;
            };
            let (_, by_month) = spending.entry(normalized(&i.category)).or_insert_with(|| {
                (
                    i.category.clone(),
                    vec![MonthSpending::default(); months_shown],
                )
            });
            if let Some(month) = by_month.get_mut(past.len().saturating_add(at)) {
                month.total = month.total.saturating_sub(i.amount.amount());
                month.card = month.total;
            }
        }
        let categories = spending
            .into_values()
            .filter(|(_, by_month)| by_month.iter().any(|m| m.total > Decimal::ZERO))
            .map(|(name, by_month)| CategoryHistoryView {
                name,
                paid_with: by_month.iter().map(MonthSpending::paid_with).collect(),
                totals: by_month.iter().map(|m| two_places(m.total)).collect(),
            })
            .collect();
        Ok(SpendingHistoryView {
            current: past.len().saturating_sub(1),
            months: past.into_iter().chain(next).map(String::from).collect(),
            categories,
            comparison: comparison(&all, current)?,
        })
    }

    /// As compras no cartão desses meses, lidas de uma vez do Ingestion.
    fn card_purchase_ids(&self, months: &[YearMonth]) -> Result<BTreeSet<String>, AppError> {
        let (Some(first), Some(last)) = (months.first(), months.last()) else {
            return Ok(BTreeSet::new());
        };
        Ok(self
            .ingestion
            .transactions_between(first_day(*first)?, last_day(*last)?)
            .map_err(|_| AppError::StorageUnavailable)?
            .iter()
            .filter(|t| matches!(t.source(), TransactionSource::Card(_)))
            .map(|t| t.transaction_id().as_str().to_owned())
            .collect())
    }

    /// Os gastos que estão no total da categoria em `month` (AAAA-MM), do
    /// mais novo para o mais antigo (VS1). Num mês seguinte, as parcelas que
    /// somam o total dele (PI2). Categoria ou mês desconhecido não tem gastos.
    pub fn category_expenses(
        &self,
        name: &str,
        month: &str,
    ) -> Result<Vec<CategoryExpenseView>, AppError> {
        let Ok(month) = YearMonth::try_from(month.to_owned()) else {
            return Ok(Vec::new());
        };
        if next_months(YearMonth::of(self.clock.today())).contains(&month) {
            return self.category_installments(name, month);
        }
        self.dispatch();
        let Some(category) = self
            .categories
            .by_name(name)
            .map_err(|_| AppError::StorageUnavailable)?
        else {
            return Ok(Vec::new());
        };
        let mut found = Vec::new();
        for expense in category.expenses_in(month) {
            let source = self.expense_source(&expense)?;
            let date = source.as_ref().map(|s| s.date);
            let has_own_category = source.as_ref().is_some_and(|s| s.has_own_category);
            let (description, note) = source.map(|s| (s.description, s.note)).unzip();
            let key = date.map(|_| match &expense.source {
                ExpenseRef::Transaction(id) => ExpenseKey::Transaction(id.as_str().to_owned()),
                ExpenseRef::CashExpense(id) => ExpenseKey::CashExpense(id.as_str().to_owned()),
            });
            let amount = expense.amount.amount();
            found.push((
                (Reverse(date), Reverse(amount), description.clone()),
                CategoryExpenseView {
                    rule_name: match &key {
                        Some(ExpenseKey::Transaction(_)) => description
                            .as_deref()
                            .and_then(ingestion::category_rule_name),
                        _ => None,
                    },
                    note: note.flatten(),
                    has_own_category,
                    expense: key,
                    day: date.map(Date::day),
                    description,
                    amount: two_places(amount),
                },
            ));
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(found.into_iter().map(|(_, view)| view).collect())
    }

    /// As parcelas futuras de todos os cartões. Uma entrada, como um estorno,
    /// não é gasto (PI2). A regra do nome vale já na leitura (RN2).
    fn known_installments(&self) -> Result<Vec<FutureInstallment>, AppError> {
        let rules =
            CategoryRules::load(&*self.ingestion).map_err(|_| AppError::StorageUnavailable)?;
        Ok(self
            .ingestion
            .all_cards()
            .map_err(|_| AppError::StorageUnavailable)?
            .iter()
            .flat_map(|card| card.future_installments().to_vec())
            .filter(|i| i.amount.is_negative())
            .map(|mut i| {
                if let Some(category) = rules.category_for(&i.description) {
                    i.category = category.to_owned();
                }
                i
            })
            .collect())
    }

    fn category_installments(
        &self,
        name: &str,
        month: YearMonth,
    ) -> Result<Vec<CategoryExpenseView>, AppError> {
        let mut found = self.known_installments()?;
        found.retain(|i| month.contains(i.date) && normalized(&i.category) == normalized(name));
        // Valor negativo: o menor é a parcela maior.
        found.sort_by_cached_key(|i| (Reverse(i.date), i.amount.amount(), i.description.clone()));
        Ok(found
            .into_iter()
            .map(|i| CategoryExpenseView {
                expense: None,
                rule_name: None,
                note: None,
                has_own_category: false,
                day: Some(i.date.day()),
                amount: two_places(i.amount.negated().amount()),
                description: Some(i.description),
            })
            .collect())
    }

    pub(crate) fn expense_source(
        &self,
        expense: &CountedExpense,
    ) -> Result<Option<ExpenseSource>, AppError> {
        let storage = |_| AppError::StorageUnavailable;
        Ok(match &expense.source {
            ExpenseRef::Transaction(id) => match TransactionId::new(id.as_str()) {
                Ok(id) => self
                    .ingestion
                    .transaction_by_id(&id)
                    .map_err(storage)?
                    .map(|t| ExpenseSource {
                        date: t.date(),
                        description: t.description().to_owned(),
                        note: t.note().map(str::to_owned),
                        has_own_category: t.has_own_category(),
                    }),
                Err(_) => None,
            },
            ExpenseRef::CashExpense(id) => match CashExpenseId::new(id.as_str()) {
                Ok(id) => self
                    .ingestion
                    .cash_expense_by_id(&id)
                    .map_err(storage)?
                    .map(|c| ExpenseSource {
                        date: c.date(),
                        description: c.description().to_owned(),
                        note: c.note().map(str::to_owned),
                        has_own_category: false,
                    }),
                Err(_) => None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use daily_limit::Money;
    use daily_limit::SpendingCategoryId;
    use daily_limit::inbound::CashExpenseRecorded;
    use rust_decimal_macros::dec;
    use time::OffsetDateTime;
    use time::macros::{date, datetime};

    use super::*;

    struct FixedClock;

    impl Clock for FixedClock {
        fn today(&self) -> Date {
            date!(2026 - 12 - 20)
        }
        fn now(&self) -> OffsetDateTime {
            datetime!(2026-12-20 12:00 UTC)
        }
    }

    #[test]
    fn um_gasto_sem_origem_no_ingestion_fica_sem_dia_nem_descricao_vs1() {
        let app = App::in_memory(FixedClock);
        let mut category = SpendingCategory::new(
            SpendingCategoryId::new("mercado").unwrap(),
            "Mercado",
            "BRL",
        )
        .unwrap();
        let cash = CashExpenseRecorded {
            cash_expense_id: daily_limit::CashExpenseId::new("sumiu").unwrap(),
            amount: Money::new(dec!(30), "BRL").unwrap(),
            category: "Mercado".into(),
            date: FixedClock.today(),
        };
        category
            .apply_cash_expense_recorded(cash, FixedClock.today(), FixedClock.now())
            .unwrap();
        app.categories.add(&mut category).unwrap();

        let found = app.category_expenses("Mercado", "2026-12").unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].expense, None);
        assert_eq!(found[0].day, None);
        assert_eq!(found[0].description, None);
        assert_eq!(found[0].amount, "30.00");
    }
}

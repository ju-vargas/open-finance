//! Quanto cabe no cartão por mês, sem pesar nos seguintes (OC1–OC5).

use std::collections::{BTreeMap, BTreeSet};

use daily_limit::{CardBudget, Money, YearMonth, split_purchase};
use goals::{
    FixedBill, FixedBillRepository, Recognition, SavingsBox, SavingsBoxRepository,
    TransactionToMatch, recognize,
};
use ingestion::{Card, Transaction, TransactionSource, installment_schedule};
use rust_decimal::Decimal;
use time::{Date, Duration};

use crate::app::{App, AppError, two_places, unavailable};
use crate::clock::Clock;
use crate::goals_link::read_for_goals;
use crate::months::{CURRENCY, recent_months};
use crate::statement::{first_day, last_day};

/// Até onde procurar a transação mais antiga (OC2).
const LOOKBACK: Duration = Duration::days(366);
const DAYS_PER_MONTH: Decimal = Decimal::from_parts(30, 0, 0, false, 0);
const SHOWN_BILLS: usize = 12;
const SHOWN_EXPENSES: usize = 10;
pub const MAX_PURCHASE_INSTALLMENTS: u8 = 48;
const MAX_PURCHASE: Decimal = Decimal::from_parts(10_000_000, 0, 0, false, 0);

/// Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct CardBudgetView {
    pub income: String,
    pub fixed_bills: String,
    pub goal_contributions: String,
    pub off_card: String,
    /// De quantos dias saiu a média de `off_card`. Zero: não há histórico.
    pub off_card_days: u32,
    /// Os maiores gastos da média, e todos os que saíram dela (OF2).
    pub off_card_expenses: Vec<OffCardExpenseView>,
    pub per_bill: String,
    /// Da fatura aberta em diante, sem falhas.
    pub bills: Vec<BudgetBillView>,
    /// Os cartões com datas, para o simulador, por nome.
    pub cards: Vec<BudgetCardView>,
    pub has_card_without_dates: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct OffCardExpenseView {
    pub transaction_id: String,
    pub date: Date,
    pub description: String,
    pub note: Option<String>,
    pub amount: String,
    /// Quanto ele acrescenta à média, ou acrescentaria.
    pub per_month: String,
    pub is_one_off: bool,
}

/// As faturas que vencem num mês.
#[derive(Clone, PartialEq, Eq)]
pub struct BudgetBillView {
    /// AAAA-MM.
    pub month: String,
    pub used: String,
    /// Negativo se passou do orçamento.
    pub room: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct BudgetCardView {
    pub id: String,
    pub name: String,
}

/// Uma parcela da compra simulada.
#[derive(Clone, PartialEq, Eq)]
pub struct SimulatedInstallmentView {
    /// AAAA-MM.
    pub month: String,
    pub amount: String,
    /// O que sobra na fatura depois dela.
    pub room: String,
}

struct OffCard {
    monthly: Decimal,
    days: u32,
    /// Os gastos da conta, com os que não se repetem.
    expenses: Vec<Transaction>,
}

/// O orçamento e o que já está em cada fatura, por mês de vencimento.
pub(crate) struct BudgetState {
    budget: CardBudget,
    off_card: OffCard,
    used: BTreeMap<YearMonth, Decimal>,
    /// O mês em que vence a fatura aberta de cada cartão com datas.
    open: Vec<(Card, YearMonth)>,
    has_card_without_dates: bool,
}

impl BudgetState {
    pub(crate) fn room(&self, month: YearMonth) -> Result<Money, AppError> {
        let used = self.used.get(&month).copied().unwrap_or_default();
        self.budget.room(brl(used)?).map_err(unavailable)
    }
}

fn brl(amount: Decimal) -> Result<Money, AppError> {
    Money::new(amount, CURRENCY).map_err(unavailable)
}

fn per_month(total: Decimal, days: u32) -> Result<Decimal, AppError> {
    total
        .checked_div(Decimal::from(days))
        .and_then(|per_day| per_day.checked_mul(DAYS_PER_MONTH))
        .map(|monthly| monthly.round_dp(2))
        .ok_or(AppError::StorageUnavailable)
}

fn largest_expenses(off_card: &OffCard) -> Result<Vec<OffCardExpenseView>, AppError> {
    let mut sorted: Vec<&Transaction> = off_card.expenses.iter().collect();
    // Uma saída é negativa: a maior vem primeiro.
    sorted.sort_by_key(|t| (t.amount().amount(), t.date(), t.transaction_id().clone()));
    let mut in_average = 0_usize;
    sorted
        .into_iter()
        .filter(|t| {
            if t.is_one_off() {
                return true;
            }
            in_average = in_average.saturating_add(1);
            in_average <= SHOWN_EXPENSES
        })
        .map(|t| {
            let amount = t.amount().amount().abs();
            Ok(OffCardExpenseView {
                transaction_id: t.transaction_id().as_str().to_owned(),
                date: t.date(),
                description: t.description().to_owned(),
                note: t.note().map(str::to_owned),
                amount: two_places(amount),
                per_month: two_places(per_month(amount, off_card.days)?),
                is_one_off: t.is_one_off(),
            })
        })
        .collect()
}

fn add(total: &mut Decimal, amount: Decimal) {
    *total = total.saturating_add(amount);
}

/// Se o Goals a reconhece como conta fixa ou aporte.
fn is_reserved(
    t: &Transaction,
    bills: &[FixedBill],
    boxes: &[SavingsBox],
    default_contribution_day: u8,
) -> bool {
    read_for_goals(t).is_some_and(|t| {
        let to_match = TransactionToMatch {
            transaction_id: &t.transaction_id,
            date: t.date,
            amount: t.amount,
            description: &t.description,
        };
        recognize(&to_match, bills, boxes, default_contribution_day) != Recognition::Nothing
    })
}

impl<C: Clock> App<C> {
    /// `None` sem receitas esperadas ou sem um cartão com datas.
    pub fn card_budget(&self) -> Result<Option<CardBudgetView>, AppError> {
        self.dispatch();
        let Some(state) = self.budget_state()? else {
            return Ok(None);
        };
        let first = state.open.iter().map(|(_, month)| *month).min();
        let last = state.used.keys().copied().max();
        let bills = std::iter::successors(first, YearMonth::next)
            .take_while(|m| Some(*m) <= last)
            .take(SHOWN_BILLS)
            .map(|month| {
                Ok(BudgetBillView {
                    month: month.into(),
                    used: two_places(state.used.get(&month).copied().unwrap_or_default()),
                    room: two_places(state.room(month)?.amount()),
                })
            })
            .collect::<Result<_, AppError>>()?;
        let b = &state.budget;
        Ok(Some(CardBudgetView {
            income: two_places(b.income.amount()),
            fixed_bills: two_places(b.fixed_bills.amount()),
            goal_contributions: two_places(b.goal_contributions.amount()),
            off_card: two_places(b.off_card.amount()),
            off_card_days: state.off_card.days,
            off_card_expenses: largest_expenses(&state.off_card)?,
            per_bill: two_places(b.per_bill().map_err(unavailable)?.amount()),
            bills,
            cards: state
                .open
                .iter()
                .map(|(card, _)| BudgetCardView {
                    id: card.card_id().as_str().to_owned(),
                    name: card.name().to_owned(),
                })
                .collect(),
            has_card_without_dates: state.has_card_without_dates,
        }))
    }

    /// O que uma compra feita hoje deixaria em cada fatura (OC5). Não grava nada.
    pub fn simulate_card_purchase(
        &self,
        card_id: &str,
        amount: Decimal,
        installments: u8,
    ) -> Result<Vec<SimulatedInstallmentView>, AppError> {
        let is_valid = amount > Decimal::ZERO
            && amount <= MAX_PURCHASE
            && amount.normalize().scale() <= 2
            && (1..=MAX_PURCHASE_INSTALLMENTS).contains(&installments);
        if !is_valid {
            return Err(AppError::InvalidPurchase);
        }
        let state = self.budget_state()?.ok_or(AppError::UnknownCard)?;
        let (_, first) = state
            .open
            .iter()
            .find(|(card, _)| card.card_id().as_str() == card_id)
            .ok_or(AppError::UnknownCard)?;
        let parts =
            split_purchase(brl(amount)?, installments).map_err(|_| AppError::InvalidPurchase)?;
        std::iter::successors(Some(*first), YearMonth::next)
            .zip(parts)
            .map(|(month, part)| {
                let left = state
                    .room(month)?
                    .checked_sub(part)
                    .map_err(|_| AppError::InvalidPurchase)?;
                Ok(SimulatedInstallmentView {
                    month: month.into(),
                    amount: two_places(part.amount()),
                    room: two_places(left.amount()),
                })
            })
            .collect()
    }

    pub(crate) fn budget_state(&self) -> Result<Option<BudgetState>, AppError> {
        let off_card = self.off_card_spending()?;
        let budget = self
            .current()?
            .card_budget(brl(off_card.monthly)?)
            .map_err(unavailable)?;
        let Some(budget) = budget else {
            return Ok(None);
        };
        let mut cards = self.ingestion.all_cards().map_err(unavailable)?;
        cards.sort_by_cached_key(|c| (c.name().to_lowercase(), c.card_id().clone()));
        let paid_bills = self.fixed_bill_payments()?;
        let mut used = BTreeMap::new();
        let mut open = Vec::new();
        let mut has_card_without_dates = false;
        for card in cards {
            match self.add_bills(&card, &paid_bills, &mut used)? {
                Some(month) => open.push((card, month)),
                None => has_card_without_dates = true,
            }
        }
        if open.is_empty() {
            return Ok(None);
        }
        Ok(Some(BudgetState {
            budget,
            off_card,
            used,
            open,
            has_card_without_dates,
        }))
    }

    /// Soma a fatura aberta e as próximas de um cartão (OC3). Devolve o mês em
    /// que a aberta vence; `None` sem as datas.
    fn add_bills(
        &self,
        card: &Card,
        paid_bills: &BTreeSet<String>,
        used: &mut BTreeMap<YearMonth, Decimal>,
    ) -> Result<Option<YearMonth>, AppError> {
        let today = self.clock.today();
        let (Some(cycle), Some(bills)) = (card.billing_cycle(), self.split_bills(card)?) else {
            return Ok(None);
        };
        let open_month = YearMonth::of(bills.open.dates.due);
        let since = cycle.last_closing(today).map_err(unavailable)?;
        let fixed: Decimal = self
            .ingestion
            .transactions_between(since, today)
            .map_err(unavailable)?
            .iter()
            .filter(|t| matches!(t.source(), TransactionSource::Card(id) if id == card.card_id()))
            .filter(|t| paid_bills.contains(t.transaction_id().as_str()))
            .map(|t| t.amount().amount().abs())
            .fold(Decimal::ZERO, Decimal::saturating_add);
        let total = used.entry(open_month).or_default();
        add(total, bills.open.purchases.amount());
        add(total, bills.open.coming.amount());
        *total = total.saturating_sub(fixed);

        let schedule = installment_schedule(&*self.ingestion, card, today).map_err(unavailable)?;
        for bill in schedule.iter().flat_map(|s| &s.bills) {
            if bill.dates.closing > bills.open.dates.closing {
                let total = used.entry(YearMonth::of(bill.dates.due)).or_default();
                add(total, bill.installments.amount());
            }
        }
        Ok(Some(open_month))
    }

    fn fixed_bill_payments(&self) -> Result<BTreeSet<String>, AppError> {
        let bills = FixedBillRepository::all(&*self.goals).map_err(unavailable)?;
        Ok(bills
            .iter()
            .flat_map(|b| b.snapshot().payments.into_values())
            .map(|id| id.as_str().to_owned())
            .collect())
    }

    /// A média mensal do que sai da conta e da carteira, sem as contas fixas e
    /// os aportes (OC2).
    fn off_card_spending(&self) -> Result<OffCard, AppError> {
        let current = YearMonth::of(self.clock.today());
        let months = recent_months(current);
        let past: Vec<YearMonth> = months.into_iter().filter(|m| *m < current).collect();
        let (Some(first), Some(last)) = (past.first(), past.last()) else {
            return Err(AppError::StorageUnavailable);
        };
        let (first, last) = (first_day(*first)?, last_day(*last)?);
        let transactions = self
            .ingestion
            .transactions_between(first.saturating_sub(LOOKBACK), last)
            .map_err(unavailable)?;
        let Some(oldest) = transactions.iter().map(Transaction::date).min() else {
            return Ok(OffCard {
                monthly: Decimal::ZERO,
                days: 0,
                expenses: Vec::new(),
            });
        };
        let from = first.max(oldest);

        let bills = FixedBillRepository::all(&*self.goals).map_err(unavailable)?;
        let boxes = SavingsBoxRepository::all(&*self.goals).map_err(unavailable)?;
        let day = self.default_contribution_day()?;
        let mut total = Decimal::ZERO;
        let expenses: Vec<Transaction> = transactions
            .into_iter()
            .filter(|t| t.date() >= from && t.is_expense())
            .filter(|t| matches!(t.source(), TransactionSource::Account(_)))
            .filter(|t| !is_reserved(t, &bills, &boxes, day))
            .collect();
        for t in expenses.iter().filter(|t| !t.is_one_off()) {
            add(&mut total, t.amount().amount().abs());
        }
        for month in past {
            for cash in self.dated_expenses(month)? {
                if cash.transaction_id.is_none() && cash.date >= from {
                    add(&mut total, cash.amount);
                }
            }
        }

        let days = last
            .to_julian_day()
            .saturating_sub(from.to_julian_day())
            .saturating_add(1);
        let days = u32::try_from(days).map_err(unavailable)?;
        Ok(OffCard {
            monthly: per_month(total, days)?,
            days,
            expenses,
        })
    }
}

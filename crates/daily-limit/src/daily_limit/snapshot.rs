//! O estado gravável de um DailyLimit e a volta dele, com as regras conferidas.

use std::collections::{BTreeMap, BTreeSet};

use time::Date;

use super::{
    DailyLimit, DailyLimitError, DailyLimitId, DatedBill, ExpectedIncome, Expense, FixedBill,
    GoalContribution, MAX_KEYWORD_LEN, MAX_TEXT_LEN, Marking, Result, same_currency, validate_text,
};
use crate::inbound::ExpenseRef;
use crate::money::{Currency, Money};
use crate::year_month::YearMonth;
use crate::{AccountId, CardId, ExpectedIncomeId, FixedBillId, SavingsBoxId, TransactionId};

/// O estado de um DailyLimit, só dados (P1). Disponível, pendentes e
/// limites dos dias são recalculados; o saldo-base do dia é guardado (D2).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyLimitSnapshot {
    pub id: DailyLimitId,
    pub month: YearMonth,
    pub currency: Currency,
    pub today: Date,
    pub account_balances: BTreeMap<AccountId, Money>,
    pub open_bills: BTreeMap<CardId, Money>,
    pub wallet: Money,
    pub expected_incomes: BTreeMap<ExpectedIncomeId, ExpectedIncomeSnapshot>,
    pub fixed_bills: BTreeMap<FixedBillId, FixedBillSnapshot>,
    pub goal_contributions: BTreeMap<SavingsBoxId, GoalContributionSnapshot>,
    pub expenses: Vec<ExpenseSnapshot>,
    pub not_expenses: BTreeSet<TransactionId>,
    pub processed: BTreeSet<ExpenseRef>,
    pub markings: BTreeMap<TransactionId, MarkingSnapshot>,
    pub day_base: Money,
    /// O último limite de cada dia do mês que já passou (CL1).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub closed_days: BTreeMap<Date, Money>,
    /// As faturas com vencimento, dos cartões com datas (BC8).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub card_bills: BTreeMap<CardId, Vec<DatedBill>>,
    /// O saldo-base só com as faturas que vencem no mês (BC9).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub month_base: Option<Money>,
    /// O saldo-base até a véspera de cada receita (PD4).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub payday_bases: BTreeMap<Date, Money>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedIncomeSnapshot {
    pub description: String,
    pub amount: Money,
    pub day: u8,
    pub match_keyword: Option<String>,
    pub received: bool,
    /// A transação que marcou a receita como recebida (IR3).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub received_by: Option<TransactionId>,
    /// O depósito deste mês e o do anterior (SL3).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub received_amount: Option<Money>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub received_day: Option<u8>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub previous_received: Option<Money>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedBillSnapshot {
    pub amount: Money,
    pub paid: bool,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub due_day: Option<u8>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalContributionSnapshot {
    pub monthly: Money,
    pub contributed: Money,
    pub transactions: BTreeSet<TransactionId>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpenseSnapshot {
    pub source: ExpenseRef,
    pub date: Date,
    pub amount: Money,
    /// O cartão da compra (BC8).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub card_id: Option<CardId>,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkingSnapshot {
    pub internal: bool,
    pub withdrawal: bool,
}

impl DailyLimit {
    pub fn snapshot(&self) -> DailyLimitSnapshot {
        DailyLimitSnapshot {
            id: self.id.clone(),
            month: self.month,
            currency: self.currency,
            today: self.today,
            account_balances: self.account_balances.clone(),
            open_bills: self.open_bills.clone(),
            wallet: self.wallet,
            expected_incomes: self
                .expected_incomes
                .iter()
                .map(|(id, i)| {
                    let income = ExpectedIncomeSnapshot {
                        description: i.description.clone(),
                        amount: i.amount,
                        day: i.day,
                        match_keyword: i.keyword.clone(),
                        received: i.received,
                        received_by: i.received_by.clone(),
                        received_amount: i.received_amount,
                        received_day: i.received_day,
                        previous_received: i.previous_received,
                    };
                    (id.clone(), income)
                })
                .collect(),
            fixed_bills: self
                .fixed_bills
                .iter()
                .map(|(id, b)| {
                    let bill = FixedBillSnapshot {
                        amount: b.amount,
                        paid: b.paid,
                        due_day: b.due_day,
                    };
                    (id.clone(), bill)
                })
                .collect(),
            goal_contributions: self
                .goal_contributions
                .iter()
                .map(|(id, g)| {
                    let goal = GoalContributionSnapshot {
                        monthly: g.monthly,
                        contributed: g.contributed,
                        transactions: g.transactions.clone(),
                    };
                    (id.clone(), goal)
                })
                .collect(),
            expenses: self
                .expenses
                .iter()
                .map(|(source, e)| ExpenseSnapshot {
                    source: source.clone(),
                    date: e.date,
                    amount: e.amount,
                    card_id: e.card_id.clone(),
                })
                .collect(),
            not_expenses: self.not_expenses.clone(),
            processed: self.processed.clone(),
            markings: self
                .markings
                .iter()
                .map(|(id, m)| {
                    let marking = MarkingSnapshot {
                        internal: m.internal,
                        withdrawal: m.withdrawal,
                    };
                    (id.clone(), marking)
                })
                .collect(),
            day_base: self.day_base,
            closed_days: self.closed_days.clone(),
            card_bills: self.card_bills.clone(),
            month_base: self.month_base,
            payday_bases: self.payday_bases.clone(),
        }
    }

    /// Reconstrói a partir de um snapshot, validando tudo de novo e sem
    /// levantar evento. O saldo-base do dia vem do snapshot (D2, P1).
    pub fn restore(s: DailyLimitSnapshot) -> Result<Self> {
        if s.id != DailyLimitId::for_month(s.month) {
            return Err(DailyLimitError::InvalidSnapshot);
        }
        if !s.month.contains(s.today) {
            return Err(DailyLimitError::DateOutsideMonth);
        }
        let c = s.currency;
        for m in s.account_balances.values().chain(s.open_bills.values()) {
            same_currency(c, m)?;
        }
        same_currency(c, &s.wallet)?;
        same_currency(c, &s.day_base)?;
        for base in s.month_base.iter().chain(s.payday_bases.values()) {
            same_currency(c, base)?;
        }
        if s.payday_bases.keys().any(|end| *end < s.today) {
            return Err(DailyLimitError::InvalidSnapshot);
        }
        for bills in s.card_bills.values() {
            if bills.is_empty() {
                return Err(DailyLimitError::InvalidSnapshot);
            }
            for bill in bills {
                same_currency(c, &bill.owed)?;
                same_currency(c, &bill.installments)?;
            }
        }
        let expected_incomes = restore_incomes(c, s.expected_incomes)?;
        let fixed_bills = restore_fixed_bills(c, s.fixed_bills)?;
        let goal_contributions = restore_goal_contributions(c, s.goal_contributions)?;
        let expenses = restore_expenses(c, s.month, s.expenses)?;
        for (date, limit) in &s.closed_days {
            same_currency(c, limit)?;
            if !s.month.contains(*date) {
                return Err(DailyLimitError::DateOutsideMonth);
            }
            if *date >= s.today {
                return Err(DailyLimitError::InvalidSnapshot);
            }
        }

        let zero = Money::zero(c);
        let mut dl = Self {
            id: s.id,
            month: s.month,
            currency: c,
            version: 0,
            today: s.today,
            account_balances: s.account_balances,
            open_bills: s.open_bills,
            card_bills: s.card_bills,
            wallet: s.wallet,
            expected_incomes,
            fixed_bills,
            goal_contributions,
            expenses,
            not_expenses: s.not_expenses,
            processed: s.processed,
            markings: s
                .markings
                .into_iter()
                .map(|(id, m)| {
                    let marking = Marking {
                        internal: m.internal,
                        withdrawal: m.withdrawal,
                    };
                    (id, marking)
                })
                .collect(),
            closed_days: s.closed_days,
            balance: zero,
            pending_income: zero,
            pending_fixed_bills: zero,
            pending_goal_contributions: zero,
            day_base: s.day_base,
            month_base: s.month_base,
            payday_bases: s.payday_bases,
            days: Vec::new(),
            events: Vec::new(),
        };
        // Nunca `refresh()`: ele recalcularia o saldo-base do dia (D2).
        dl.refresh_values()?;
        let spent = dl.spent_today()?;
        dl.distribute(spent)?;
        Ok(dl)
    }
}

fn restore_incomes(
    c: Currency,
    incomes: BTreeMap<ExpectedIncomeId, ExpectedIncomeSnapshot>,
) -> Result<BTreeMap<ExpectedIncomeId, ExpectedIncome>> {
    let mut restored = BTreeMap::new();
    for (id, i) in incomes {
        same_currency(c, &i.amount)?;
        if !i.amount.is_positive() {
            return Err(DailyLimitError::NonPositiveAmount);
        }
        if !(1..=31).contains(&i.day) {
            return Err(DailyLimitError::InvalidDueDay);
        }
        validate_text(&i.description, MAX_TEXT_LEN)?;
        if let Some(k) = &i.match_keyword {
            validate_text(k, MAX_KEYWORD_LEN)?;
            if *k != k.trim().to_uppercase() {
                return Err(DailyLimitError::InvalidText);
            }
        }
        for learned in [i.received_amount, i.previous_received].iter().flatten() {
            same_currency(c, learned)?;
            if !learned.is_positive() {
                return Err(DailyLimitError::NonPositiveAmount);
            }
        }
        if i.received_day.is_some_and(|d| !(1..=31).contains(&d)) {
            return Err(DailyLimitError::InvalidDueDay);
        }
        let income = ExpectedIncome {
            description: i.description,
            amount: i.amount,
            day: i.day,
            keyword: i.match_keyword,
            received: i.received,
            received_by: i.received_by,
            received_amount: i.received_amount,
            received_day: i.received_day,
            previous_received: i.previous_received,
        };
        restored.insert(id, income);
    }
    Ok(restored)
}

fn restore_fixed_bills(
    c: Currency,
    bills: BTreeMap<FixedBillId, FixedBillSnapshot>,
) -> Result<BTreeMap<FixedBillId, FixedBill>> {
    let mut restored = BTreeMap::new();
    for (id, b) in bills {
        same_currency(c, &b.amount)?;
        if b.amount.is_negative() {
            return Err(DailyLimitError::NegativeAmount);
        }
        if b.due_day.is_some_and(|d| !(1..=31).contains(&d)) {
            return Err(DailyLimitError::InvalidDueDay);
        }
        let bill = FixedBill {
            amount: b.amount,
            paid: b.paid,
            due_day: b.due_day,
        };
        restored.insert(id, bill);
    }
    Ok(restored)
}

fn restore_goal_contributions(
    c: Currency,
    goals: BTreeMap<SavingsBoxId, GoalContributionSnapshot>,
) -> Result<BTreeMap<SavingsBoxId, GoalContribution>> {
    let mut restored = BTreeMap::new();
    for (id, g) in goals {
        same_currency(c, &g.monthly)?;
        same_currency(c, &g.contributed)?;
        if g.monthly.is_negative() || g.contributed.is_negative() {
            return Err(DailyLimitError::NegativeAmount);
        }
        let goal = GoalContribution {
            monthly: g.monthly,
            contributed: g.contributed,
            transactions: g.transactions,
        };
        restored.insert(id, goal);
    }
    Ok(restored)
}

fn restore_expenses(
    c: Currency,
    month: YearMonth,
    expenses: Vec<ExpenseSnapshot>,
) -> Result<BTreeMap<ExpenseRef, Expense>> {
    let mut restored = BTreeMap::new();
    for e in expenses {
        same_currency(c, &e.amount)?;
        if !e.amount.is_positive() {
            return Err(DailyLimitError::NonPositiveAmount);
        }
        if !month.contains(e.date) {
            return Err(DailyLimitError::DateOutsideMonth);
        }
        let expense = Expense {
            date: e.date,
            amount: e.amount,
            card_id: e.card_id,
        };
        if restored.insert(e.source, expense).is_some() {
            return Err(DailyLimitError::InvalidSnapshot);
        }
    }
    Ok(restored)
}

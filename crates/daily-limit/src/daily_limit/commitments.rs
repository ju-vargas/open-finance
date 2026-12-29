//! As contas fixas e os aportes que o mês precisa pagar.

use std::collections::BTreeSet;

use time::OffsetDateTime;

use super::{DailyLimit, DailyLimitError, FixedBill, GoalContribution, Result};
use crate::money::Money;
use crate::year_month::YearMonth;
use crate::{FixedBillId, SavingsBoxId, TransactionId};

impl DailyLimit {
    /// Reação a FixedBillRegistered.
    pub fn register_fixed_bill(
        &mut self,
        id: FixedBillId,
        amount: Money,
        due_day: u8,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(amount)?;
        if !(1..=31).contains(&due_day) {
            return Err(DailyLimitError::InvalidDueDay);
        }
        if amount.is_negative() {
            return Err(DailyLimitError::NegativeAmount);
        }
        self.transact(|dl| {
            let paid = dl.fixed_bills.get(&id).is_some_and(|b| b.paid);
            let bill = FixedBill {
                amount,
                due_day: Some(due_day),
                paid,
            };
            dl.fixed_bills.insert(id, bill);
            dl.recalculate(now)
        })
    }

    /// Reação a FixedBillPaid: desfaz o abatimento da transação do pagamento,
    /// se houve (D5, D15), e deixa de descontar a conta se o pagamento é do
    /// mês deste DailyLimit (G16).
    pub fn mark_fixed_bill_paid(
        &mut self,
        id: FixedBillId,
        transaction_id: TransactionId,
        month: YearMonth,
        now: OffsetDateTime,
    ) -> Result<()> {
        let zero = Money::zero(self.currency);
        self.transact(|dl| {
            dl.exclude_from_expenses(transaction_id);
            if month != dl.month {
                return dl.recalculate(now);
            }
            dl.fixed_bills
                .entry(id)
                .or_insert(FixedBill {
                    amount: zero,
                    due_day: None,
                    paid: true,
                })
                .paid = true;
            dl.recalculate(now)
        })
    }

    /// Reação a FixedBillRemoved: a conta sai do mês e não passa ao seguinte
    /// (G9, GW4). Os pagamentos já reconhecidos continuam fora dos gastos.
    pub fn remove_fixed_bill(&mut self, id: FixedBillId, now: OffsetDateTime) -> Result<()> {
        if !self.fixed_bills.contains_key(&id) {
            return Ok(());
        }
        self.transact(|dl| {
            dl.fixed_bills.remove(&id);
            dl.recalculate(now)
        })
    }

    /// Reação a SavingsBoxClosed: o aporte sai do mês e não passa ao seguinte
    /// (G9, GW4). Os aportes já reconhecidos continuam fora dos gastos.
    pub fn remove_goal_contribution(
        &mut self,
        savings_box_id: SavingsBoxId,
        now: OffsetDateTime,
    ) -> Result<()> {
        if !self.goal_contributions.contains_key(&savings_box_id) {
            return Ok(());
        }
        self.transact(|dl| {
            dl.goal_contributions.remove(&savings_box_id);
            dl.recalculate(now)
        })
    }

    /// Reação a SavingsBoxCreated e MonthlyContributionRecalculated.
    pub fn set_goal_contribution(
        &mut self,
        savings_box_id: SavingsBoxId,
        monthly_contribution: Money,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(monthly_contribution)?;
        if monthly_contribution.is_negative() {
            return Err(DailyLimitError::NegativeAmount);
        }
        let zero = Money::zero(self.currency);
        self.transact(|dl| {
            dl.goal_contributions
                .entry(savings_box_id)
                .or_insert_with(|| GoalContribution {
                    monthly: zero,
                    contributed: zero,
                    transactions: BTreeSet::new(),
                })
                .monthly = monthly_contribution;
            dl.recalculate(now)
        })
    }

    /// Reação a ContributionRecorded: a transação deixa de ser gasto (D5,
    /// D15) e, se o aporte é do mês deste DailyLimit, sai do que falta (G16).
    /// Idempotente por transação.
    pub fn record_goal_contribution(
        &mut self,
        savings_box_id: SavingsBoxId,
        transaction_id: TransactionId,
        amount: Money,
        month: YearMonth,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(amount)?;
        if !amount.is_positive() {
            return Err(DailyLimitError::NonPositiveAmount);
        }
        let zero = Money::zero(self.currency);
        self.transact(|dl| {
            if month != dl.month {
                dl.exclude_from_expenses(transaction_id);
                return dl.recalculate(now);
            }
            let entry = dl
                .goal_contributions
                .entry(savings_box_id)
                .or_insert_with(|| GoalContribution {
                    monthly: zero,
                    contributed: zero,
                    transactions: BTreeSet::new(),
                });
            if entry.transactions.insert(transaction_id.clone()) {
                entry.contributed = entry.contributed.checked_add(amount)?;
            }
            dl.exclude_from_expenses(transaction_id);
            dl.recalculate(now)
        })
    }
}

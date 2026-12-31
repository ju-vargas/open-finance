//! As reações às transações e aos gastos em dinheiro do Ingestion.

use time::OffsetDateTime;

use super::{DailyLimit, DailyLimitError, DailyLimitEvent, Expense, Marking, Result};
use crate::TransactionId;
use crate::inbound::{
    CashExpenseRecorded, CounterpartyIdentified, ExpenseRef, TransactionDateCorrected,
    TransactionImported, TransactionReclassified,
};
use crate::money::Money;

impl DailyLimit {
    pub fn apply_transaction_imported(
        &mut self,
        tx: TransactionImported,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        let key = ExpenseRef::Transaction(tx.transaction_id.clone());
        if self.processed.contains(&key) {
            return Ok(());
        }
        self.transact(|dl| {
            dl.processed.insert(key.clone());
            dl.markings.insert(
                tx.transaction_id.clone(),
                Marking {
                    internal: tx.is_internal_transfer,
                    withdrawal: tx.is_cash_withdrawal,
                },
            );

            if tx.is_cash_withdrawal {
                // D16: o dinheiro sai da conta e vai para a carteira.
                let withdrawn = Money::of(tx.amount.amount().abs(), dl.currency);
                dl.wallet = dl.wallet.checked_add(withdrawn)?;
                return dl.recalculate(now);
            }
            if tx.is_internal_transfer {
                return Ok(());
            }
            if tx.amount.is_positive() {
                // D4: entrada nunca reduz o limite; pode ser uma receita esperada.
                if let Some(id) = dl.matching_income(&tx) {
                    dl.receive(&id, &tx);
                    return dl.recalculate(now);
                }
                return Ok(());
            }
            if !tx.amount.is_negative() || dl.not_expenses.contains(&tx.transaction_id) {
                return Ok(());
            }
            let mut card_id = None;
            if let Some(purchase) = tx.card_purchase {
                // A parcela que o limite já reservava só muda de lugar: das
                // parcelas para a fatura em aberto (BC10).
                if purchase.was_future_installment && dl.card_bills.contains_key(&purchase.card_id)
                {
                    dl.not_expenses.insert(tx.transaction_id);
                    return Ok(());
                }
                card_id = Some(purchase.card_id);
            }
            let expense = Expense {
                date: tx.date,
                amount: tx.amount.negated(),
                card_id,
            };
            dl.add_expense(key, expense, now)
        })
    }

    /// Reação a CounterpartyIdentified (CP4): com o nome, a transação já
    /// importada pode casar com uma receita esperada pendente. Não lança gasto
    /// nem mexe na carteira, porque a importação já fez isso.
    pub fn apply_counterparty_identified(
        &mut self,
        identified: CounterpartyIdentified,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(identified.amount)?;
        if !identified.amount.is_positive()
            || identified.is_internal_transfer
            || identified.is_cash_withdrawal
        {
            return Ok(());
        }
        let tx = TransactionImported {
            transaction_id: identified.transaction_id,
            date: identified.date,
            amount: identified.amount,
            description: identified.description,
            category: identified.category,
            is_internal_transfer: false,
            is_cash_withdrawal: false,
            counterparty_name: Some(identified.counterparty_name),
            card_purchase: None,
        };
        let Some(id) = self.matching_income(&tx) else {
            return Ok(());
        };
        self.transact(|dl| {
            dl.receive(&id, &tx);
            dl.recalculate(now)
        })
    }

    /// Reação a TransactionReclassified (D17): desfaz o efeito da marca antiga
    /// e aplica o da nova. Idempotente; se chegar antes da importação, vale ela,
    /// e o TransactionImported que vier depois é ignorado.
    pub fn apply_transaction_reclassified(
        &mut self,
        tx: TransactionReclassified,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        let new = Marking {
            internal: tx.is_internal_transfer || tx.is_cash_withdrawal,
            withdrawal: tx.is_cash_withdrawal,
        };
        let old = self.markings.get(&tx.transaction_id).copied();
        match old {
            Some(old) if old == new => return Ok(()),
            // Transação de outro mês, nunca vista aqui: não é deste DailyLimit.
            None if !self.month.contains(tx.date) => return Ok(()),
            _ => {}
        }
        let key = ExpenseRef::Transaction(tx.transaction_id.clone());
        let withdrawn = Money::of(tx.amount.amount().abs(), self.currency);
        self.transact(|dl| {
            dl.processed.insert(key.clone());
            dl.markings.insert(tx.transaction_id.clone(), new);

            if old.is_some_and(|o| o.withdrawal) {
                dl.wallet = dl.wallet.checked_sub(withdrawn)?;
            }
            let card_id = dl.expenses.remove(&key).and_then(|e| e.card_id);

            let mut deducted_today = false;
            if new.withdrawal {
                dl.wallet = dl.wallet.checked_add(withdrawn)?;
            } else if !new.internal
                && tx.amount.is_negative()
                && !dl.not_expenses.contains(&tx.transaction_id)
                && tx.date >= dl.today
                && dl.month.contains(tx.date)
            {
                dl.expenses.insert(
                    key.clone(),
                    Expense {
                        date: tx.date,
                        amount: tx.amount.negated(),
                        card_id,
                    },
                );
                deducted_today = tx.date == dl.today;
            }
            // O saldo já reflete a transação reclassificada: o saldo-base do dia
            // é recalculado com os gastos de hoje corrigidos (D2).
            dl.recalculate(now)?;
            if deducted_today {
                dl.emit_deducted(now);
            }
            Ok(())
        })
    }

    /// Reação a TransactionDateCorrected (HR4): o gasto passa para o dia certo.
    /// O que não é gasto, ou já é de um dia fechado, não muda nada. Idempotente.
    pub fn apply_transaction_date_corrected(
        &mut self,
        tx: TransactionDateCorrected,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(tx.amount)?;
        if tx.is_internal_transfer || tx.is_cash_withdrawal || !tx.amount.is_negative() {
            return Ok(());
        }
        let key = ExpenseRef::Transaction(tx.transaction_id.clone());
        let counted_on = self.expenses.get(&key).map(|e| e.date);
        let counts = tx.date >= self.today
            && self.month.contains(tx.date)
            && !self.not_expenses.contains(&tx.transaction_id);
        if counted_on == counts.then_some(tx.date) {
            return Ok(());
        }
        self.transact(|dl| {
            dl.processed.insert(key.clone());
            dl.expenses.remove(&key);
            if counts {
                dl.expenses.insert(
                    key,
                    Expense {
                        date: tx.date,
                        amount: tx.amount.negated(),
                        card_id: tx.card_id,
                    },
                );
            }
            dl.recalculate(now)?;
            if counts && tx.date == dl.today {
                dl.emit_deducted(now);
            }
            Ok(())
        })
    }

    /// Reação a CashExpenseRecorded. Sem deduplicação por hash: cada registro
    /// é um gasto distinto, mas o mesmo evento entregue duas vezes conta uma vez.
    pub fn apply_cash_expense_recorded(
        &mut self,
        cash: CashExpenseRecorded,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(cash.amount)?;
        if !cash.amount.is_positive() {
            return Err(DailyLimitError::NonPositiveAmount);
        }
        let key = ExpenseRef::CashExpense(cash.cash_expense_id.clone());
        if self.processed.contains(&key) {
            return Ok(());
        }
        self.transact(|dl| {
            dl.processed.insert(key.clone());
            dl.wallet = dl.wallet.checked_sub(cash.amount)?;
            if cash.date == dl.today {
                let expense = Expense {
                    date: cash.date,
                    amount: cash.amount,
                    card_id: None,
                };
                return dl.add_expense(key, expense, now);
            }
            // Dia anterior ou futuro: o dinheiro já saiu da carteira, mas não é
            // gasto de hoje (D14).
            if cash.date > dl.today && dl.month.contains(cash.date) {
                dl.expenses.insert(
                    key,
                    Expense {
                        date: cash.date,
                        amount: cash.amount,
                        card_id: None,
                    },
                );
            }
            dl.recalculate(now)
        })
    }

    pub(super) fn exclude_from_expenses(&mut self, transaction_id: TransactionId) {
        self.expenses
            .remove(&ExpenseRef::Transaction(transaction_id.clone()));
        self.not_expenses.insert(transaction_id);
    }

    /// Registra um gasto de hoje ou futuro (D14). Gasto de hoje reduz o limite
    /// do dia e levanta ExpenseDeducted (e ExcessDiluted, se passou do limite).
    fn add_expense(
        &mut self,
        key: ExpenseRef,
        expense: Expense,
        now: OffsetDateTime,
    ) -> Result<()> {
        let date = expense.date;
        if date < self.today || !self.month.contains(date) {
            return Ok(());
        }
        self.expenses.insert(key, expense);
        if date != self.today {
            return Ok(());
        }
        // O saldo-base do dia NÃO é recalculado aqui (D2): o gasto só passa a
        // contar em "gastos de hoje". Para um gasto em dinheiro, a carteira caiu
        // na mesma medida, e o saldo-base continuaria igual de qualquer forma.
        self.refresh_values()?;
        let spent = self.spent_today()?;
        self.distribute(spent)?;
        self.emit_deducted(now);
        Ok(())
    }

    /// ExpenseDeducted e, se o gasto de hoje passou do limite, ExcessDiluted.
    fn emit_deducted(&mut self, now: OffsetDateTime) {
        let today = self.today_limit();
        self.events.push(DailyLimitEvent::ExpenseDeducted {
            daily_limit_id: self.id.clone(),
            occurred_on: now,
            date: today.date,
            limit: today.limit,
            spent: today.spent,
        });
        if today.spent.amount() > today.limit.amount() && self.days.len() > 1 {
            self.events.push(DailyLimitEvent::ExcessDiluted {
                daily_limit_id: self.id.clone(),
                occurred_on: now,
                days: self.days.clone(),
            });
        }
    }
}

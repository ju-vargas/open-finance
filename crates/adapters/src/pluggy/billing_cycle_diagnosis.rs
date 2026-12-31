//! Diagnóstico do ciclo da fatura (BC2): compara o fechamento e o vencimento
//! informados com as faturas do banco. Só contagens e proporções.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use ingestion::{BillingCycle, SourceError};
use rust_decimal::Decimal;
use time::Date;

use super::diagnosis::{DIAGNOSIS_WINDOW_DAYS, ratio, sum};
use super::{PluggySource, date_of, days_before, transaction_date, wire};

/// O mês da fatura do banco em relação ao previsto pela regra.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BillMatch {
    pub same: usize,
    pub earlier: usize,
    pub later: usize,
}

impl BillMatch {
    fn add(&mut self, found: Ordering) {
        let count = match found {
            Ordering::Equal => &mut self.same,
            Ordering::Less => &mut self.earlier,
            Ordering::Greater => &mut self.later,
        };
        increment(count);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BillingCycleDiagnosis {
    /// Compras lançadas à vista, fora do dia do fechamento.
    pub single_purchases: BillMatch,
    /// Compras lançadas em parcelas, fora do dia do fechamento.
    pub installments: BillMatch,
    pub on_closing_day: BillMatch,
    /// Lançadas sem `billId`, ou com um que o `/bills` não devolve.
    pub without_known_bill: usize,
    pub bills: usize,
    pub bills_on_due_day: usize,
    pub pending_before_last_closing: usize,
    pub pending_in_open_bill: usize,
    pub future_in_open_bill: usize,
    pub future_in_later_bills: usize,
    /// Quantas faturas vencem em cada dia do mês.
    pub due_days: BTreeMap<u8, usize>,
    /// Pendentes com data futura que dizem ser parcela.
    pub future_with_installments: usize,
    pub credits: usize,
    pub credits_equal_to_a_bill: usize,
    /// Compras desde o último fechamento ÷ fatura em aberto (CB2).
    pub purchases_ratio: Option<Decimal>,
    /// O mesmo, menos as entradas do período.
    pub purchases_minus_credits_ratio: Option<Decimal>,
    /// A última fatura fechada ÷ fatura em aberto.
    pub last_bill_ratio: Option<Decimal>,
    /// (Última fatura + compras − entradas) ÷ fatura em aberto. Perto de 1,
    /// o que o CB2 calcula bate com as transações (BC4).
    pub reconciled_ratio: Option<Decimal>,
}

fn increment(count: &mut usize) {
    *count = count.saturating_add(1);
}

fn installments_of(t: &wire::DiagnosisTransaction) -> u32 {
    t.credit_card_metadata
        .as_ref()
        .and_then(|m| m.total_installments)
        .unwrap_or(1)
}

fn month_of(date: Date) -> (i32, u8) {
    (date.year(), u8::from(date.month()))
}

impl PluggySource<'_> {
    pub(super) fn billing_cycle_diagnosis(
        &self,
        cycle: BillingCycle,
    ) -> Result<Vec<BillingCycleDiagnosis>, SourceError> {
        let key = self.auth()?;
        let date_from = days_before(self.today, DIAGNOSIS_WINDOW_DAYS)?;
        let mut out = Vec::new();
        for item in self.connections {
            let accounts: Vec<wire::DiagnosisAccount> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            for card in accounts.iter().filter(|a| a.kind == "CREDIT") {
                let txs: Vec<wire::DiagnosisTransaction> =
                    self.cursor_pages(&key, &card.id, &date_from)?;
                let bills: Vec<wire::Bill> =
                    self.paged(&key, "/bills", ("accountId", card.id.as_str()))?;
                out.push(self.compare(cycle, card, &txs, &bills)?);
            }
        }
        Ok(out)
    }

    fn compare(
        &self,
        cycle: BillingCycle,
        card: &wire::DiagnosisAccount,
        txs: &[wire::DiagnosisTransaction],
        bills: &[wire::Bill],
    ) -> Result<BillingCycleDiagnosis, SourceError> {
        let invalid = |_| SourceError::InvalidResponse;
        let last_closing = cycle.last_closing(self.today).map_err(invalid)?;
        let next_closing = cycle.bill_of(self.today).map_err(invalid)?.closing;
        let due_dates = bills
            .iter()
            .map(|b| Ok((b.id.as_str(), date_of(&b.due_date)?)))
            .collect::<Result<BTreeMap<_, _>, SourceError>>()?;

        let mut d = BillingCycleDiagnosis {
            bills: bills.len(),
            bills_on_due_day: due_dates
                .values()
                .filter(|due| due.day() == cycle.due_day())
                .count(),
            ..BillingCycleDiagnosis::default()
        };
        for due in due_dates.values() {
            increment(d.due_days.entry(due.day()).or_default());
        }
        let last_bill = bills
            .iter()
            .map(|b| Ok((date_of(&b.due_date)?, b.total_amount)))
            .collect::<Result<Vec<_>, SourceError>>()?
            .into_iter()
            .max_by_key(|(due, _)| *due)
            .map(|(_, total)| total);
        let mut future = Vec::new();
        let mut recent = Vec::new();
        for t in txs {
            let date = transaction_date(&t.date)?;
            let amount = t.amount_in_account_currency.unwrap_or(t.amount);
            let posted = t.status == "POSTED";
            if !posted && date > self.today {
                future.push(amount);
                if installments_of(t) > 1 {
                    increment(&mut d.future_with_installments);
                }
                increment(if date < next_closing {
                    &mut d.future_in_open_bill
                } else {
                    &mut d.future_in_later_bills
                });
                continue;
            }
            if date >= last_closing {
                recent.push(amount);
            }
            if !posted {
                increment(if date >= last_closing {
                    &mut d.pending_in_open_bill
                } else {
                    &mut d.pending_before_last_closing
                });
                continue;
            }
            // Um pagamento ou estorno não é compra.
            if amount <= Decimal::ZERO {
                continue;
            }
            let metadata = t.credit_card_metadata.as_ref();
            let Some(due) = metadata
                .and_then(|m| m.bill_id.as_deref())
                .and_then(|id| due_dates.get(id))
            else {
                increment(&mut d.without_known_bill);
                continue;
            };
            let expected = cycle.bill_of(date).map_err(invalid)?;
            let group = if date == cycle.last_closing(date).map_err(invalid)? {
                &mut d.on_closing_day
            } else if installments_of(t) > 1 {
                &mut d.installments
            } else {
                &mut d.single_purchases
            };
            group.add(month_of(*due).cmp(&month_of(expected.due)));
        }

        let open_bill = card
            .balance
            .checked_sub(sum(future)?)
            .ok_or(SourceError::InvalidResponse)?;
        let purchases = sum(recent.iter().copied().filter(|a| *a > Decimal::ZERO))?;
        d.purchases_ratio = ratio(Some(purchases), open_bill);
        for credit in recent.iter().filter(|a| **a < Decimal::ZERO) {
            increment(&mut d.credits);
            if bills.iter().any(|b| b.total_amount == credit.abs()) {
                increment(&mut d.credits_equal_to_a_bill);
            }
        }
        let net = sum(recent)?;
        d.purchases_minus_credits_ratio = ratio(Some(net), open_bill);
        d.last_bill_ratio = ratio(last_bill, open_bill);
        d.reconciled_ratio = ratio(last_bill.and_then(|b| b.checked_add(net)), open_bill);
        Ok(d)
    }
}

//! Diagnóstico da fatura do cartão (CB1): contagens e proporções em relação
//! ao `balance`, sem valores, ids nem nomes.

use ingestion::SourceError;
use rust_decimal::Decimal;

use super::{PluggySource, date_of, days_before, transaction_date, wire};

/// Janela do diagnóstico: a fatura fechada e a aberta inteiras.
pub(super) const DIAGNOSIS_WINDOW_DAYS: i64 = 90;
/// Casas das proporções: o bastante para escolher a fórmula, sem expor valores.
const RATIO_DECIMALS: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardDiagnosis {
    pub posted_with_bill: usize,
    pub posted_without_bill: usize,
    pub pending_up_to_today: usize,
    pub pending_future: usize,
    pub bills: usize,
    /// Soma das lançadas sem `billId` ÷ `balance`.
    pub posted_without_bill_ratio: Option<Decimal>,
    /// (`balance` − pendentes com data futura) ÷ `balance`.
    pub balance_minus_future_ratio: Option<Decimal>,
    /// (`creditLimit` − `availableCreditLimit`) ÷ `balance`.
    pub used_limit_ratio: Option<Decimal>,
    /// A fatura de vencimento mais recente ÷ `balance`.
    pub latest_bill_ratio: Option<Decimal>,
    pub latest_bill_due_after_today: Option<bool>,
}

pub(super) fn ratio(part: Option<Decimal>, balance: Decimal) -> Option<Decimal> {
    if balance.is_zero() {
        return None;
    }
    Some(part?.checked_div(balance)?.round_dp(RATIO_DECIMALS))
}

pub(super) fn sum(values: impl IntoIterator<Item = Decimal>) -> Result<Decimal, SourceError> {
    values.into_iter().try_fold(Decimal::ZERO, |acc, v| {
        acc.checked_add(v).ok_or(SourceError::InvalidResponse)
    })
}

impl PluggySource<'_> {
    pub(super) fn card_diagnosis(&self) -> Result<Vec<CardDiagnosis>, SourceError> {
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
                out.push(self.measure(card, &txs, &bills)?);
            }
        }
        Ok(out)
    }

    fn measure(
        &self,
        card: &wire::DiagnosisAccount,
        txs: &[wire::DiagnosisTransaction],
        bills: &[wire::Bill],
    ) -> Result<CardDiagnosis, SourceError> {
        let mut posted_with_bill = 0usize;
        let mut without_bill = Vec::new();
        let mut pending_up_to_today = 0usize;
        let mut future = Vec::new();
        for t in txs {
            let amount = t.amount_in_account_currency.unwrap_or(t.amount);
            let has_bill = t
                .credit_card_metadata
                .as_ref()
                .is_some_and(|m| m.bill_id.is_some());
            match (t.status.as_str(), has_bill) {
                ("POSTED", true) => posted_with_bill = posted_with_bill.saturating_add(1),
                ("POSTED", false) => without_bill.push(amount),
                (_, _) if transaction_date(&t.date)? > self.today => future.push(amount),
                _ => pending_up_to_today = pending_up_to_today.saturating_add(1),
            }
        }
        let latest = bills
            .iter()
            .map(|b| Ok((date_of(&b.due_date)?, b.total_amount)))
            .collect::<Result<Vec<_>, SourceError>>()?
            .into_iter()
            .max_by_key(|(due, _)| *due);
        let used_limit = card
            .credit_data
            .as_ref()
            .and_then(|c| c.credit_limit?.checked_sub(c.available_credit_limit?));
        let balance = card.balance;
        Ok(CardDiagnosis {
            posted_with_bill,
            posted_without_bill: without_bill.len(),
            pending_up_to_today,
            pending_future: future.len(),
            bills: bills.len(),
            posted_without_bill_ratio: ratio(Some(sum(without_bill)?), balance),
            balance_minus_future_ratio: ratio(balance.checked_sub(sum(future)?), balance),
            used_limit_ratio: ratio(used_limit, balance),
            latest_bill_ratio: ratio(latest.map(|(_, total)| total), balance),
            latest_bill_due_after_today: latest.map(|(due, _)| due > self.today),
        })
    }
}

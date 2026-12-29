//! Os depósitos de uma empresa pelo nome, para montar as receitas (SL1).

use time::Date;

use crate::inbound::TransactionImported;
use crate::money::Currency;
use crate::year_month::YearMonth;

/// Os depósitos com `name` na descrição ou no nome de quem pagou (CP3), do
/// mês de referência, por data: o mais recente antes do mês de `today` em que
/// o nome aparece; senão, o mês de `today`. O mês anterior vem antes porque,
/// no meio do mês, uma parte do salário pode ainda não ter chegado.
pub fn income_deposits(
    name: &str,
    transactions: &[TransactionImported],
    today: Date,
    currency: Currency,
) -> Vec<TransactionImported> {
    let name = name.trim().to_uppercase();
    if name.is_empty() {
        return Vec::new();
    }
    let current = YearMonth::of(today);
    let deposits: Vec<&TransactionImported> = transactions
        .iter()
        .filter(|t| {
            t.date <= today
                && t.amount.currency() == currency
                && t.amount.is_positive()
                && !t.is_internal_transfer
                && !t.is_cash_withdrawal
                && t.mentions(&name)
        })
        .collect();
    let month = deposits
        .iter()
        .map(|t| YearMonth::of(t.date))
        .filter(|m| *m < current)
        .max()
        .unwrap_or(current);
    let mut found: Vec<TransactionImported> = deposits
        .into_iter()
        .filter(|t| month.contains(t.date))
        .cloned()
        .collect();
    found.sort_by(|a, b| (a.date, &a.transaction_id).cmp(&(b.date, &b.transaction_id)));
    found
}

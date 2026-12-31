//! As reações do Daily Limit aos eventos de Ingestion. Cada uma altera um só
//! Aggregate e, num conflito de versão, relê e refaz o comando.

use daily_limit::{
    DailyLimit, DailyLimitError, DailyLimitRepository, RepositoryError, SpendingCategory,
    SpendingCategoryError, SpendingCategoryRepository,
};
use time::{Date, OffsetDateTime};

use crate::months::{current_daily_limit, spending_category_named};
use crate::translate::DailyLimitInbound;

/// Tentativas num conflito de versão antes de contar como falha técnica (E2).
pub(crate) const MAX_ATTEMPTS: usize = 5;

/// Por que um evento foi recusado. Sem dados financeiros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RefusalReason {
    /// Id ou moeda que o Daily Limit não aceita.
    Translation,
    DailyLimit(DailyLimitError),
    SpendingCategory(SpendingCategoryError),
    Goals(goals::GoalsError),
    Wealth(wealth::WealthError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Recusa por regra: registrada, não refeita.
    Refused(RefusalReason),
    /// Falha técnica: refeita na próxima entrega.
    Technical,
}

pub(crate) fn react_daily_limit(
    repo: &(impl DailyLimitRepository + ?Sized),
    input: &DailyLimitInbound,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    // O valor gasto não muda com a categoria (TC2).
    if matches!(input, DailyLimitInbound::CategoryChanged(_)) {
        return Ok(());
    }
    for _ in 0..MAX_ATTEMPTS {
        let mut dl = current_daily_limit(repo, today, now)?;
        apply_daily_limit(&mut dl, input.clone(), now)
            .map_err(|e| Failure::Refused(RefusalReason::DailyLimit(e)))?;
        match repo.save(&mut dl) {
            Ok(()) => return Ok(()),
            Err(RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

fn apply_daily_limit(
    dl: &mut DailyLimit,
    input: DailyLimitInbound,
    now: OffsetDateTime,
) -> Result<(), DailyLimitError> {
    match input {
        DailyLimitInbound::AccountBalance {
            account_id,
            kind,
            balance,
        } => dl.update_account_balance(account_id, kind, balance, now),
        DailyLimitInbound::CardBill { card_id, open_bill } => {
            dl.update_card_open_bill(card_id, open_bill, now)
        }
        DailyLimitInbound::CardBills { card_id, bills } => {
            dl.update_card_bills(card_id, bills, now)
        }
        DailyLimitInbound::Imported(tx) => dl.apply_transaction_imported(tx, now),
        DailyLimitInbound::Reclassified(tx) => dl.apply_transaction_reclassified(tx, now),
        DailyLimitInbound::DateCorrected(tx) => dl.apply_transaction_date_corrected(tx, now),
        DailyLimitInbound::CounterpartyIdentified(tx) => dl.apply_counterparty_identified(tx, now),
        DailyLimitInbound::CashExpense(cash) => dl.apply_cash_expense_recorded(cash, now),
        DailyLimitInbound::CategoryChanged(_) => Ok(()),
    }
}

pub(crate) fn react_spending_category(
    repo: &(impl SpendingCategoryRepository + ?Sized),
    input: &DailyLimitInbound,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let (name, counts) = match input {
        DailyLimitInbound::Imported(tx) => (
            &tx.category,
            !tx.is_internal_transfer && tx.amount.is_negative(),
        ),
        DailyLimitInbound::Reclassified(tx) => (
            &tx.category,
            !tx.is_internal_transfer && tx.amount.is_negative(),
        ),
        // Só muda o mês de um gasto que a categoria já conta.
        DailyLimitInbound::DateCorrected(tx) => (&tx.category, false),
        DailyLimitInbound::CashExpense(cash) => (&cash.category, true),
        // Dois Aggregates, um por gravação: sai da antiga e entra na nova. Se
        // a segunda falhar, o evento volta e as duas são refeitas (TC2).
        DailyLimitInbound::CategoryChanged(change) => {
            update_category(repo, &change.previous_category, false, input, today, now)?;
            return update_category(repo, &change.category, true, input, today, now);
        }
        // O nome não muda o gasto da categoria (CP4).
        DailyLimitInbound::AccountBalance { .. }
        | DailyLimitInbound::CardBill { .. }
        | DailyLimitInbound::CardBills { .. }
        | DailyLimitInbound::CounterpartyIdentified(_) => {
            return Ok(());
        }
    };
    update_category(repo, name, counts, input, today, now)
}

/// Aplica o evento à categoria `name`. Só um gasto a cria (E2): sem `create`,
/// uma categoria que não existe não muda nada.
fn update_category(
    repo: &(impl SpendingCategoryRepository + ?Sized),
    name: &str,
    create: bool,
    input: &DailyLimitInbound,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    if !create
        && repo
            .by_name(name)
            .map_err(|_| Failure::Technical)?
            .is_none()
    {
        return Ok(());
    }
    for _ in 0..MAX_ATTEMPTS {
        let mut category = spending_category_named(repo, name)?;
        apply_spending_category(&mut category, input.clone(), today, now)
            .map_err(|e| Failure::Refused(RefusalReason::SpendingCategory(e)))?;
        match repo.save(&mut category) {
            Ok(()) => return Ok(()),
            Err(RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

fn apply_spending_category(
    category: &mut SpendingCategory,
    input: DailyLimitInbound,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), SpendingCategoryError> {
    match input {
        DailyLimitInbound::Imported(tx) => category.apply_transaction_imported(tx, today, now),
        DailyLimitInbound::Reclassified(tx) => {
            category.apply_transaction_reclassified(tx, today, now)
        }
        DailyLimitInbound::DateCorrected(tx) => {
            category.apply_transaction_date_corrected(tx, today, now)
        }
        DailyLimitInbound::CashExpense(cash) => {
            category.apply_cash_expense_recorded(cash, today, now)
        }
        DailyLimitInbound::CategoryChanged(change) => {
            category.apply_category_changed(change, today, now)
        }
        DailyLimitInbound::AccountBalance { .. }
        | DailyLimitInbound::CardBill { .. }
        | DailyLimitInbound::CardBills { .. }
        | DailyLimitInbound::CounterpartyIdentified(_) => Ok(()),
    }
}

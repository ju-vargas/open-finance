//! Eventos de Ingestion na forma em que o Daily Limit os recebe
//! (Customer/Supplier). Ids e dinheiro são convertidos para os tipos do
//! Daily Limit: os mesmos nomes, mas conceitos de outro contexto.

use daily_limit::inbound::{
    CardPurchase, CashExpenseRecorded, CategoryChanged, CounterpartyIdentified, ExpenseRef,
    TransactionDateCorrected, TransactionImported, TransactionReclassified,
};
use ingestion::{ExpenseId, IngestionEvent};

/// Entrada do Daily Limit. Sem `Debug`: leva valores e descrições (C3).
#[derive(Clone)]
pub enum DailyLimitInbound {
    AccountBalance {
        account_id: daily_limit::AccountId,
        kind: daily_limit::AccountKind,
        balance: daily_limit::Money,
    },
    CardBill {
        card_id: daily_limit::CardId,
        open_bill: daily_limit::Money,
    },
    CardBills {
        card_id: daily_limit::CardId,
        bills: Vec<daily_limit::DatedBill>,
    },
    Imported(TransactionImported),
    Reclassified(TransactionReclassified),
    DateCorrected(TransactionDateCorrected),
    CounterpartyIdentified(CounterpartyIdentified),
    CashExpense(CashExpenseRecorded),
    CategoryChanged(CategoryChanged),
}

/// Id ou moeda que o Daily Limit não aceita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslationError;

type Result<T> = std::result::Result<T, TranslationError>;

/// `None`: evento que não interessa ao Daily Limit.
pub fn translate(event: &IngestionEvent) -> Result<Option<DailyLimitInbound>> {
    let inbound = match event {
        IngestionEvent::AccountBalanceUpdated {
            account_id,
            balance,
            kind,
            ..
        } => DailyLimitInbound::AccountBalance {
            account_id: id(daily_limit::AccountId::new(account_id.as_str()))?,
            kind: account_kind(*kind),
            balance: money(balance)?,
        },
        IngestionEvent::CardFetched {
            card_id, open_bill, ..
        } => DailyLimitInbound::CardBill {
            card_id: id(daily_limit::CardId::new(card_id.as_str()))?,
            open_bill: money(open_bill)?,
        },
        IngestionEvent::CardBillsUpdated { card_id, bills, .. } => DailyLimitInbound::CardBills {
            card_id: id(daily_limit::CardId::new(card_id.as_str()))?,
            bills: bills.iter().map(dated_bill).collect::<Result<_>>()?,
        },
        IngestionEvent::TransactionImported {
            transaction_id,
            date,
            amount,
            description,
            category,
            is_internal_transfer,
            is_cash_withdrawal,
            counterparty_name,
            card_id,
            was_future_installment,
            ..
        } => DailyLimitInbound::Imported(TransactionImported {
            transaction_id: id(daily_limit::TransactionId::new(transaction_id.as_str()))?,
            date: *date,
            amount: money(amount)?,
            description: description.clone(),
            category: category.clone(),
            is_internal_transfer: *is_internal_transfer,
            is_cash_withdrawal: *is_cash_withdrawal,
            counterparty_name: counterparty_name.as_ref().map(|n| n.as_str().to_owned()),
            card_purchase: card_id
                .as_ref()
                .map(|c| card_purchase(c, *was_future_installment))
                .transpose()?,
        }),
        IngestionEvent::CounterpartyIdentified {
            transaction_id,
            date,
            amount,
            description,
            category,
            counterparty_name,
            is_internal_transfer,
            is_cash_withdrawal,
            ..
        } => DailyLimitInbound::CounterpartyIdentified(CounterpartyIdentified {
            transaction_id: id(daily_limit::TransactionId::new(transaction_id.as_str()))?,
            date: *date,
            amount: money(amount)?,
            description: description.clone(),
            category: category.clone(),
            counterparty_name: counterparty_name.as_str().to_owned(),
            is_internal_transfer: *is_internal_transfer,
            is_cash_withdrawal: *is_cash_withdrawal,
        }),
        IngestionEvent::TransactionReclassified {
            transaction_id,
            date,
            amount,
            category,
            is_internal_transfer,
            is_cash_withdrawal,
            ..
        } => DailyLimitInbound::Reclassified(TransactionReclassified {
            transaction_id: id(daily_limit::TransactionId::new(transaction_id.as_str()))?,
            date: *date,
            amount: money(amount)?,
            category: category.clone(),
            is_internal_transfer: *is_internal_transfer,
            is_cash_withdrawal: *is_cash_withdrawal,
        }),
        IngestionEvent::TransactionDateCorrected {
            transaction_id,
            date,
            amount,
            category,
            is_internal_transfer,
            is_cash_withdrawal,
            card_id,
            ..
        } => DailyLimitInbound::DateCorrected(TransactionDateCorrected {
            transaction_id: id(daily_limit::TransactionId::new(transaction_id.as_str()))?,
            date: *date,
            amount: money(amount)?,
            category: category.clone(),
            is_internal_transfer: *is_internal_transfer,
            is_cash_withdrawal: *is_cash_withdrawal,
            card_id: card_id
                .as_ref()
                .map(|c| id(daily_limit::CardId::new(c.as_str())))
                .transpose()?,
        }),
        IngestionEvent::CashExpenseRecorded {
            cash_expense_id,
            date,
            amount,
            category,
            ..
        } => DailyLimitInbound::CashExpense(CashExpenseRecorded {
            cash_expense_id: id(daily_limit::CashExpenseId::new(cash_expense_id.as_str()))?,
            date: *date,
            amount: money(amount)?,
            category: category.clone(),
        }),
        IngestionEvent::CategoryChanged {
            expense_id,
            date,
            amount,
            previous_category,
            category,
            ..
        } => DailyLimitInbound::CategoryChanged(CategoryChanged {
            expense: expense_ref(expense_id)?,
            date: *date,
            amount: money(amount)?,
            previous_category: previous_category.clone(),
            category: category.clone(),
        }),
        IngestionEvent::InvestmentPositionUpdated { .. } => return Ok(None),
    };
    Ok(Some(inbound))
}

fn dated_bill(bill: &ingestion::DatedBill) -> Result<daily_limit::DatedBill> {
    Ok(daily_limit::DatedBill {
        due: bill.due,
        owed: money(&bill.owed)?,
        installments: money(&bill.installments)?,
        is_open: bill.is_open,
    })
}

fn card_purchase(card: &ingestion::CardId, was_future_installment: bool) -> Result<CardPurchase> {
    Ok(CardPurchase {
        card_id: id(daily_limit::CardId::new(card.as_str()))?,
        was_future_installment,
    })
}

fn expense_ref(expense: &ExpenseId) -> Result<ExpenseRef> {
    Ok(match expense {
        ExpenseId::Transaction(t) => {
            ExpenseRef::Transaction(id(daily_limit::TransactionId::new(t.as_str()))?)
        }
        ExpenseId::CashExpense(c) => {
            ExpenseRef::CashExpense(id(daily_limit::CashExpenseId::new(c.as_str()))?)
        }
    })
}

/// Uma transação já importada, lida do Ingestion na forma do evento de
/// importação (IR2). `None`: id ou moeda que o Daily Limit não aceita.
pub(crate) fn imported_transaction(t: &ingestion::Transaction) -> Option<TransactionImported> {
    Some(TransactionImported {
        transaction_id: daily_limit::TransactionId::new(t.transaction_id().as_str()).ok()?,
        date: t.date(),
        amount: money(&t.amount()).ok()?,
        description: t.description().to_owned(),
        category: t.category().to_owned(),
        is_internal_transfer: t.is_internal_transfer(),
        is_cash_withdrawal: t.is_cash_withdrawal(),
        counterparty_name: t.counterparty_name().map(|n| n.as_str().to_owned()),
        // Só serve para achar receitas (IR2).
        card_purchase: None,
    })
}

fn id<T, E>(result: std::result::Result<T, E>) -> Result<T> {
    result.map_err(|_| TranslationError)
}

fn money(m: &ingestion::Money) -> Result<daily_limit::Money> {
    daily_limit::Money::new(m.amount(), m.currency().as_str()).map_err(|_| TranslationError)
}

fn account_kind(kind: ingestion::AccountKind) -> daily_limit::AccountKind {
    match kind {
        ingestion::AccountKind::Checking => daily_limit::AccountKind::Checking,
        ingestion::AccountKind::Savings => daily_limit::AccountKind::Savings,
        ingestion::AccountKind::Investment => daily_limit::AccountKind::Investment,
        ingestion::AccountKind::Other => daily_limit::AccountKind::Other,
    }
}

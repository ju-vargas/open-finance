#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects
)]

use ingestion::{AccountId, CardId, Money, NewTransaction, TransactionId, TransactionSource};
use rust_decimal::Decimal;
use time::{Date, OffsetDateTime, macros::datetime};

pub const NOW: OffsetDateTime = datetime!(2026-12-17 10:00 UTC);

pub fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

pub fn account(id: &str) -> TransactionSource {
    TransactionSource::Account(AccountId::new(id).unwrap())
}

pub fn card(id: &str) -> TransactionSource {
    TransactionSource::Card(CardId::new(id).unwrap())
}

pub fn tx_id(id: &str) -> TransactionId {
    TransactionId::new(id).unwrap()
}

pub fn new_tx(
    id: &str,
    source: TransactionSource,
    date: Date,
    amount: Decimal,
    description: &str,
) -> NewTransaction {
    NewTransaction {
        transaction_id: tx_id(id),
        source,
        date,
        amount: brl(amount),
        description: description.into(),
        category: "Mercado".into(),
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

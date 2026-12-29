#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects
)]

use daily_limit::{
    AccountId, AccountKind, DailyLimit, DailyLimitId, Money, TransactionId, YearMonth,
    inbound::TransactionImported,
};
use rust_decimal::Decimal;
use time::{Date, OffsetDateTime, macros::datetime};

pub const NOW: OffsetDateTime = datetime!(2026-12-17 10:00 UTC);

pub fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

pub fn december() -> YearMonth {
    YearMonth::new(2026, time::Month::December)
}

pub fn account() -> AccountId {
    AccountId::new("conta-corrente").unwrap()
}

pub fn tx_id(id: &str) -> TransactionId {
    TransactionId::new(id).unwrap()
}

/// DailyLimit de dezembro/2026, hoje = 17, com `balance` na conta corrente.
/// 17..=31 são 15 dias restantes.
pub fn daily_limit_with_balance(today: Date, balance: Decimal) -> DailyLimit {
    let mut daily_limit = DailyLimit::start(
        DailyLimitId::for_month(december()),
        december(),
        today,
        "BRL",
        NOW,
    )
    .unwrap();
    daily_limit
        .update_account_balance(account(), AccountKind::Checking, brl(balance), NOW)
        .unwrap();
    daily_limit.take_events();
    daily_limit
}

pub fn spend(id: &str, date: Date, amount: Decimal) -> TransactionImported {
    TransactionImported {
        transaction_id: tx_id(id),
        date,
        amount: brl(-amount),
        description: format!("COMPRA {id}"),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: None,
        card_purchase: None,
    }
}

pub fn income(id: &str, date: Date, amount: Decimal, description: &str) -> TransactionImported {
    TransactionImported {
        transaction_id: tx_id(id),
        date,
        amount: brl(amount),
        description: description.into(),
        category: "Renda".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: None,
        card_purchase: None,
    }
}

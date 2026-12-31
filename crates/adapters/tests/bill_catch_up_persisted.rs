//! Pagamento já importado quando a conta é cadastrada, no banco local
//! (PB1–PB4): o pagamento ligado e o cursor do `GoalsCatchUp` sobrevivem à
//! reabertura, e a saída mais antiga do mês é a ligada.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use adapters::SqliteStore;
use app::{App, Clock, Consumer, DeliveryStore, FixedBillInput};
use common::*;
use ingestion::{
    AccountKind, OpenFinanceSource, SourceAccount, SourceError, SourceSnapshot, SourceTransaction,
};
use rust_decimal_macros::dec;
use time::macros::date;
use time::{Date, OffsetDateTime};

fn sql(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn app_on(store: Arc<SqliteStore>) -> App<FixedClock> {
    App::with_storage(store, Arc::new(FakeKeychain::default()), FixedClock)
}

/// Duas saídas da luz em dezembro, a do dia 12 depois da do dia 16 na lista.
struct Electricity;

fn tx(id: &str, date: Date, description: &str) -> SourceTransaction {
    SourceTransaction {
        id: id.into(),
        account_id: Some("a".into()),
        card_id: None,
        date,
        amount: dec!(-142.86),
        currency: "BRL".into(),
        description: description.into(),
        category: Some("Contas".into()),
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

impl OpenFinanceSource for Electricity {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(SourceSnapshot {
            accounts: vec![SourceAccount {
                id: "a".into(),
                name: "Conta".into(),
                kind: AccountKind::Checking,
                balance: dec!(1500),
                currency: "BRL".into(),
            }],
            cards: vec![],
            transactions: vec![
                tx("tarde", date!(2026 - 12 - 16), "LUZ ENEL 2"),
                tx("cedo", date!(2026 - 12 - 12), "LUZ ENEL 1"),
            ],
            positions: Some(vec![]),
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
        })
    }
}

#[test]
fn the_caught_up_payment_survives_reopening_and_is_the_earliest() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(Arc::new(open(&path)));
        app.sync_open_finance(&Electricity).unwrap();
        app.register_fixed_bill(
            "luz",
            FixedBillInput {
                description: "Luz",
                amount: dec!(500),
                due_day: 1,
                match_keyword: Some("ENEL"),
            },
        )
        .unwrap();
        assert!(app.refusals().is_empty());
    }
    let state: String = sql(&path)
        .query_row("SELECT state FROM fixed_bills WHERE id = 'luz'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(state.contains("\"cedo\""), "{state}");
    assert!(!state.contains("\"tarde\""), "{state}");

    let store = Arc::new(open(&path));
    assert!(store.cursor(Consumer::GoalsCatchUp).unwrap() > 0);
    let app = app_on(store);
    assert!(app.fixed_bills().unwrap()[0].paid_this_month);
    assert_eq!(app.dispatch().delivered, 0, "nada é entregue de novo");
}

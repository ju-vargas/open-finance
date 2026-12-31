//! Sugestões de contas fixas no banco local (SG8): o descarte persiste, é
//! idempotente, aguenta chamadas simultâneas e chega com a migração do
//! formato 5. Listar sugestões não grava nada no Goals.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use adapters::SqliteStore;
use app::{App, Clock, Consumer, DeliveryStore, DismissedSuggestions};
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

fn count(path: &std::path::Path, query: &str) -> i64 {
    sql(path).query_row(query, [], |r| r.get(0)).unwrap()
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

/// A mesma conta de luz em outubro, novembro e dezembro.
struct Electricity;

impl OpenFinanceSource for Electricity {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        let dates = [
            date!(2026 - 10 - 15),
            date!(2026 - 11 - 16),
            date!(2026 - 12 - 15),
        ];
        Ok(SourceSnapshot {
            accounts: vec![SourceAccount {
                id: "a".into(),
                name: "Conta".into(),
                kind: AccountKind::Checking,
                balance: dec!(1000),
                currency: "BRL".into(),
            }],
            cards: vec![],
            transactions: dates
                .iter()
                .enumerate()
                .map(|(i, d)| SourceTransaction {
                    id: format!("t{i}"),
                    account_id: Some("a".into()),
                    card_id: None,
                    date: *d,
                    amount: dec!(-142.86),
                    currency: "BRL".into(),
                    description: format!("LUZ ENEL {i}"),
                    category: Some("Contas".into()),
                    counterparty_is_self: None,
                    counterparty_name: None,
                })
                .collect(),
            positions: Some(vec![]),
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
        })
    }
}

#[test]
fn a_dismissed_suggestion_stays_dismissed_after_reopening() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(Arc::new(open(&path)));
        app.sync_open_finance(&Electricity).unwrap();
        assert_eq!(app.fixed_bill_suggestions().unwrap().len(), 1);
        app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
        app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
    }
    let app = app_on(Arc::new(open(&path)));
    assert!(app.fixed_bill_suggestions().unwrap().is_empty());
    drop(app);
    assert_eq!(
        count(&path, "SELECT count(*) FROM dismissed_bill_suggestions"),
        1
    );
}

#[test]
fn listing_suggestions_writes_nothing_to_goals() {
    let (_dir, path) = temp_db();
    {
        let store = Arc::new(open(&path));
        let app = app_on(store.clone());
        app.sync_open_finance(&Electricity).unwrap();
        let cursor = store.cursor(Consumer::DailyLimitFromGoals).unwrap();
        assert_eq!(app.fixed_bill_suggestions().unwrap().len(), 1);
        assert_eq!(store.cursor(Consumer::DailyLimitFromGoals).unwrap(), cursor);
    }
    assert_eq!(count(&path, "SELECT count(*) FROM fixed_bills"), 0);
    assert_eq!(
        count(&path, "SELECT count(*) FROM outbox WHERE context = 'goals'"),
        0
    );
}

#[test]
fn two_simultaneous_dismissals_keep_one_row() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    let barrier = Arc::new(Barrier::new(2));
    let results: Vec<_> = (0..2)
        .map(|_| {
            let (store, barrier) = (store.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                store.dismiss_suggestion("LUZ ENEL")
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert!(results.iter().all(Result::is_ok));
    assert_eq!(
        store
            .dismissed_suggestions()
            .unwrap()
            .into_iter()
            .collect::<Vec<_>>(),
        ["LUZ ENEL"]
    );
}

#[test]
fn a_format_5_database_gets_the_dismissals_table_and_keeps_its_data() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(Arc::new(open(&path)));
        app.sync_open_finance(&Electricity).unwrap();
    }
    sql(&path)
        .execute_batch(
            "DROP TABLE dismissed_bill_suggestions; DROP TABLE avatars; DROP TABLE savings_groups; DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 5;",
        )
        .unwrap();
    let app = app_on(Arc::new(open(&path)));
    assert_eq!(app.fixed_bill_suggestions().unwrap().len(), 1);
    app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
    assert!(app.fixed_bill_suggestions().unwrap().is_empty());
    drop(app);
    assert_eq!(count(&path, "PRAGMA user_version"), 21);
}

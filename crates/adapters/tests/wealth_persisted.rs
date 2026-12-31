//! O Wealth no banco local: formato 9, concorrência otimista, a outbox na
//! mesma transação, o formato da linha e o consumidor novo (WL1–WL8).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use app::{App, Clock, Consumer, DeliveryStore, EventLog, Refusal, RefusalReason};
use common::*;
use ingestion::{
    InvestmentPosition, InvestmentPositionId, InvestmentPositionRepository, OpenFinanceSource,
    SourceError, SourcePosition, SourceSnapshot, TransactionRepository,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::datetime;
use time::{Date, OffsetDateTime};
use wealth::{
    Money, PositionReading, RepositoryError, Wealth, WealthError, WealthId, WealthRepository,
};

const AT: OffsetDateTime = datetime!(2026-12-21 12:00 UTC);

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        AT
    }
}

fn app_on(path: &std::path::Path) -> App<FixedClock> {
    App::with_storage(
        Arc::new(open(path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    )
}

fn sql(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn outbox_rows(path: &std::path::Path, context: &str) -> i64 {
    sql(path)
        .query_row(
            "SELECT count(*) FROM outbox WHERE context = ?1",
            [context],
            |r| r.get(0),
        )
        .unwrap()
}

fn reading(id: &str, value: Decimal) -> PositionReading {
    PositionReading {
        investment_position_id: wealth::InvestmentPositionId::new(id).unwrap(),
        asset_name: format!("Ativo {id}"),
        ticker: String::new(),
        value: Money::new(value, "BRL").unwrap(),
        asset_class: None,
    }
}

fn sample() -> Wealth {
    let mut w = Wealth::seeded(WealthId::single(), vec![reading("a", dec!(100.5))], AT);
    w.apply_position_updated(reading("b", dec!(20)), AT, AT)
        .unwrap();
    w
}

#[test]
fn the_wealth_is_saved_read_back_and_versioned() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut w = sample();
    WealthRepository::add(&store, &mut w).unwrap();
    assert_eq!(w.version(), 1);
    assert_eq!(
        WealthRepository::add(&store, &mut sample()),
        Err(RepositoryError::AlreadyExists)
    );

    let mut first = WealthRepository::by_id(&store, &WealthId::single())
        .unwrap()
        .unwrap();
    let mut stale = WealthRepository::by_id(&store, &WealthId::single())
        .unwrap()
        .unwrap();
    first
        .apply_position_updated(reading("c", dec!(1)), AT, AT)
        .unwrap();
    WealthRepository::save(&store, &mut first).unwrap();
    assert_eq!(first.version(), 2);
    stale
        .apply_position_updated(reading("d", dec!(2)), AT, AT)
        .unwrap();
    assert_eq!(
        WealthRepository::save(&store, &mut stale),
        Err(RepositoryError::Conflict)
    );
    drop(store);

    let read = WealthRepository::by_id(&open(&path), &WealthId::single())
        .unwrap()
        .unwrap();
    assert_eq!(read.version(), 2);
    assert_eq!(read.snapshot(), first.snapshot());
    assert_eq!(read.total().amount(), dec!(121.5));
}

#[test]
fn saving_a_wealth_never_added_is_not_found() {
    let (_dir, path) = temp_db();
    assert_eq!(
        WealthRepository::save(&open(&path), &mut sample()),
        Err(RepositoryError::NotFound)
    );
}

#[test]
fn the_events_go_to_the_queue_with_the_wealth_and_not_on_a_conflict() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut w = sample();
    WealthRepository::add(&store, &mut w).unwrap();
    // A criação e a posição b: dois WealthConsolidated.
    assert!(w.take_events().is_empty());
    let mut stale = WealthRepository::by_id(&store, &WealthId::single())
        .unwrap()
        .unwrap();
    w.apply_position_updated(reading("c", dec!(1)), AT, AT)
        .unwrap();
    WealthRepository::save(&store, &mut w).unwrap();
    stale
        .apply_position_updated(reading("d", dec!(1)), AT, AT)
        .unwrap();
    assert!(WealthRepository::save(&store, &mut stale).is_err());
    drop(store);
    assert_eq!(outbox_rows(&path, "wealth"), 3);
}

#[test]
fn two_simultaneous_creations_keep_a_single_wealth() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let store = store.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut w = sample();
                barrier.wait();
                WealthRepository::add(&*store, &mut w)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
    drop(store);
    assert_eq!(outbox_rows(&path, "wealth"), 2);
}

#[test]
fn a_row_whose_total_is_not_the_sum_is_not_read() {
    let (_dir, path) = temp_db();
    WealthRepository::add(&open(&path), &mut sample()).unwrap();
    sql(&path)
        .execute(
            "UPDATE wealth SET state = replace(state, '\"total\":{\"amount\":\"120.5\"', '\"total\":{\"amount\":\"999\"')",
            [],
        )
        .unwrap();
    assert_eq!(
        WealthRepository::by_id(&open(&path), &WealthId::single()).unwrap_err(),
        RepositoryError::Unavailable
    );
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn wealth_row_format() {
    assert_eq!(
        serde_json::to_string(&sample().snapshot()).unwrap(),
        "{\"id\":\"wealth\",\"positions\":[\
{\"investment_position_id\":\"a\",\"asset_name\":\"Ativo a\",\"ticker\":\"\",\"value\":{\"amount\":\"100.5\",\"currency\":\"BRL\"}},\
{\"investment_position_id\":\"b\",\"asset_name\":\"Ativo b\",\"ticker\":\"\",\"value\":{\"amount\":\"20\",\"currency\":\"BRL\"},\"occurred_on\":\"2026-12-21 12:00:00.0 +00:00:00\"}\
],\"total\":{\"amount\":\"120.5\",\"currency\":\"BRL\"}}",
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

#[test]
fn wealth_event_format() {
    let mut w = Wealth::seeded(WealthId::single(), Vec::new(), AT);
    assert_eq!(
        serde_json::to_string(&w.take_events()[0]).unwrap(),
        "{\"WealthConsolidated\":{\"wealth_id\":\"wealth\",\"occurred_on\":\"2026-12-21 12:00:00.0 +00:00:00\",\"total\":{\"amount\":\"0\",\"currency\":\"BRL\"}}}"
    );
}

#[test]
fn a_database_in_format_8_gains_the_wealth_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    sql(&path)
        .execute_batch("DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 8;")
        .unwrap();
    let store = open(&path);
    WealthRepository::add(&store, &mut sample()).unwrap();
    drop(store);
    let version: i64 = sql(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn the_wealth_cursor_and_its_refusals_survive_a_reopen() {
    let (_dir, path) = temp_db();
    let refusal = Refusal {
        consumer: Consumer::Wealth,
        sequence: 7,
        reason: RefusalReason::Wealth(WealthError::CurrencyMismatch),
    };
    {
        let store = open(&path);
        store.advance(Consumer::Wealth, 12).unwrap();
        store.record_refusal(&refusal).unwrap();
    }
    let store = open(&path);
    assert_eq!(store.cursor(Consumer::Wealth).unwrap(), 12);
    assert_eq!(store.refusals().unwrap(), vec![refusal]);
}

#[test]
fn the_last_sequence_is_the_newest_ingestion_event() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    assert_eq!(store.last_sequence().unwrap(), 0);
    for (i, id) in ["t1", "t2", "t3"].into_iter().enumerate() {
        let mut tx = transaction(id, TODAY, dec!(-1), &format!("LOJA {i}"));
        TransactionRepository::add(&store, &mut tx).unwrap();
    }
    // Um evento de outra origem depois não conta.
    WealthRepository::add(&store, &mut sample()).unwrap();
    let all = store.read_after(0, 100).unwrap();
    assert_eq!(store.last_sequence().unwrap(), all.last().unwrap().0);
}

#[test]
fn ingestion_events_wait_for_the_wealth_consumer() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        let mut tx = transaction("t1", TODAY, dec!(-1), "LOJA");
        TransactionRepository::add(&store, &mut tx).unwrap();
        for consumer in [
            Consumer::DailyLimit,
            Consumer::SpendingCategory,
            Consumer::Goals,
        ] {
            store.advance(consumer, 1_000).unwrap();
        }
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
        assert_eq!(store.read_after(0, 10).unwrap().len(), 1);
        store.advance(Consumer::Wealth, 1_000).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "ingestion"), 0);
}

#[test]
fn wealth_events_leave_the_queue_after_30_days() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        WealthRepository::add(&store, &mut sample()).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "wealth"), 2);
    {
        let store = open(&path);
        let later = OffsetDateTime::now_utc() + time::Duration::days(31);
        DeliveryStore::prune(&store, later).unwrap();
    }
    assert_eq!(outbox_rows(&path, "wealth"), 0);
}

// ---------- pela fachada ----------

struct WithPositions(Vec<(&'static str, Decimal)>);

impl OpenFinanceSource for WithPositions {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(SourceSnapshot {
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
            accounts: vec![],
            cards: vec![],
            transactions: vec![],
            positions: Some(
                self.0
                    .iter()
                    .map(|(id, value)| SourcePosition {
                        id: (*id).into(),
                        asset_name: format!("Ativo {id}"),
                        ticker: None,
                        quantity: dec!(1),
                        value: *value,
                        applied: None,
                        asset_class: None,
                        currency: "BRL".into(),
                    })
                    .collect(),
            ),
        })
    }
}

#[test]
fn the_wealth_follows_the_sync_and_persists_through_the_app() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.sync_open_finance(&WithPositions(vec![("p1", dec!(10)), ("p2", dec!(5.25))]))
            .unwrap();
        assert_eq!(app.wealth().unwrap().total, "15.25");
    }
    assert_eq!(outbox_rows(&path, "ingestion"), 0, "o Wealth já leu tudo");
    let app = app_on(&path);
    let view = app.wealth().unwrap();
    assert_eq!(view.total, "15.25");
    assert_eq!(view.positions.len(), 2);
    assert!(app.refusals().is_empty());
}

#[test]
fn an_existing_database_creates_the_wealth_from_its_positions() {
    let (_dir, path) = temp_db();
    {
        // Um banco de antes do Wealth: as posições existem, e a fila do
        // Ingestion já foi entregue e limpa.
        let store = open(&path);
        for (id, value) in [("p1", dec!(300)), ("p2", dec!(0)), ("p3", dec!(45.5))] {
            let mut p = InvestmentPosition::fetched(
                InvestmentPositionId::new(id).unwrap(),
                "CDB",
                "",
                dec!(1),
                ing_brl(value),
                AT,
            )
            .unwrap();
            InvestmentPositionRepository::add(&store, &mut p).unwrap();
        }
        let last = store.last_sequence().unwrap();
        for consumer in [
            Consumer::DailyLimit,
            Consumer::SpendingCategory,
            Consumer::Goals,
        ] {
            store.advance(consumer, last).unwrap();
        }
        sql_delete_ingestion_queue(&store);
    }
    let app = app_on(&path);
    let view = app.wealth().unwrap();
    assert_eq!(view.total, "345.50");
    assert_eq!(view.positions.len(), 2);
}

/// Como a limpeza faria se todos já tivessem recebido.
fn sql_delete_ingestion_queue(store: &adapters::SqliteStore) {
    let last = store.last_sequence().unwrap();
    store.advance(Consumer::Wealth, last).unwrap();
    DeliveryStore::prune(store, OffsetDateTime::now_utc()).unwrap();
    store.advance(Consumer::Wealth, 0).unwrap();
    assert!(store.read_after(0, 10).unwrap().is_empty());
}

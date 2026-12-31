//! O Avatar no banco local: formato 7, concorrência otimista, formato da linha
//! e a fila do Daily Limit esperando o Avatar (AV4, AV5, AV10).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use app::{App, AvatarState, Clock, Consumer, DailyLimitEventLog, DeliveryStore};
use avatar::{Avatar, AvatarId, AvatarRepository, FixedBillId, RepositoryError, YearMonth};
use common::*;
use daily_limit::DailyLimitRepository;
use ingestion::{OpenFinanceSource, SourceAccount, SourceError, SourceSnapshot, SourceTransaction};
use rust_decimal_macros::dec;
use time::{Date, Month, OffsetDateTime};

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn app_on(path: &std::path::Path) -> App<FixedClock> {
    App::with_storage(
        Arc::new(open(path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    )
}

/// Saldo de 3000 e um gasto de 900 hoje: passa do limite do dia.
struct Overspent;

impl OpenFinanceSource for Overspent {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(SourceSnapshot {
            accounts: vec![SourceAccount {
                id: "c".into(),
                name: "Conta".into(),
                kind: ingestion::AccountKind::Checking,
                balance: dec!(3000),
                currency: "BRL".into(),
            }],
            cards: vec![],
            transactions: vec![SourceTransaction {
                id: "p".into(),
                account_id: Some("c".into()),
                card_id: None,
                date: TODAY,
                amount: dec!(-900),
                currency: "BRL".into(),
                description: "PADARIA".into(),
                category: Some("Mercado".into()),
                counterparty_is_self: None,
                counterparty_name: None,
            }],
            positions: Some(vec![]),
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
        })
    }
}

fn outbox_rows(path: &std::path::Path, context: &str) -> i64 {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn.query_row(
        "SELECT count(*) FROM outbox WHERE context = ?1",
        [context],
        |r| r.get(0),
    )
    .unwrap()
}

fn sample() -> Avatar {
    let mut a = Avatar::start(AvatarId::single(), TODAY);
    a.record_daily_limit(TODAY, false, TODAY);
    a.fixed_bill_overdue(
        FixedBillId::new("aluguel").unwrap(),
        YearMonth::new(2026, Month::December),
        TODAY,
    );
    a
}

#[test]
fn the_avatar_is_saved_read_back_and_versioned() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut a = sample();
    AvatarRepository::add(&store, &mut a).unwrap();
    assert_eq!(a.version(), 1);
    assert_eq!(
        AvatarRepository::add(&store, &mut sample()),
        Err(RepositoryError::AlreadyExists)
    );

    let mut first = AvatarRepository::by_id(&store, &AvatarId::single())
        .unwrap()
        .unwrap();
    let mut stale = AvatarRepository::by_id(&store, &AvatarId::single())
        .unwrap()
        .unwrap();
    first.record_daily_limit(TODAY, true, TODAY);
    AvatarRepository::save(&store, &mut first).unwrap();
    assert_eq!(first.version(), 2);
    stale.record_daily_limit(TODAY, false, TODAY);
    assert_eq!(
        AvatarRepository::save(&store, &mut stale),
        Err(RepositoryError::Conflict)
    );
    drop(store);

    let read = AvatarRepository::by_id(&open(&path), &AvatarId::single())
        .unwrap()
        .unwrap();
    assert_eq!(read.version(), 2);
    assert_eq!(read.snapshot(), first.snapshot());
    assert_eq!(read.state(), AvatarState::Atencao);
}

#[test]
fn saving_the_avatar_writes_nothing_to_the_queue() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut a = sample();
    AvatarRepository::add(&store, &mut a).unwrap();
    a.record_daily_limit(TODAY, true, TODAY);
    AvatarRepository::save(&store, &mut a).unwrap();
    drop(store);
    assert_eq!(outbox_rows(&path, "avatar"), 0);
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn avatar_row_format() {
    assert_eq!(
        serde_json::to_string(&sample().snapshot()).unwrap(),
        "{\"id\":\"avatar\",\"day\":\"2026-12-17\",\"daily_limit_met\":false,\"overdue_fixed_bills\":[\"aluguel\"],\"missed_contributions\":[]}",
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

#[test]
fn a_database_in_format_6_gains_the_avatars_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch(
            "DROP TABLE avatars; DROP TABLE savings_groups; DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 6;",
        )
        .unwrap();
    }
    let store = open(&path);
    AvatarRepository::add(&store, &mut sample()).unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn daily_limit_events_wait_for_the_avatar_and_then_leave() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut dl = daily_limit(TODAY);
    DailyLimitRepository::add(&store, &mut dl).unwrap();
    let queued = store.read_daily_limit_after(0, 100).unwrap();
    assert!(!queued.is_empty());
    let last = queued.last().unwrap().0;

    // Um mês depois, sem o Avatar ter lido: os eventos ficam (AV4).
    let later = OffsetDateTime::now_utc() + time::Duration::days(31);
    DeliveryStore::prune(&store, later).unwrap();
    assert_eq!(
        store.read_daily_limit_after(0, 100).unwrap().len(),
        queued.len()
    );

    store.advance(Consumer::AvatarFromDailyLimit, last).unwrap();
    DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    assert!(store.read_daily_limit_after(0, 100).unwrap().is_empty());
}

#[test]
fn the_avatar_cursors_survive_a_reopen() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        store.advance(Consumer::AvatarFromDailyLimit, 4).unwrap();
        store.advance(Consumer::AvatarFromGoals, 9).unwrap();
    }
    let store = open(&path);
    assert_eq!(store.cursor(Consumer::AvatarFromDailyLimit).unwrap(), 4);
    assert_eq!(store.cursor(Consumer::AvatarFromGoals).unwrap(), 9);
}

#[test]
fn an_overspent_day_shows_and_persists_through_the_app() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.sync_open_finance(&Overspent).unwrap();
        let v = app.avatar().unwrap();
        assert_eq!(v.state, AvatarState::Atencao);
        assert!(!v.daily_limit_met);
    }
    assert_eq!(outbox_rows(&path, "daily_limit"), 0, "o Avatar já leu tudo");
    let app = app_on(&path);
    assert_eq!(app.avatar().unwrap().state, AvatarState::Atencao);
    assert!(app.refusals().is_empty());
}

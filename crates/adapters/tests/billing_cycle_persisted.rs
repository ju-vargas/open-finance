//! As datas e as faturas do cartão no banco local (BC7, BC11).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::{DailyLimit, DailyLimitId, DailyLimitRepository, YearMonth};
use ingestion::{BillingCycle, Card, CardId, CardRepository, IngestionEvent, update_card_bills};
use rust_decimal_macros::dec;

fn raw(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn id() -> CardId {
    CardId::new("nu").unwrap()
}

fn card() -> Card {
    Card::fetched(id(), "Nu", ing_brl(dec!(400)), NOW).unwrap()
}

#[test]
fn the_dates_survive_reopening_the_database() {
    let (_dir, path) = temp_db();
    let mut card = card();
    {
        let store = open(&path);
        CardRepository::add(&store, &mut card).unwrap();
        card.set_billing_cycle(BillingCycle::new(4, 10).unwrap());
        CardRepository::save(&store, &mut card).unwrap();
    }
    let read = open(&path).card_by_id(&id()).unwrap().unwrap();
    assert_eq!(read.billing_cycle(), card.billing_cycle());
    let json = serde_json::to_string(&read.snapshot()).unwrap();
    assert!(
        json.ends_with(r#""billing_cycle":{"closing_day":4,"due_day":10}}"#),
        "{json}"
    );
}

#[test]
fn a_format_16_database_opens_and_its_row_stays_the_same() {
    let (_dir, path) = temp_db();
    CardRepository::add(&open(&path), &mut card()).unwrap();
    raw(&path)
        .execute_batch("DROP TABLE bill_ceilings; PRAGMA user_version = 16;")
        .unwrap();
    let store = open(&path);
    let read = store.card_by_id(&id()).unwrap().unwrap();
    assert_eq!(read.billing_cycle(), None);
    let json = serde_json::to_string(&read.snapshot()).unwrap();
    assert!(!json.contains("billing_cycle"), "{json}");
    drop(store);
    let version: i64 = raw(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn the_published_bills_survive_in_the_card_and_in_the_outbox() {
    let (_dir, path) = temp_db();
    let mut card = card();
    card.set_billing_cycle(BillingCycle::new(4, 10).unwrap());
    CardRepository::add(&open(&path), &mut card).unwrap();
    update_card_bills(&open(&path), TODAY, NOW).unwrap();
    let store = open(&path);
    let bills = store
        .card_by_id(&id())
        .unwrap()
        .unwrap()
        .snapshot()
        .dated_bills;
    assert_eq!(bills.len(), 1);
    drop(store);
    let payload: String = raw(&path)
        .query_row(
            "SELECT payload FROM outbox ORDER BY rowid DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(matches!(
        serde_json::from_str(&payload).unwrap(),
        IngestionEvent::CardBillsUpdated { bills: b, .. } if b == bills
    ));
}

#[test]
fn the_limit_with_dated_bills_survives_and_an_old_one_stays_the_same() {
    let (_dir, path) = temp_db();
    let month = YearMonth::of(TODAY);
    let mut dl =
        DailyLimit::start(DailyLimitId::for_month(month), month, TODAY, "BRL", NOW).unwrap();
    let store = open(&path);
    DailyLimitRepository::add(&store, &mut dl).unwrap();
    let json = serde_json::to_string(&dl.snapshot()).unwrap();
    assert!(
        !json.contains("card_bills") && !json.contains("month_base"),
        "{json}"
    );
    let money = |v| daily_limit::Money::new(v, "BRL").unwrap();
    let card = daily_limit::CardId::new("nu").unwrap();
    dl.update_card_open_bill(card.clone(), money(dec!(400)), NOW)
        .unwrap();
    let bill = daily_limit::DatedBill {
        due: time::macros::date!(2027 - 01 - 10),
        owed: money(dec!(400)),
        installments: money(dec!(10)),
        is_open: true,
    };
    dl.update_card_bills(card, vec![bill], NOW).unwrap();
    DailyLimitRepository::save(&store, &mut dl).unwrap();
    drop(store);
    let read = open(&path).by_month(month).unwrap().unwrap();
    assert_eq!(read.snapshot(), dl.snapshot());
    assert_eq!(read.days(), dl.days());
}

#[test]
fn the_bill_ceiling_survives_with_its_version_and_events() {
    use daily_limit::{BillCeiling, BillCeilingRepository, RepositoryError};
    let (_dir, path) = temp_db();
    let money = |v| daily_limit::Money::new(v, "BRL").unwrap();
    let card = daily_limit::CardId::new("nu").unwrap();
    let closing = time::macros::date!(2027 - 01 - 04);
    let new = || {
        BillCeiling::open(
            card.clone(),
            closing,
            TODAY,
            money(dec!(400)),
            money(dec!(600)),
            NOW,
        )
        .unwrap()
    };
    let mut ceiling = new();
    BillCeilingRepository::add(&open(&path), &mut ceiling).unwrap();
    assert_eq!(
        BillCeilingRepository::add(&open(&path), &mut new()),
        Err(RepositoryError::AlreadyExists)
    );
    let mut stale = open(&path).by_bill(&card, closing).unwrap().unwrap();
    ceiling.set_amount(money(dec!(700)), NOW).unwrap();
    BillCeilingRepository::save(&open(&path), &mut ceiling).unwrap();
    assert_eq!(
        BillCeilingRepository::save(&open(&path), &mut stale),
        Err(RepositoryError::Conflict)
    );
    let read = open(&path).by_bill(&card, closing).unwrap().unwrap();
    assert_eq!(read.snapshot(), ceiling.snapshot());
    assert_eq!(read.version(), 2);
    let events: i64 = raw(&path)
        .query_row(
            "SELECT COUNT(*) FROM outbox WHERE context = 'bill_ceiling'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(events, 2);
}

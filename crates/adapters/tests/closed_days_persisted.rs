//! Os limites dos dias fechados no banco local (CL4).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::{DailyLimit, DailyLimitId, DailyLimitRepository, YearMonth};
use time::macros::date;

fn raw(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn started() -> DailyLimit {
    let month = YearMonth::of(TODAY);
    DailyLimit::start(DailyLimitId::for_month(month), month, TODAY, "BRL", NOW).unwrap()
}

#[test]
fn closed_days_survive_reopening_the_database() {
    let (_dir, path) = temp_db();
    let mut dl = started();
    {
        let store = open(&path);
        DailyLimitRepository::add(&store, &mut dl).unwrap();
        dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
        DailyLimitRepository::save(&store, &mut dl).unwrap();
    }
    let read = open(&path).by_month(dl.month()).unwrap().unwrap();
    assert_eq!(read.closed_days(), dl.closed_days());
    let json = serde_json::to_string(&read.snapshot()).unwrap();
    assert!(
        json.ends_with(r#""closed_days":{"2026-12-17":{"amount":"0","currency":"BRL"}}}"#),
        "{json}"
    );
}

#[test]
fn a_format_14_database_opens_and_its_row_stays_the_same() {
    let (_dir, path) = temp_db();
    DailyLimitRepository::add(&open(&path), &mut started()).unwrap();
    raw(&path)
        .execute_batch(
            "DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 14;",
        )
        .unwrap();
    let store = open(&path);
    let dl = store.by_month(YearMonth::of(TODAY)).unwrap().unwrap();
    assert!(dl.closed_days().is_empty());
    let json = serde_json::to_string(&dl.snapshot()).unwrap();
    assert!(!json.contains("closed_days"), "{json}");
    drop(store);
    let version: i64 = raw(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

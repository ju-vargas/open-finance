//! Caixinhas e contas fixas no banco local (P6): reabertura, concorrência
//! otimista, unicidade, eventos na outbox, limpeza e migração do formato 3.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use adapters::SqliteStore;
use app::{DeliveryStore, EventLog};
use common::*;
use goals::{
    FixedBill, FixedBillDetails, FixedBillId, FixedBillRepository, MatchKind, RepositoryError,
    SavingsBox, SavingsBoxDetails, SavingsBoxId, SavingsBoxRepository, TransactionId, YearMonth,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::OffsetDateTime;
use time::macros::date;

fn money(amount: Decimal) -> goals::Money {
    goals::Money::new(amount, "BRL").unwrap()
}

fn tx(id: &str) -> TransactionId {
    TransactionId::new(id).unwrap()
}

fn trip() -> SavingsBox {
    SavingsBox::create(
        SavingsBoxId::new("viagem").unwrap(),
        SavingsBoxDetails {
            name: "Viagem",
            goal: money(dec!(1200)),
            deadline: date!(2027 - 06 - 30),
            contribution_day: Some(12),
            match_keyword: Some("caixinha"),
        },
        money(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap()
}

fn rent() -> FixedBill {
    FixedBill::register(
        FixedBillId::new("aluguel").unwrap(),
        FixedBillDetails {
            description: "Aluguel",
            amount: money(dec!(2000)),
            due_day: 5,
            match_keyword: None,
        },
        NOW,
    )
    .unwrap()
}

fn december() -> YearMonth {
    YearMonth::of(TODAY)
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

#[test]
fn boxes_and_bills_come_back_the_same_after_reopening() {
    let (_dir, path) = temp_db();
    let (box_snapshot, bill_snapshot) = {
        let store = open(&path);
        let mut b = trip();
        SavingsBoxRepository::add(&store, &mut b).unwrap();
        b.record_contribution(
            tx("t1"),
            TODAY,
            money(dec!(171.43)),
            MatchKind::AmountAndDate,
            NOW,
        )
        .unwrap();
        b.record_yield(money(dec!(1.5)), TODAY, NOW).unwrap();
        SavingsBoxRepository::save(&store, &mut b).unwrap();

        let mut bill = rent();
        FixedBillRepository::add(&store, &mut bill).unwrap();
        bill.mark_paid(december(), tx("t2"), NOW).unwrap();
        FixedBillRepository::save(&store, &mut bill).unwrap();
        (b.snapshot(), bill.snapshot())
    };
    let store = open(&path);
    let b = SavingsBoxRepository::by_id(&store, &SavingsBoxId::new("viagem").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(b.snapshot(), box_snapshot);
    assert_eq!(b.version(), 2);
    let bill = FixedBillRepository::by_id(&store, &FixedBillId::new("aluguel").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(bill.snapshot(), bill_snapshot);
    assert_eq!(bill.version(), 2);
    assert!(bill.is_paid_in(december()));
}

#[test]
fn all_lists_every_item_in_id_order() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    SavingsBoxRepository::add(&store, &mut trip()).unwrap();
    let mut reserve = SavingsBox::create(
        SavingsBoxId::new("reserva").unwrap(),
        SavingsBoxDetails {
            name: "Reserva",
            goal: money(dec!(500)),
            deadline: date!(2027 - 03 - 31),
            contribution_day: None,
            match_keyword: None,
        },
        money(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    SavingsBoxRepository::add(&store, &mut reserve).unwrap();
    let ids: Vec<String> = SavingsBoxRepository::all(&store)
        .unwrap()
        .iter()
        .map(|b| b.id().as_str().to_owned())
        .collect();
    assert_eq!(ids, ["reserva", "viagem"]);
    FixedBillRepository::add(&store, &mut rent()).unwrap();
    assert_eq!(FixedBillRepository::all(&store).unwrap().len(), 1);
    assert!(
        FixedBillRepository::by_id(&store, &FixedBillId::new("nada").unwrap())
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_same_box_added_twice_at_once_exists_once() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| s.spawn(|| SavingsBoxRepository::add(&store, &mut trip())))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
    assert_eq!(SavingsBoxRepository::all(&store).unwrap().len(), 1);
    drop(store);
    assert_eq!(outbox_rows(&path, "goals"), 1);
}

#[test]
fn the_same_bill_added_twice_at_once_exists_once() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| s.spawn(|| FixedBillRepository::add(&store, &mut rent())))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
}

#[test]
fn two_saves_of_the_same_version_at_once_only_one_wins() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    FixedBillRepository::add(&store, &mut rent()).unwrap();
    let id = FixedBillId::new("aluguel").unwrap();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["t1", "t2"]
            .into_iter()
            .map(|t| {
                let (store, id, barrier) = (&store, &id, &barrier);
                s.spawn(move || {
                    let mut bill = FixedBillRepository::by_id(store, id).unwrap().unwrap();
                    bill.mark_paid(december(), tx(t), NOW).unwrap();
                    // Só grava depois que as duas leram a mesma versão.
                    barrier.wait();
                    FixedBillRepository::save(store, &mut bill)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
    let saved = FixedBillRepository::by_id(&store, &id).unwrap().unwrap();
    assert_eq!(saved.version(), 2);
    drop(store);
    // Registrado + uma só ligação no mês.
    assert_eq!(outbox_rows(&path, "goals"), 2);
}

#[test]
fn saving_something_that_was_never_added_is_not_found() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut b = trip();
    assert_eq!(
        SavingsBoxRepository::save(&store, &mut b),
        Err(RepositoryError::NotFound)
    );
    drop(store);
    assert_eq!(outbox_rows(&path, "goals"), 0);
}

#[test]
fn goals_events_go_to_their_own_context_and_not_to_ingestion() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut b = trip();
    SavingsBoxRepository::add(&store, &mut b).unwrap();
    b.close(NOW).unwrap();
    SavingsBoxRepository::save(&store, &mut b).unwrap();
    // Gravar sem eventos novos não acrescenta nada.
    SavingsBoxRepository::save(&store, &mut b).unwrap();
    assert!(store.read_after(0, 100).unwrap().is_empty());
    assert!(b.take_events().is_empty());
    drop(store);
    assert_eq!(outbox_rows(&path, "goals"), 2);
}

#[test]
fn a_failed_add_leaves_no_event_behind() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    FixedBillRepository::add(&store, &mut rent()).unwrap();
    let mut duplicate = rent();
    assert!(FixedBillRepository::add(&store, &mut duplicate).is_err());
    drop(store);
    assert_eq!(outbox_rows(&path, "goals"), 1);
    // Os eventos continuam no Aggregate, para uma nova tentativa.
    assert_eq!(duplicate.take_events().len(), 1);
}

#[test]
fn the_cleanup_keeps_goals_events_even_after_30_days() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        SavingsBoxRepository::add(&store, &mut trip()).unwrap();
        FixedBillRepository::add(&store, &mut rent()).unwrap();
    }
    {
        let store = open(&path);
        let later = OffsetDateTime::now_utc() + time::Duration::days(31);
        DeliveryStore::prune(&store, later).unwrap();
    }
    assert_eq!(outbox_rows(&path, "goals"), 2);
}

#[test]
fn a_format_3_database_gets_the_goals_tables() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch(
            "DROP TABLE savings_boxes; DROP TABLE fixed_bills; DROP TABLE goal_ties; \
             DROP TABLE dismissed_bill_suggestions; DROP TABLE avatars; \
             DROP TABLE savings_groups; DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 3;",
        )
        .unwrap();
    }
    let store = open(&path);
    SavingsBoxRepository::add(&store, &mut trip()).unwrap();
    FixedBillRepository::add(&store, &mut rent()).unwrap();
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
fn a_tampered_row_is_refused_when_read() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        FixedBillRepository::add(&store, &mut rent()).unwrap();
    }
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute(
            "UPDATE fixed_bills SET state = replace(state, '\"due_day\":5', '\"due_day\":40')",
            [],
        )
        .unwrap();
    }
    let store = SqliteStore::open(&path, &key()).unwrap();
    assert_eq!(
        FixedBillRepository::by_id(&store, &FixedBillId::new("aluguel").unwrap()).err(),
        Some(RepositoryError::Unavailable)
    );
}

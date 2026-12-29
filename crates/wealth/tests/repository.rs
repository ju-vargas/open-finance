//! Repository em memória: concorrência otimista, um Wealth só e a outbox
//! gravada junto com o Aggregate (E1, E2, WL1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::{Arc, Barrier};
use std::thread;

use rust_decimal_macros::dec;
use time::OffsetDateTime;
use time::macros::datetime;
use wealth::in_memory::InMemoryWealthRepository;
use wealth::{
    InvestmentPositionId, Money, PositionReading, RepositoryError, Wealth, WealthEvent, WealthId,
    WealthRepository,
};

const NOW: OffsetDateTime = datetime!(2026-12-21 12:00 UTC);

fn reading(id: &str, value: rust_decimal::Decimal) -> PositionReading {
    PositionReading {
        investment_position_id: InvestmentPositionId::new(id).unwrap(),
        asset_name: "CDB".into(),
        ticker: String::new(),
        value: Money::new(value, "BRL").unwrap(),
        asset_class: None,
    }
}

fn new_wealth() -> Wealth {
    Wealth::seeded(WealthId::single(), vec![reading("a", dec!(10))], NOW)
}

#[test]
fn add_then_read_gives_version_one_and_the_event_goes_to_the_outbox() {
    let repo = InMemoryWealthRepository::default();
    let mut w = new_wealth();
    repo.add(&mut w).unwrap();
    assert_eq!(w.version(), 1);
    assert!(w.take_events().is_empty());
    let read = repo.by_id(&WealthId::single()).unwrap().unwrap();
    assert_eq!(read.version(), 1);
    assert_eq!(read.snapshot(), w.snapshot());
    assert_eq!(repo.outbox().unwrap().len(), 1);
}

#[test]
fn save_appends_the_new_events() {
    let repo = InMemoryWealthRepository::default();
    let mut w = new_wealth();
    repo.add(&mut w).unwrap();
    w.apply_position_updated(reading("b", dec!(5)), NOW, NOW)
        .unwrap();
    repo.save(&mut w).unwrap();
    assert_eq!(w.version(), 2);
    let outbox = repo.outbox().unwrap();
    assert_eq!(outbox.len(), 2);
    let WealthEvent::WealthConsolidated { total, .. } = &outbox[1];
    assert_eq!(total.amount(), dec!(15));
}

#[test]
fn saving_a_stale_copy_is_a_conflict_and_writes_no_event() {
    let repo = InMemoryWealthRepository::default();
    let mut w = new_wealth();
    repo.add(&mut w).unwrap();
    let mut first = repo.by_id(&WealthId::single()).unwrap().unwrap();
    let mut second = repo.by_id(&WealthId::single()).unwrap().unwrap();
    first
        .apply_position_updated(reading("b", dec!(1)), NOW, NOW)
        .unwrap();
    repo.save(&mut first).unwrap();
    second
        .apply_position_updated(reading("c", dec!(2)), NOW, NOW)
        .unwrap();
    assert_eq!(repo.save(&mut second), Err(RepositoryError::Conflict));
    assert_eq!(repo.outbox().unwrap().len(), 2);
    let stored = repo.by_id(&WealthId::single()).unwrap().unwrap();
    assert_eq!(stored.total().amount(), dec!(11));
}

#[test]
fn saving_a_wealth_never_added_is_not_found() {
    let repo = InMemoryWealthRepository::default();
    let mut w = new_wealth();
    assert_eq!(repo.save(&mut w), Err(RepositoryError::NotFound));
    assert!(repo.outbox().unwrap().is_empty());
}

#[test]
fn two_simultaneous_creations_keep_a_single_wealth() {
    let repo = Arc::new(InMemoryWealthRepository::default());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let repo = repo.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut w = new_wealth();
                barrier.wait();
                repo.add(&mut w)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
    assert_eq!(repo.outbox().unwrap().len(), 1);
}

#[test]
fn two_simultaneous_saves_keep_one() {
    let repo = Arc::new(InMemoryWealthRepository::default());
    let mut w = new_wealth();
    repo.add(&mut w).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = ["x", "y"]
        .into_iter()
        .map(|id| {
            let repo = repo.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut w = repo.by_id(&WealthId::single()).unwrap().unwrap();
                w.apply_position_updated(reading(id, dec!(1)), NOW, NOW)
                    .unwrap();
                barrier.wait();
                repo.save(&mut w)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
    let stored = repo.by_id(&WealthId::single()).unwrap().unwrap();
    assert_eq!(stored.positions().len(), 2);
}

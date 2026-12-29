//! O Repository em memória: concorrência otimista, outbox e os últimos 20
//! (AI7, AI8).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::{Arc, Barrier};
use std::thread;

use ai_advisor::in_memory::InMemoryAnalysisRequestRepository;
use ai_advisor::{
    AnalysisData, AnalysisRequest, AnalysisRequestEvent, AnalysisRequestId,
    AnalysisRequestRepository, HISTORY_LIMIT, LocalNames, PositionFigures, RepositoryError,
};
use rust_decimal_macros::dec;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const AT: OffsetDateTime = datetime!(2026-12-22 15:00 UTC);

fn request(n: i64) -> AnalysisRequest {
    let data = AnalysisData::StockResearch {
        positions: vec![PositionFigures {
            ticker: Some("VALE3".into()),
            value: dec!(1),
        }],
    };
    AnalysisRequest::request(
        AnalysisRequestId::new(&format!("r{n:03}")).unwrap(),
        &data,
        &LocalNames::default(),
        AT.checked_add(Duration::minutes(n)).unwrap(),
    )
    .unwrap()
}

fn request_named(name: &str, minutes: i64) -> AnalysisRequest {
    let mut r = request(minutes);
    let mut s = r.snapshot();
    s.id = AnalysisRequestId::new(name).unwrap();
    r = AnalysisRequest::restore(s).unwrap();
    r
}

fn ids(repo: &InMemoryAnalysisRequestRepository) -> Vec<String> {
    repo.recent()
        .unwrap()
        .iter()
        .map(|r| r.id().as_str().to_owned())
        .collect()
}

#[test]
fn add_stores_with_version_1_and_sends_the_event_to_the_outbox() {
    let repo = InMemoryAnalysisRequestRepository::default();
    let mut r = request(1);
    repo.add(&mut r).unwrap();
    assert_eq!(r.version(), 1);
    let stored = repo.by_id(r.id()).unwrap().unwrap();
    assert_eq!(stored.version(), 1);
    assert!(matches!(
        repo.outbox().unwrap().as_slice(),
        [AnalysisRequestEvent::AnalysisRequested { .. }]
    ));
    assert_eq!(
        repo.add(&mut request(1)),
        Err(RepositoryError::AlreadyExists)
    );
}

#[test]
fn save_uses_optimistic_concurrency() {
    let repo = InMemoryAnalysisRequestRepository::default();
    let mut r = request(1);
    repo.add(&mut r).unwrap();
    let mut a = repo.by_id(r.id()).unwrap().unwrap();
    let mut b = repo.by_id(r.id()).unwrap().unwrap();
    a.answer("a", AT).unwrap();
    b.answer("b", AT).unwrap();
    repo.save(&mut a).unwrap();
    assert_eq!(a.version(), 2);
    assert_eq!(repo.save(&mut b), Err(RepositoryError::Conflict));
    let stored = repo.by_id(r.id()).unwrap().unwrap();
    assert_eq!(stored.response(), Some("a"));
    assert_eq!(repo.outbox().unwrap().len(), 2);
}

#[test]
fn save_of_an_unknown_request_is_not_found() {
    let repo = InMemoryAnalysisRequestRepository::default();
    assert_eq!(repo.save(&mut request(1)), Err(RepositoryError::NotFound));
}

#[test]
fn recent_lists_newest_first() {
    let repo = InMemoryAnalysisRequestRepository::default();
    for n in [2, 1, 3] {
        repo.add(&mut request(n)).unwrap();
    }
    assert_eq!(ids(&repo), ["r003", "r002", "r001"]);
}

#[test]
fn recent_goes_by_time_not_by_id() {
    let repo = InMemoryAnalysisRequestRepository::default();
    repo.add(&mut request_named("z", 1)).unwrap();
    repo.add(&mut request_named("a", 3)).unwrap();
    repo.add(&mut request_named("m", 2)).unwrap();
    assert_eq!(ids(&repo), ["a", "m", "z"]);
}

#[test]
fn only_the_last_20_are_kept() {
    assert_eq!(HISTORY_LIMIT, 20);
    let repo = InMemoryAnalysisRequestRepository::default();
    for n in 1..=22 {
        repo.add(&mut request(n)).unwrap();
    }
    let kept = ids(&repo);
    assert_eq!(kept.len(), 20);
    assert_eq!(kept.first().unwrap(), "r022");
    assert_eq!(kept.last().unwrap(), "r003");
    assert!(
        repo.by_id(&AnalysisRequestId::new("r001").unwrap())
            .unwrap()
            .is_none()
    );
}

#[test]
fn an_older_request_added_to_a_full_history_is_the_one_dropped() {
    let repo = InMemoryAnalysisRequestRepository::default();
    for n in 2..=21 {
        repo.add(&mut request(n)).unwrap();
    }
    repo.add(&mut request(1)).unwrap();
    let kept = ids(&repo);
    assert_eq!(kept.len(), 20);
    assert!(!kept.contains(&"r001".to_owned()));
}

#[test]
fn two_simultaneous_requests_on_a_full_history_still_leave_20() {
    for _ in 0..20 {
        let repo = Arc::new(InMemoryAnalysisRequestRepository::default());
        for n in 1..=20 {
            repo.add(&mut request(n)).unwrap();
        }
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = [21, 22]
            .into_iter()
            .map(|n| {
                let repo = Arc::clone(&repo);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    let mut r = request(n);
                    barrier.wait();
                    repo.add(&mut r)
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap().unwrap();
        }
        let kept = ids(&repo);
        assert_eq!(kept.len(), 20);
        assert_eq!(&kept[..2], ["r022", "r021"]);
    }
}

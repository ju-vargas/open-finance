//! Repository em memória: concorrência otimista e um avatar só (AV1, AV5).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Barrier};
use std::thread;

use avatar::in_memory::InMemoryAvatarRepository;
use avatar::{Avatar, AvatarId, AvatarRepository, RepositoryError};
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

#[test]
fn add_then_read_gives_version_one() {
    let repo = InMemoryAvatarRepository::default();
    let mut a = Avatar::start(AvatarId::single(), TODAY);
    repo.add(&mut a).unwrap();
    assert_eq!(a.version(), 1);
    let read = repo.by_id(&AvatarId::single()).unwrap().unwrap();
    assert_eq!(read.version(), 1);
    assert_eq!(read.snapshot(), a.snapshot());
}

#[test]
fn saving_a_stale_copy_is_a_conflict() {
    let repo = InMemoryAvatarRepository::default();
    let mut a = Avatar::start(AvatarId::single(), TODAY);
    repo.add(&mut a).unwrap();
    let mut first = repo.by_id(&AvatarId::single()).unwrap().unwrap();
    let mut second = repo.by_id(&AvatarId::single()).unwrap().unwrap();
    first.record_daily_limit(TODAY, false, TODAY);
    repo.save(&mut first).unwrap();
    assert_eq!(first.version(), 2);
    second.record_daily_limit(TODAY, true, TODAY);
    assert_eq!(repo.save(&mut second), Err(RepositoryError::Conflict));
    let stored = repo.by_id(&AvatarId::single()).unwrap().unwrap();
    assert!(!stored.daily_limit_met());
}

#[test]
fn saving_an_avatar_never_added_is_not_found() {
    let repo = InMemoryAvatarRepository::default();
    let mut a = Avatar::start(AvatarId::single(), TODAY);
    assert_eq!(repo.save(&mut a), Err(RepositoryError::NotFound));
}

#[test]
fn two_simultaneous_creations_keep_a_single_avatar() {
    let repo = Arc::new(InMemoryAvatarRepository::default());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let repo = repo.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut a = Avatar::start(AvatarId::single(), TODAY);
                barrier.wait();
                repo.add(&mut a)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
}

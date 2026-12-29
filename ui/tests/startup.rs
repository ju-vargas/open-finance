//! O que a inicialização mostra para cada resultado de `open_app` (UI5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use adapters::{DatabaseKey, RecoveryCode};
use app::Clock;
use credentials::in_memory::InMemoryKeychain;
use credentials::{Keychain, KeychainError, SecretReference};
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};
use ui::startup::{Outcome, Problem, RecoverError, open, problem_message, recover};
use zeroize::Zeroizing;

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        date!(2026 - 12 - 20)
    }
    fn now(&self) -> OffsetDateTime {
        datetime!(2026-12-20 15:00 UTC)
    }
}

struct LockedKeychain;

impl Keychain for LockedKeychain {
    fn store(&self, _: &SecretReference, _: &[u8]) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }
    fn read(&self, _: &SecretReference) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError> {
        Err(KeychainError::Unavailable)
    }
    fn delete(&self, _: &SecretReference) -> Result<(), KeychainError> {
        Err(KeychainError::Unavailable)
    }
}

type Shared = Arc<dyn Keychain + Send + Sync>;

fn keychain() -> Shared {
    Arc::new(InMemoryKeychain::default())
}

fn temp_db() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("financas.db");
    (dir, path)
}

fn problem<C: Clock>(outcome: Outcome<C>) -> Problem {
    match outcome {
        Outcome::Failed(p) => p,
        Outcome::Ready(_) => panic!("abriu"),
        Outcome::NeedsRecovery => panic!("pediu o código"),
    }
}

/// Cria um banco e devolve o código dele, sem confirmar.
fn create(path: &std::path::Path, keychain: &Shared) -> String {
    let Outcome::Ready(ready) = open(path, keychain.clone(), FixedClock) else {
        panic!("não abriu");
    };
    ready.pending_code().unwrap().unwrap().as_str().to_owned()
}

#[test]
fn a_new_database_opens_and_shows_its_code_until_confirmed() {
    let (_dir, path) = temp_db();
    let keychain = keychain();
    {
        let Outcome::Ready(ready) = open(&path, keychain.clone(), FixedClock) else {
            panic!("não abriu");
        };
        assert!(ready.pending_code().unwrap().is_some());
    }
    // Fechou sem confirmar: o código volta.
    {
        let Outcome::Ready(ready) = open(&path, keychain.clone(), FixedClock) else {
            panic!("não abriu");
        };
        assert!(ready.pending_code().unwrap().is_some());
        ready.acknowledge_code().unwrap();
        assert!(ready.pending_code().unwrap().is_none());
    }
    let Outcome::Ready(ready) = open(&path, keychain, FixedClock) else {
        panic!("não abriu");
    };
    assert!(ready.pending_code().unwrap().is_none());
    assert!((*ready).into_app().today_limit().is_ok());
}

#[test]
fn an_empty_keychain_asks_for_the_code_and_the_code_opens_the_database() {
    let (_dir, path) = temp_db();
    let code = create(&path, &keychain());
    let empty = keychain();
    assert!(matches!(
        open(&path, empty.clone(), FixedClock),
        Outcome::NeedsRecovery
    ));
    let ready = recover(&path, &code, empty.clone(), FixedClock).unwrap();
    // Quem digitou o código já o tem guardado.
    assert!(ready.pending_code().unwrap().is_none());
    drop(ready);
    assert!(matches!(open(&path, empty, FixedClock), Outcome::Ready(_)));
}

#[test]
fn a_wrong_code_lets_her_try_again() {
    let (_dir, path) = temp_db();
    let code = create(&path, &keychain());
    let empty = keychain();
    let other = RecoveryCode::of(&DatabaseKey::from_bytes([9u8; 32]));
    for typed in ["", "abc", other.as_str()] {
        assert!(matches!(
            recover(&path, typed, empty.clone(), FixedClock),
            Err(RecoverError::InvalidCode)
        ));
    }
    assert!(recover(&path, &code, empty, FixedClock).is_ok());
}

#[test]
fn recovering_without_a_database_is_a_problem() {
    let (_dir, path) = temp_db();
    let code = RecoveryCode::of(&DatabaseKey::from_bytes([9u8; 32]));
    assert!(matches!(
        recover(&path, code.as_str(), keychain(), FixedClock),
        Err(RecoverError::Problem(Problem::NoDatabase))
    ));
}

#[test]
fn a_second_copy_of_the_app_is_told_it_is_already_open() {
    let (_dir, path) = temp_db();
    let keychain = keychain();
    let _first = open(&path, keychain.clone(), FixedClock);
    assert_eq!(
        problem(open(&path, keychain, FixedClock)),
        Problem::AlreadyOpen
    );
}

#[test]
fn a_locked_keychain_is_a_problem() {
    let (_dir, path) = temp_db();
    assert_eq!(
        problem(open(&path, Arc::new(LockedKeychain), FixedClock)),
        Problem::KeychainUnavailable
    );
}

#[test]
fn messages_are_plain_and_specific() {
    assert_eq!(
        problem_message(Problem::AlreadyOpen),
        "O app já está aberto em outra janela."
    );
    assert!(problem_message(Problem::KeychainUnavailable).contains("cofre"));
    let all = [
        Problem::AlreadyOpen,
        Problem::KeychainUnavailable,
        Problem::NoDatabase,
        Problem::NewerSchema,
        Problem::Storage,
        Problem::RandomUnavailable,
        Problem::NoDataDirectory,
        Problem::TimeZoneMissing,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for p in all {
        let message = problem_message(p);
        assert!(!message.is_empty());
        assert!(seen.insert(message), "mensagem repetida: {message}");
    }
}

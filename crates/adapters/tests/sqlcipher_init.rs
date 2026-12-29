//! Várias aberturas simultâneas logo no início do processo. O SQLCipher se
//! inicializa na primeira conexão; sem esperar essa inicialização, uma
//! abertura concorrente recebe "sqlcipher not initialized" e vira
//! `WrongKeyOrCorrupt`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Barrier};
use std::thread;

use adapters::{DatabaseKey, SqliteStore};

#[test]
fn simultaneous_first_opens_all_succeed() {
    let threads = 16;
    let barrier = Arc::new(Barrier::new(threads));
    let handles: Vec<_> = (0..threads)
        .map(|i| {
            let barrier = barrier.clone();
            thread::spawn(move || {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("financas.db");
                if i % 2 == 0 {
                    std::fs::write(&path, b"").unwrap();
                }
                let key = DatabaseKey::generate().unwrap();
                barrier.wait();
                SqliteStore::open(&path, &key).map(drop)
            })
        })
        .collect();
    let failures: Vec<_> = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .filter_map(Result::err)
        .collect();
    assert!(failures.is_empty(), "{failures:?}");
}

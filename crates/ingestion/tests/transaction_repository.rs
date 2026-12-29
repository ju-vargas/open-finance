//! Deduplicação por hash no repositório, concorrência otimista e outbox (E1, E2).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use ingestion::{
    Classification, IngestionEvent, RepositoryError, Transaction, TransactionRepository,
    in_memory::InMemoryIngestionStore,
};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

fn tx(id: &str, description: &str) -> Transaction {
    Transaction::import(
        new_tx(id, account("c"), TODAY, dec!(-50), description),
        Classification::default(),
        NOW,
    )
    .unwrap()
}

#[test]
fn hash_ja_existente_nao_e_registrado_de_novo() {
    let store = InMemoryIngestionStore::default();
    store.add(&mut tx("t1", "Padaria")).unwrap();
    assert_eq!(
        store.add(&mut tx("t2", "PADARIA")),
        Err(RepositoryError::AlreadyExists)
    );
    assert!(store.contains_hash(tx("t3", "padaria").hash()).unwrap());
}

#[test]
fn mesmo_id_com_outro_hash_tambem_e_recusado() {
    let store = InMemoryIngestionStore::default();
    store.add(&mut tx("t1", "Padaria")).unwrap();
    assert_eq!(
        store.add(&mut tx("t1", "Mercado")),
        Err(RepositoryError::AlreadyExists)
    );
}

#[test]
fn duas_importacoes_simultaneas_do_mesmo_hash_so_uma_grava() {
    let store = InMemoryIngestionStore::default();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|id| {
                let (store, barrier) = (&store, &barrier);
                s.spawn(move || {
                    let mut t = tx(id, "Padaria");
                    barrier.wait();
                    store.add(&mut t)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(RepositoryError::AlreadyExists))
            .count(),
        1
    );
    assert_eq!(
        store.outbox().unwrap().len(),
        1,
        "só um TransactionImported"
    );
}

#[test]
fn gravar_uma_versao_antiga_e_recusado() {
    let store = InMemoryIngestionStore::default();
    store.add(&mut tx("t1", "Padaria")).unwrap();
    let mut a = store.transaction_by_id(&tx_id("t1")).unwrap().unwrap();
    let mut b = store.transaction_by_id(&tx_id("t1")).unwrap().unwrap();
    a.correct_internal_transfer(true, NOW).unwrap();
    b.correct_internal_transfer(true, NOW).unwrap();
    store.save(&mut a).unwrap();
    assert_eq!(store.save(&mut b), Err(RepositoryError::Conflict));
    assert_eq!(a.version(), 2);
}

#[test]
fn eventos_vao_para_a_outbox_na_ordem_da_gravacao() {
    let store = InMemoryIngestionStore::default();
    store.add(&mut tx("t1", "Padaria")).unwrap();
    store.add(&mut tx("t2", "Mercado")).unwrap();
    let mut t1 = store.transaction_by_id(&tx_id("t1")).unwrap().unwrap();
    t1.correct_internal_transfer(true, NOW).unwrap();
    store.save(&mut t1).unwrap();

    let outbox = store.outbox().unwrap();
    let kinds: Vec<_> = outbox
        .iter()
        .map(|e| match e {
            IngestionEvent::TransactionImported { transaction_id, .. } => {
                format!("imported:{}", transaction_id.as_str())
            }
            IngestionEvent::TransactionReclassified { transaction_id, .. } => {
                format!("reclassified:{}", transaction_id.as_str())
            }
            _ => "other".into(),
        })
        .collect();
    assert_eq!(kinds, ["imported:t1", "imported:t2", "reclassified:t1"]);
}

#[test]
fn busca_transacoes_por_periodo() {
    let store = InMemoryIngestionStore::default();
    let mut old = Transaction::import(
        new_tx("old", account("c"), date!(2026 - 12 - 01), dec!(-1), "A"),
        Classification::default(),
        NOW,
    )
    .unwrap();
    store.add(&mut old).unwrap();
    store.add(&mut tx("t1", "B")).unwrap();
    let found = store
        .transactions_between(date!(2026 - 12 - 15), date!(2026 - 12 - 19))
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].transaction_id().as_str(), "t1");
}

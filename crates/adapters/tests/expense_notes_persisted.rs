//! A nota e a categoria própria no banco local (NG4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{
    CashExpense, CashExpenseId, CashExpenseRepository, NewCashExpense, RepositoryError,
    TransactionId, TransactionRepository, apply_category_rules, set_category_rule,
};
use rust_decimal_macros::dec;

const TX_TAIL: &str = r#""note":"fone","has_own_category":true}"#;
const CASH_TAIL: &str = r#""category":"Lazer","note":"banana"}"#;

fn raw(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

#[test]
fn a_nota_e_a_marca_sobrevivem_a_reabertura_ng4() {
    let (_dir, path) = temp_db();
    let id = TransactionId::new("t").unwrap();
    let cash_id = CashExpenseId::new("e").unwrap();
    {
        let store = open(&path);
        let mut tx = transaction("t", TODAY, dec!(-10), "LOJA");
        TransactionRepository::add(&store, &mut tx).unwrap();
        tx.annotate("fone").unwrap();
        tx.change_own_category("Livros", NOW).unwrap();
        TransactionRepository::save(&store, &mut tx).unwrap();
        let new = NewCashExpense {
            cash_expense_id: cash_id.clone(),
            date: TODAY,
            amount: tx.amount().negated(),
            description: "Feira".into(),
            category: "Lazer".into(),
        };
        let mut cash = CashExpense::record(new, TODAY, NOW).unwrap();
        cash.annotate("banana").unwrap();
        CashExpenseRepository::add(&store, &mut cash).unwrap();
        set_category_rule(&store, "LOJA", "Lazer").unwrap();
    }
    let store = open(&path);
    assert_eq!(apply_category_rules(&store, NOW), Ok(0));
    let mut tx = store.transaction_by_id(&id).unwrap().unwrap();
    assert_eq!((tx.note(), tx.category()), (Some("fone"), "Livros"));
    assert!(tx.has_own_category());
    let json = serde_json::to_string(&tx.snapshot()).unwrap();
    assert!(json.ends_with(TX_TAIL), "{json}");
    let cash = store.cash_expense_by_id(&cash_id).unwrap().unwrap();
    assert_eq!(cash.note(), Some("banana"));
    let json = serde_json::to_string(&cash.snapshot()).unwrap();
    assert!(json.ends_with(CASH_TAIL), "{json}");

    let mut late = tx.clone();
    tx.annotate("livro").unwrap();
    late.annotate("caneta").unwrap();
    TransactionRepository::save(&store, &mut tx).unwrap();
    assert_eq!(
        TransactionRepository::save(&store, &mut late),
        Err(RepositoryError::Conflict)
    );
}

#[test]
fn the_one_off_mark_survives_a_reopening_and_only_exists_when_set() {
    let (_dir, path) = temp_db();
    let id = TransactionId::new("t").unwrap();
    let json = |tx: &ingestion::Transaction| serde_json::to_string(&tx.snapshot()).unwrap();
    {
        let store = open(&path);
        let mut tx = transaction("t", TODAY, dec!(-10), "LOJA");
        assert!(!json(&tx).contains("one_off"));
        tx.mark_one_off(true).unwrap();
        TransactionRepository::add(&store, &mut tx).unwrap();
    }
    let tx = open(&path).transaction_by_id(&id).unwrap().unwrap();
    assert!(tx.is_one_off());
    assert!(json(&tx).ends_with(r#""is_one_off":true}"#));
}

#[test]
fn um_banco_do_formato_13_abre_e_as_linhas_antigas_ficam_iguais_ng4() {
    let (_dir, path) = temp_db();
    let id = TransactionId::new("t").unwrap();
    {
        let store = open(&path);
        let mut tx = transaction("t", TODAY, dec!(-10), "LOJA");
        TransactionRepository::add(&store, &mut tx).unwrap();
    }
    raw(&path)
        .execute_batch(
            "DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 13;",
        )
        .unwrap();
    let store = open(&path);
    let tx = store.transaction_by_id(&id).unwrap().unwrap();
    assert_eq!((tx.note(), tx.has_own_category()), (None, false));
    let json = serde_json::to_string(&tx.snapshot()).unwrap();
    assert!(!json.contains("note") && !json.contains("own"), "{json}");
    drop(store);
    let version: i64 = raw(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

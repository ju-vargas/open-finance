//! As regras de categoria no banco local (RN5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use ingestion::{
    CategoryRule, CategoryRuleRepository, CategoryRuleSnapshot, RepositoryError, TransactionId,
    TransactionRepository, apply_category_rules, set_category_rule,
};
use rust_decimal_macros::dec;

const ROW: &str = r#"{"category_rule_id":"FARMACIA SAO BENTO","name":"Farmácia São Bento","category":"Farmácia"}"#;

#[test]
fn a_linha_fica_congelada_e_volta_igual() {
    let rule = CategoryRule::new("Farmácia São Bento 1/2", "Farmácia").unwrap();
    assert_eq!(serde_json::to_string(&rule.snapshot()).unwrap(), ROW);
    let back: CategoryRuleSnapshot = serde_json::from_str(ROW).unwrap();
    assert!(CategoryRule::restore(back).unwrap().snapshot() == rule.snapshot());
}

#[test]
fn a_regra_sobrevive_a_reabertura_e_alcanca_as_compras() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        let mut tx = transaction("t", TODAY, dec!(-10), "LOJA 1/2");
        TransactionRepository::add(&store, &mut tx).unwrap();
        set_category_rule(&store, "Loja", "Lazer").unwrap();
    }
    let store = open(&path);
    assert_eq!(apply_category_rules(&store, NOW), Ok(1));
    let id = TransactionId::new("t").unwrap();
    let tx = store.transaction_by_id(&id).unwrap().unwrap();
    assert_eq!(tx.category(), "Lazer");
    let rule = store.all_category_rules().unwrap().remove(0);
    store.remove(rule.category_rule_id()).unwrap();
    assert!(store.all_category_rules().unwrap().is_empty());
}

#[test]
fn uma_regra_por_nome_e_a_versao_velha_perde() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut rule = CategoryRule::new("Loja", "Lazer").unwrap();
    let mut twice = rule.clone();
    CategoryRuleRepository::add(&store, &mut rule).unwrap();
    assert_eq!(
        CategoryRuleRepository::add(&store, &mut twice),
        Err(RepositoryError::AlreadyExists)
    );
    let mut late = rule.clone();
    CategoryRuleRepository::save(&store, &mut rule).unwrap();
    assert_eq!(
        CategoryRuleRepository::save(&store, &mut late),
        Err(RepositoryError::Conflict)
    );
}

#[test]
fn duas_criacoes_ao_mesmo_tempo_deixam_uma_regra() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    for i in 0..20 {
        let name = format!("LOJA {i}");
        let gate = Barrier::new(2);
        thread::scope(|s| {
            for category in ["Lazer", "Mercado"] {
                let (store, gate, name) = (&store, &gate, &name);
                s.spawn(move || {
                    gate.wait();
                    set_category_rule(store, name, category).unwrap();
                });
            }
        });
    }
    assert_eq!(store.all_category_rules().unwrap().len(), 20);
}

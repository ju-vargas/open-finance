//! O Aggregate CategoryRule e a aplicação das regras (RN1, RN2).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::cell::Cell;
use std::sync::Barrier;
use std::thread;

use common::*;
use ingestion::in_memory::InMemoryIngestionStore;
use ingestion::{
    CategoryRule, CategoryRuleId, CategoryRuleRepository, Classification, IngestionError,
    IngestionEvent, OpenFinanceSource, RepositoryError, SetCategoryRuleError, SourceAccount,
    SourceError, SourceSnapshot, SourceTransaction, Transaction, TransactionHash, TransactionId,
    TransactionRepository, apply_category_rules, category_rule_name, set_category_rule,
    sync_open_finance,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

const TODAY: Date = date!(2026 - 12 - 17);

struct Source(Vec<SourceTransaction>);

impl OpenFinanceSource for Source {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        let account = |id: &str| SourceAccount {
            id: id.into(),
            name: id.into(),
            kind: ingestion::AccountKind::Checking,
            balance: dec!(100),
            currency: "BRL".into(),
        };
        Ok(SourceSnapshot {
            accounts: vec![account("c"), account("d")],
            transactions: self.0.clone(),
            ..SourceSnapshot::default()
        })
    }
}

fn raw(id: &str, account: &str, amount: Decimal, desc: &str, category: &str) -> SourceTransaction {
    SourceTransaction {
        id: id.into(),
        account_id: Some(account.into()),
        card_id: None,
        date: TODAY,
        amount,
        currency: "BRL".into(),
        description: desc.into(),
        category: Some(category.into()),
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

fn stored(store: &InMemoryIngestionStore, id: &str) -> Transaction {
    store.transaction_by_id(&tx_id(id)).unwrap().unwrap()
}

fn add(store: &InMemoryIngestionStore, id: &str, amount: Decimal, desc: &str) {
    let new = new_tx(id, account("c"), TODAY, amount, desc);
    let mut tx = Transaction::import(new, Classification::default(), NOW).unwrap();
    TransactionRepository::add(store, &mut tx).unwrap();
}

// ---------- o nome ----------

#[test]
fn the_same_store_has_the_same_rule() {
    let id = |d: &str| {
        CategoryRule::new(d, "X")
            .unwrap()
            .category_rule_id()
            .clone()
    };
    let same = [
        "Farmácia  São Bento",
        "FARMACIA SAO BENTO",
        "farmácia são bento 02/03",
        "FARMACIA SAO BENTO PARC 2/3",
        "FARMACIA SAO BENTO - Parcela 03/03",
        "Compra no débito|FARMACIA SAO BENTO",
    ];
    for d in same {
        assert_eq!(id(d), id(same[0]), "{d}");
    }
    // Um trecho igual não basta, e "24/7" não é parcela.
    assert_ne!(id("FARMACIA SAO BENTO 12"), id(same[0]));
    assert_eq!(
        category_rule_name("Academia 24/7").as_deref(),
        Some("Academia 24/7")
    );
    assert_eq!(category_rule_name("Loja 0/3").as_deref(), Some("Loja 0/3"));
    assert_eq!(category_rule_name("Débito|").as_deref(), Some("Débito|"));
    assert_eq!(category_rule_name("Tênis 2/3").as_deref(), Some("Tênis"));
}

#[test]
fn a_transfer_or_an_empty_name_has_no_rule() {
    let long = "A".repeat(129);
    for d in [
        "PIX ENVIADO",
        "Pagamento pix",
        "TED 123",
        "Transferência enviada",
        "TRANSF.CONTA",
        "Transferência enviada|FULANO",
        "Pix enviado|LOJA",
        "",
        "  ",
        "02/03",
        &long,
    ] {
        assert_eq!(category_rule_name(d), None, "{d}");
        assert!(CategoryRule::new(d, "Mercado").is_err(), "{d}");
    }
    // Só a palavra inteira conta.
    for d in ["DOCERIA", "TEDDY PET", "PIXEL"] {
        assert!(category_rule_name(d).is_some(), "{d}");
    }
    assert_eq!(
        CategoryRule::new("PIX", "Mercado").unwrap_err(),
        IngestionError::NotAStoreName
    );
    assert_eq!(
        CategoryRule::new("LOJA", " ").unwrap_err(),
        IngestionError::InvalidText
    );
}

// ---------- uma regra por nome ----------

#[test]
fn setting_again_changes_the_category_of_the_same_rule() {
    let store = InMemoryIngestionStore::default();
    set_category_rule(&store, "Loja", "Lazer").unwrap();
    set_category_rule(&store, "LOJA 1/2", "Mercado").unwrap();
    let rules = store.all_category_rules().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!((rules[0].name(), rules[0].category()), ("Loja", "Mercado"));
    assert_eq!(
        set_category_rule(&store, "Loja", ""),
        Err(SetCategoryRuleError::Invalid(IngestionError::InvalidText))
    );
}

#[test]
fn two_at_once_leave_one_rule() {
    for _ in 0..50 {
        let store = InMemoryIngestionStore::default();
        let gate = Barrier::new(2);
        thread::scope(|s| {
            for category in ["Lazer", "Mercado"] {
                let (store, gate) = (&store, &gate);
                s.spawn(move || {
                    gate.wait();
                    set_category_rule(store, "Loja", category).unwrap();
                });
            }
        });
        assert_eq!(store.all_category_rules().unwrap().len(), 1);
    }
}

#[test]
fn the_repository_refuses_a_duplicate_and_an_old_version() {
    let store = InMemoryIngestionStore::default();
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

// ---------- na importação ----------

#[test]
fn a_new_purchase_is_imported_already_in_the_category_of_the_rule() {
    let store = InMemoryIngestionStore::default();
    set_category_rule(&store, "Loja", "Lazer").unwrap();
    let source = Source(vec![
        raw("t", "c", dec!(-10), "LOJA 1/2", "Shopping"),
        raw("in", "c", dec!(10.5), "LOJA", "Shopping"),
    ]);
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(stored(&store, "in").category(), "Shopping", "é entrada");
    let events = store.outbox().unwrap();
    assert!(events.iter().any(|e| matches!(e,
        IngestionEvent::TransactionImported { transaction_id, category, .. }
            if transaction_id.as_str() == "t" && category == "Lazer")));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, IngestionEvent::CategoryChanged { .. })),
        "nunca passou pela categoria da fonte"
    );
}

#[test]
fn a_rule_does_not_hide_what_is_internal() {
    let store = InMemoryIngestionStore::default();
    for name in ["CDB", "CARTAO", "CAIXA 24H", "ENVIO"] {
        set_category_rule(&store, name, "Lazer").unwrap();
    }
    let source = Source(vec![
        raw("inv", "c", dec!(-1), "CDB", "Fixed income"),
        raw("bill", "c", dec!(-2), "CARTAO", "Credit card payment"),
        raw("cash", "c", dec!(-3), "CAIXA 24H", "Cash withdrawal"),
        // Um par entre contas próprias, achado nesta sincronização.
        raw("out", "c", dec!(-40), "ENVIO", "Other"),
        raw("back", "d", dec!(40), "RECEBIDO", "Other"),
    ]);
    sync_open_finance(&source, &store, NOW).unwrap();
    for (id, category) in [
        ("inv", "Fixed income"),
        ("bill", "Credit card payment"),
        ("cash", "Cash withdrawal"),
        ("out", "Other"),
    ] {
        let tx = stored(&store, id);
        assert!(tx.is_internal_transfer(), "{id}");
        assert_eq!(tx.category(), category, "{id}");
    }
}

// ---------- nas já importadas ----------

#[test]
fn applying_moves_the_same_name_once() {
    let store = InMemoryIngestionStore::default();
    for (id, amount, desc) in [
        ("a", dec!(-1), "LOJA 1/2"),
        ("b", dec!(-2), "loja"),
        ("c", dec!(-3), "LOJA NOVA"),
        ("d", dec!(4), "LOJA"),
    ] {
        add(&store, id, amount, desc);
    }
    set_category_rule(&store, "Loja", "Lazer").unwrap();
    assert_eq!(apply_category_rules(&store, NOW), Ok(2));
    assert_eq!(apply_category_rules(&store, NOW), Ok(0));
    let categories: Vec<_> = ["a", "b", "c", "d"]
        .map(|id| stored(&store, id).category().to_owned())
        .to_vec();
    assert_eq!(categories, ["Lazer", "Lazer", "Mercado", "Mercado"]);
}

/// A regra foi gravada, mas a aplicação não chegou a rodar.
#[test]
fn the_next_sync_finishes_what_was_left() {
    let store = InMemoryIngestionStore::default();
    add(&store, "a", dec!(-1), "LOJA");
    set_category_rule(&store, "Loja", "Lazer").unwrap();
    sync_open_finance(&Source(vec![]), &store, NOW).unwrap();
    assert_eq!(stored(&store, "a").category(), "Lazer");
}

/// Na primeira gravação, outra pessoa mudou a transação antes.
struct Racing {
    inner: InMemoryIngestionStore,
    raced: Cell<bool>,
}

impl TransactionRepository for Racing {
    fn transaction_by_id(
        &self,
        id: &TransactionId,
    ) -> Result<Option<Transaction>, RepositoryError> {
        self.inner.transaction_by_id(id)
    }
    fn contains_hash(&self, hash: &TransactionHash) -> Result<bool, RepositoryError> {
        self.inner.contains_hash(hash)
    }
    fn transactions_between(
        &self,
        from: Date,
        to: Date,
    ) -> Result<Vec<Transaction>, RepositoryError> {
        self.inner.transactions_between(from, to)
    }
    fn add(&self, tx: &mut Transaction) -> Result<(), RepositoryError> {
        TransactionRepository::add(&self.inner, tx)
    }
    fn save(&self, tx: &mut Transaction) -> Result<(), RepositoryError> {
        if !self.raced.replace(true) {
            let mut other = stored(&self.inner, "a");
            other.identify_counterparty("ACME", NOW);
            TransactionRepository::save(&self.inner, &mut other)?;
        }
        TransactionRepository::save(&self.inner, tx)
    }
}

impl CategoryRuleRepository for Racing {
    fn category_rule_by_id(
        &self,
        id: &CategoryRuleId,
    ) -> Result<Option<CategoryRule>, RepositoryError> {
        self.inner.category_rule_by_id(id)
    }
    fn all_category_rules(&self) -> Result<Vec<CategoryRule>, RepositoryError> {
        self.inner.all_category_rules()
    }
    fn add(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError> {
        CategoryRuleRepository::add(&self.inner, rule)
    }
    fn save(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError> {
        CategoryRuleRepository::save(&self.inner, rule)
    }
    fn remove(&self, id: &CategoryRuleId) -> Result<(), RepositoryError> {
        self.inner.remove(id)
    }
}

#[test]
fn a_conflict_is_read_again_and_keeps_the_other_change() {
    let store = Racing {
        inner: InMemoryIngestionStore::default(),
        raced: Cell::new(false),
    };
    add(&store.inner, "a", dec!(-1), "LOJA");
    set_category_rule(&store, "Loja", "Lazer").unwrap();
    assert_eq!(apply_category_rules(&store, NOW), Ok(1));
    let tx = stored(&store.inner, "a");
    assert_eq!(tx.category(), "Lazer");
    assert!(tx.counterparty_name().is_some());
}

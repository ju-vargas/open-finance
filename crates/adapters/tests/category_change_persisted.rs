//! Trocar a categoria no banco local: o formato do evento, a versão do gasto
//! em dinheiro e a troca depois de reabrir (TC1, TC2).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::{App, Clock, EventLog, ExpenseKey};
use common::*;
use ingestion::{CashExpenseId, CashExpenseRepository, IngestionEvent, RepositoryError};
use rust_decimal_macros::dec;
use time::{Date, OffsetDateTime};

const CHANGED: &str = r#"{"CategoryChanged":{"expense_id":{"CashExpense":"e1"},"occurred_on":"2026-12-17 13:00:00.0 +00:00:00","date":"2026-12-17","amount":{"amount":"7","currency":"BRL"},"previous_category":"Lazer","category":"Mercado"}}"#;

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn app_on(path: &std::path::Path) -> App<FixedClock> {
    App::with_storage(
        Arc::new(open(path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    )
}

fn total(app: &App<FixedClock>, name: &str) -> String {
    let history = app.spending_history().unwrap();
    let found = history.categories.iter().find(|c| c.name == name);
    found.map_or("0.00".to_owned(), |c| c.totals[history.current].clone())
}

#[test]
fn a_troca_e_gravada_e_o_formato_do_evento_fica_congelado() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.record_cash_expense("e1", TODAY, dec!(7), "Pipoca", "Lazer")
            .unwrap();
        app.record_cash_expense("e2", TODAY, dec!(3), "Pão", "Mercado")
            .unwrap();
        app.change_expense_category(&ExpenseKey::CashExpense("e1".into()), "Mercado")
            .unwrap();
    }
    // Antes da entrega: o evento está na outbox, no formato congelado.
    let last = EventLog::read_after(&open(&path), 0, 100)
        .unwrap()
        .pop()
        .unwrap()
        .1;
    assert_eq!(serde_json::to_string(&last).unwrap(), CHANGED);
    assert_eq!(
        serde_json::from_str::<IngestionEvent>(CHANGED).unwrap(),
        last
    );

    let app = app_on(&path);
    assert_eq!(total(&app, "Mercado"), "10.00");
    assert_eq!(total(&app, "Lazer"), "0.00");
}

#[test]
fn duas_trocas_da_mesma_leitura_a_segunda_perde() {
    let (_dir, path) = temp_db();
    app_on(&path)
        .record_cash_expense("e1", TODAY, dec!(7), "Pipoca", "Lazer")
        .unwrap();
    let store = open(&path);
    let read = || {
        store
            .cash_expense_by_id(&CashExpenseId::new("e1").unwrap())
            .unwrap()
            .unwrap()
    };
    let (mut a, mut b) = (read(), read());
    a.change_category("Mercado", NOW).unwrap();
    b.change_category("Farmácia", NOW).unwrap();
    CashExpenseRepository::save(&store, &mut a).unwrap();
    assert_eq!(
        CashExpenseRepository::save(&store, &mut b),
        Err(RepositoryError::Conflict)
    );
    assert_eq!(read().category(), "Mercado");
}

/// Nas primeiras leituras da hora, outra gravação muda o mesmo gasto. O comando
/// lê a hora entre ler e gravar o gasto: a versão dele fica velha.
struct RacingClock {
    other: App<FixedClock>,
    calls: Arc<AtomicUsize>,
}

impl Clock for RacingClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(name) = ["Farmácia", "Lazer", "Farmácia"].get(call) {
            self.other
                .change_expense_category(&ExpenseKey::CashExpense("e1".into()), name)
                .unwrap();
        }
        NOW
    }
}

#[test]
fn um_conflito_de_versao_e_refeito_sem_erro() {
    let (_dir, path) = temp_db();
    // O banco só abre uma vez: os três App dividem o mesmo.
    let store = Arc::new(open(&path));
    let shared = || App::with_storage(store.clone(), Arc::new(FakeKeychain::default()), FixedClock);
    let other = shared();
    for (id, name) in [("e1", "Lazer"), ("e2", "Mercado"), ("e3", "Farmácia")] {
        other
            .record_cash_expense(id, TODAY, dec!(7), "Gasto", name)
            .unwrap();
    }
    other.dispatch();
    let calls = Arc::new(AtomicUsize::new(0));
    let racing = App::with_storage(
        store.clone(),
        Arc::new(FakeKeychain::default()),
        RacingClock {
            other: shared(),
            calls: calls.clone(),
        },
    );
    racing
        .change_expense_category(&ExpenseKey::CashExpense("e1".into()), "Mercado")
        .unwrap();
    assert!(calls.load(Ordering::SeqCst) > 1, "refez depois do conflito");
    assert_eq!(total(&other, "Mercado"), "14.00");
    assert_eq!(total(&other, "Lazer"), "0.00");
    assert_eq!(total(&other, "Farmácia"), "7.00");
}

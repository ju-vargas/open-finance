//! Trocar a categoria de um gasto, do Ingestion ao Daily Limit (TC1–TC3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use app::{App, AppError, ExpenseKey};
use common::*;
use ingestion::SourceTransaction;
use rust_decimal_macros::dec;
use time::macros::date;

fn tx(id: &str) -> ExpenseKey {
    ExpenseKey::Transaction(id.into())
}

/// Em Mercado: "t1" de 40 e "t2" de 10. Em Lazer: "e1", de 7, em dinheiro.
fn world() -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1000))],
        vec![
            src_tx("t1", "c", TODAY, dec!(-40), "LOJA"),
            src_tx("t2", "c", TODAY, dec!(-10), "PADARIA"),
            src_tx("in", "c", TODAY, dec!(500), "DEPOSITO"),
            src_tx("sq", "c", TODAY, dec!(-5), "SAQUE 24H"),
        ],
    ));
    app.sync_open_finance(&source).unwrap();
    app.record_cash_expense("e1", TODAY, dec!(7), "Pipoca", "Lazer")
        .unwrap();
    (app, source)
}

/// O total de dezembro, conferido com a soma da lista de gastos.
fn total(app: &App<ManualClock>, name: &str) -> String {
    let listed: rust_decimal::Decimal = app
        .category_expenses(name, "2026-12")
        .unwrap()
        .iter()
        .map(|e| e.amount.parse::<rust_decimal::Decimal>().unwrap())
        .sum();
    let total = app
        .spending_history()
        .unwrap()
        .categories
        .into_iter()
        .find(|c| c.name == name)
        .map_or("0.00".to_owned(), |c| c.totals[3].clone());
    assert_eq!(total, format!("{listed:.2}"), "{name}");
    total
}

#[test]
fn the_expense_moves_to_the_other_category_and_the_limit_stays() {
    let (app, _) = world();
    let before = app.today_limit().unwrap();
    app.change_expense_category(&tx("t1"), "lazer").unwrap();
    assert_eq!(total(&app, "Mercado"), "10.00");
    assert_eq!(total(&app, "Lazer"), "47.00");
    assert!(app.today_limit().unwrap() == before);
    let statement = app.statement(None).unwrap();
    let moved = statement
        .entries
        .iter()
        .find(|e| e.description == "LOJA")
        .unwrap();
    assert_eq!(moved.category, "Lazer", "o nome como a categoria o escreve");
}

#[test]
fn a_cash_expense_moves_too_and_can_come_back() {
    let (app, _) = world();
    let popcorn = ExpenseKey::CashExpense("e1".into());
    app.change_expense_category(&popcorn, "Mercado").unwrap();
    assert_eq!(total(&app, "Mercado"), "57.00");
    assert_eq!(total(&app, "Lazer"), "0.00");
    // Lazer ficou sem gastos, mas continua na lista.
    assert_eq!(app.category_names().unwrap(), ["Lazer", "Mercado"]);
    app.change_expense_category(&popcorn, "Lazer").unwrap();
    assert_eq!(total(&app, "Mercado"), "50.00");
    assert_eq!(total(&app, "Lazer"), "7.00");
}

#[test]
fn the_next_sync_keeps_the_choice() {
    let (app, source) = world();
    app.change_expense_category(&tx("t1"), "Lazer").unwrap();
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Mercado"), "10.00");
    assert_eq!(total(&app, "Lazer"), "47.00");
}

#[test]
fn an_expense_that_becomes_internal_leaves_the_new_category() {
    let (app, source) = world();
    app.change_expense_category(&tx("t1"), "Lazer").unwrap();
    source.set(snapshot(
        vec![src_account("c", dec!(1000)), src_account("d", dec!(1000))],
        vec![src_tx("par", "d", TODAY, dec!(40), "RECEBIDO")],
    ));
    assert_eq!(app.sync_open_finance(&source).unwrap().reclassified, 1);
    assert_eq!(total(&app, "Mercado"), "10.00");
    assert_eq!(total(&app, "Lazer"), "7.00");
}

#[test]
fn a_past_expense_changes_its_own_month_and_the_average() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let lazer = |t| SourceTransaction {
        category: Some("Lazer".into()),
        ..t
    };
    app.sync_open_finance(&FakeSource::new(snapshot(
        vec![src_account("c", dec!(1000))],
        vec![
            src_tx("n1", "c", date!(2026 - 11 - 10), dec!(-100), "A"),
            src_tx("n2", "c", date!(2026 - 11 - 11), dec!(-60), "B"),
            lazer(src_tx("n3", "c", date!(2026 - 11 - 12), dec!(-20), "C")),
        ],
    )))
    .unwrap();
    app.change_expense_category(&tx("n2"), "Lazer").unwrap();
    let rows = app.spending_categories().unwrap();
    let average = |name: &str| {
        rows.iter()
            .find(|r| r.name == name)
            .and_then(|r| r.average.clone())
    };
    assert_eq!(average("Mercado").as_deref(), Some("100.00"));
    assert_eq!(average("Lazer").as_deref(), Some("80.00"));
}

#[test]
fn only_an_expense_and_only_a_valid_category() {
    let (app, _) = world();
    for id in ["in", "sq", "nada", ""] {
        assert_eq!(
            app.change_expense_category(&tx(id), "Lazer").unwrap_err(),
            AppError::UnknownExpense,
            "{id}"
        );
    }
    assert_eq!(
        app.change_expense_category(&ExpenseKey::CashExpense("nada".into()), "Lazer")
            .unwrap_err(),
        AppError::UnknownExpense
    );
    for name in ["", "  ", "a\nb", &"x".repeat(41)] {
        assert_eq!(
            app.change_expense_category(&tx("t1"), name).unwrap_err(),
            AppError::InvalidCategory,
            "{name}"
        );
    }
    assert_eq!(total(&app, "Mercado"), "50.00");
}

#[test]
fn only_expenses_carry_the_key_to_change() {
    let (app, _) = world();
    let statement = app.statement(None).unwrap();
    let keys: Vec<_> = statement
        .entries
        .iter()
        .filter_map(|e| e.expense.clone())
        .collect();
    assert_eq!(keys, [tx("t1"), tx("t2")]);
    let leisure = app.category_expenses("Lazer", "2026-12").unwrap();
    assert_eq!(
        leisure[0].expense,
        Some(ExpenseKey::CashExpense("e1".into()))
    );
}

#[test]
fn two_changes_at_once_count_the_expense_once() {
    for _ in 0..20 {
        let (app, _) = world();
        app.record_cash_expense("e2", TODAY, dec!(1), "Remédio", "Farmácia")
            .unwrap();
        app.dispatch();
        let gate = Barrier::new(2);
        thread::scope(|s| {
            for name in ["Lazer", "Farmácia"] {
                let (app, gate) = (&app, &gate);
                s.spawn(move || {
                    gate.wait();
                    app.change_expense_category(&tx("t1"), name).unwrap();
                });
            }
        });
        let totals = (total(&app, "Lazer"), total(&app, "Farmácia"));
        assert_eq!(total(&app, "Mercado"), "10.00");
        assert!(
            totals == ("47.00".into(), "1.00".into()) || totals == ("7.00".into(), "41.00".into()),
            "{totals:?}"
        );
    }
}

// ---- NC1 e NC2: categorias novas ----

#[test]
fn a_new_name_creates_the_category_with_the_expense_nc1() {
    let (app, source) = world();
    let before = app.today_limit().unwrap();
    app.change_expense_category(&tx("t1"), "  Transporte   público ")
        .unwrap();
    assert_eq!(total(&app, "Transporte público"), "40.00");
    assert_eq!(total(&app, "Mercado"), "10.00");
    assert_eq!(
        app.category_names().unwrap(),
        ["Lazer", "Mercado", "Transporte público"]
    );
    assert!(app.today_limit().unwrap() == before);
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Transporte público"), "40.00");
}

#[test]
fn a_new_name_in_other_letters_is_the_category_that_exists_nc1() {
    let (app, _) = world();
    app.change_expense_category(&tx("t1"), "Transporte público")
        .unwrap();
    app.change_expense_category(&tx("t2"), "TRANSPORTE  público")
        .unwrap();
    assert_eq!(total(&app, "Transporte público"), "50.00");
    assert_eq!(app.category_names().unwrap().len(), 3);
    let written: Vec<_> = app
        .statement(None)
        .unwrap()
        .entries
        .into_iter()
        .filter(|e| ["LOJA", "PADARIA"].contains(&e.description.as_str()))
        .map(|e| e.category)
        .collect();
    assert_eq!(written, ["Transporte público"; 2]);
}

#[test]
fn a_new_name_has_up_to_40_characters_but_an_old_one_may_be_longer_nc2() {
    let (app, _) = world();
    let limit = "é".repeat(40);
    app.change_expense_category(&tx("t1"), &limit).unwrap();
    assert_eq!(total(&app, &limit), "40.00");
    let long = "x".repeat(60);
    app.record_cash_expense("e2", TODAY, dec!(1), "Algo", &long)
        .unwrap();
    app.change_expense_category(&tx("t1"), &long).unwrap();
    assert_eq!(total(&app, &long), "41.00");
}

#[test]
fn an_unknown_expense_does_not_leave_a_category_behind_nc1() {
    let (app, _) = world();
    assert_eq!(
        app.change_expense_category(&tx("nada"), "Nova")
            .unwrap_err(),
        AppError::UnknownExpense
    );
    assert_eq!(app.category_names().unwrap(), ["Lazer", "Mercado"]);
}

#[test]
fn the_same_new_category_created_twice_at_once_is_one_nc1() {
    for _ in 0..20 {
        let (app, _) = world();
        let gate = Barrier::new(2);
        thread::scope(|s| {
            for (id, name) in [("t1", "Livros"), ("t2", "LIVROS")] {
                let (app, gate) = (&app, &gate);
                s.spawn(move || {
                    gate.wait();
                    app.change_expense_category(&tx(id), name).unwrap();
                });
            }
        });
        let names = app.category_names().unwrap();
        let books: Vec<_> = names
            .iter()
            .filter(|n| n.to_lowercase() == "livros")
            .collect();
        assert_eq!(books.len(), 1, "{names:?}");
        assert_eq!(total(&app, books[0]), "50.00");
    }
}

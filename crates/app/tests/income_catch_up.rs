//! Receita esperada cadastrada depois do depósito já importado (IR1–IR4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::App;
use common::*;
use rust_decimal_macros::dec;
use time::macros::date;

fn received(app: &App<ManualClock>, id: &str) -> bool {
    app.expected_incomes()
        .unwrap()
        .iter()
        .find(|i| i.id == id)
        .unwrap()
        .received
}

fn synced(txs: Vec<ingestion::SourceTransaction>) -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(6000))], txs));
    app.sync_open_finance(&source).unwrap();
    app
}

#[test]
fn a_salary_already_imported_is_found_when_the_income_is_registered() {
    let app = synced(vec![src_tx(
        "sal",
        "c",
        date!(2026 - 12 - 05),
        dec!(4000),
        "PIX ACME LTDA",
    )]);
    app.register_expected_income("salario", "Salário", dec!(4000), 5, Some("acme"))
        .unwrap();
    assert!(received(&app, "salario"));
    assert_eq!(app.limit_breakdown().unwrap().pending_income, "0.00");
}

#[test]
fn the_first_part_does_not_mark_the_second_income() {
    let app = synced(vec![src_tx(
        "p1",
        "c",
        date!(2026 - 12 - 05),
        dec!(2000),
        "PIX ACME LTDA",
    )]);
    app.register_expected_income("adiantamento", "Adiantamento", dec!(2000), 5, Some("acme"))
        .unwrap();
    app.register_expected_income("saldo", "Saldo", dec!(3000), 20, Some("acme"))
        .unwrap();
    assert!(received(&app, "adiantamento"));
    assert!(!received(&app, "saldo"));
}

#[test]
fn a_salary_from_last_month_is_not_used() {
    let app = synced(vec![src_tx(
        "old",
        "c",
        date!(2026 - 11 - 28),
        dec!(4000),
        "PIX ACME LTDA",
    )]);
    app.register_expected_income("salario", "Salário", dec!(4000), 5, Some("acme"))
        .unwrap();
    assert!(!received(&app, "salario"));
}

#[test]
fn an_outflow_with_the_keyword_is_not_income() {
    let app = synced(vec![src_tx(
        "out",
        "c",
        date!(2026 - 12 - 05),
        dec!(-4000),
        "PIX ACME LTDA",
    )]);
    app.register_expected_income("salario", "Salário", dec!(4000), 5, Some("acme"))
        .unwrap();
    assert!(!received(&app, "salario"));
}

//! As regras de categoria por nome, da tela ao total da categoria (RN1–RN4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, AppError, ExpenseKey};
use common::*;
use ingestion::{SourceCard, SourceInstallment, SourceSnapshot, SourceTransaction};
use rust_decimal_macros::dec;
use time::macros::date;

const NOVEMBER: time::Date = date!(2026 - 11 - 10);

fn lazer(t: SourceTransaction) -> SourceTransaction {
    SourceTransaction {
        category: Some("Lazer".into()),
        ..t
    }
}

fn purchases() -> Vec<SourceTransaction> {
    vec![
        src_tx("t1", "c", TODAY, dec!(-40), "SUPER ESTACAO"),
        src_tx("t2", "c", NOVEMBER, dec!(-30), "Super Estação"),
        src_tx("p1", "c", TODAY, dec!(-5), "PIX ENVIADO"),
        src_tx("p2", "c", TODAY, dec!(-6), "PIX ENVIADO"),
        lazer(src_tx("l", "c", TODAY, dec!(-1), "CINEMA")),
    ]
}

fn with(transactions: Vec<SourceTransaction>) -> SourceSnapshot {
    snapshot(vec![src_account("c", dec!(1000))], transactions)
}

fn world() -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with(purchases()));
    app.sync_open_finance(&source).unwrap();
    (app, source)
}

fn tx(id: &str) -> ExpenseKey {
    ExpenseKey::Transaction(id.into())
}

fn total(app: &App<ManualClock>, name: &str, month: usize) -> String {
    let history = app.spending_history().unwrap();
    let found = history.categories.iter().find(|c| c.name == name);
    found.map_or("0.00".to_owned(), |c| c.totals[month].clone())
}

fn rules(app: &App<ManualClock>) -> Vec<(String, String)> {
    let list = app.category_rules().unwrap();
    list.into_iter().map(|r| (r.name, r.category)).collect()
}

const NOV: usize = 2;
const DEC: usize = 3;
const JAN: usize = 4;

#[test]
fn changing_one_purchase_moves_the_others_and_the_next_ones() {
    let (app, source) = world();
    let limit = app.today_limit().unwrap();
    app.change_expense_category(&tx("t1"), "lazer").unwrap();
    assert_eq!(rules(&app), [("SUPER ESTACAO".into(), "Lazer".into())]);
    assert_eq!(total(&app, "Lazer", DEC), "41.00");
    assert_eq!(total(&app, "Lazer", NOV), "30.00");
    assert_eq!(total(&app, "Mercado", NOV), "0.00");
    assert!(app.today_limit().unwrap() == limit);

    let mut more = purchases();
    more.push(src_tx("t3", "c", TODAY, dec!(-9), "SUPER ESTACAO"));
    source.set(with(more));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Lazer", DEC), "50.00");
}

#[test]
fn a_pix_or_a_cash_expense_changes_alone() {
    let (app, _) = world();
    app.record_cash_expense("e1", TODAY, dec!(7), "CINEMA", "Mercado")
        .unwrap();
    app.change_expense_category(&tx("p1"), "Lazer").unwrap();
    assert_eq!(total(&app, "Lazer", DEC), "6.00");
    app.change_expense_category(&ExpenseKey::CashExpense("e1".into()), "Lazer")
        .unwrap();
    assert_eq!(total(&app, "Lazer", DEC), "13.00");
    assert!(rules(&app).is_empty());
}

#[test]
fn the_views_say_how_far_the_change_goes() {
    let (app, _) = world();
    app.record_cash_expense("e1", TODAY, dec!(7), "FEIRA", "Mercado")
        .unwrap();
    let list = app.category_expenses("Mercado", "2026-12").unwrap();
    let names: Vec<_> = list
        .iter()
        .map(|e| (e.description.as_deref().unwrap(), e.rule_name.as_deref()))
        .collect();
    assert_eq!(
        names,
        [
            ("SUPER ESTACAO", Some("SUPER ESTACAO")),
            ("FEIRA", None),
            ("PIX ENVIADO", None),
            ("PIX ENVIADO", None),
        ]
    );
    let statement = app.statement(None).unwrap().entries;
    let of = |d: &str| {
        let found = statement.iter().find(|e| e.description == d).unwrap();
        found.rule_name.clone()
    };
    assert_eq!(of("SUPER ESTACAO").as_deref(), Some("SUPER ESTACAO"));
    assert_eq!(of("PIX ENVIADO"), None);
}

#[test]
fn a_rule_can_be_created_changed_and_removed() {
    let (app, source) = world();
    app.set_category_rule("super estação", "Lazer").unwrap();
    assert_eq!(total(&app, "Lazer", DEC), "41.00");
    app.set_category_rule("SUPER ESTACAO", "Mercado").unwrap();
    assert_eq!(rules(&app), [("super estação".into(), "Mercado".into())]);
    assert_eq!(total(&app, "Lazer", DEC), "1.00");

    app.set_category_rule("SUPER ESTACAO", "Lazer").unwrap();
    app.remove_category_rule("super estação").unwrap();
    app.remove_category_rule("super estação").unwrap();
    assert!(rules(&app).is_empty());
    let mut more = purchases();
    more.push(src_tx("t3", "c", TODAY, dec!(-9), "SUPER ESTACAO"));
    source.set(with(more));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Lazer", DEC), "41.00", "as antigas ficam");
    assert_eq!(total(&app, "Mercado", DEC), "20.00", "a nova, não");
}

#[test]
fn an_invalid_rule_is_refused_and_nothing_changes() {
    let (app, _) = world();
    for name in ["", "PIX ENVIADO", "02/03"] {
        assert_eq!(
            app.set_category_rule(name, "Lazer").unwrap_err(),
            AppError::InvalidCategoryRule,
            "{name}"
        );
    }
    assert_eq!(
        app.set_category_rule("SUPER ESTACAO", " ").unwrap_err(),
        AppError::InvalidCategory
    );
    assert!(rules(&app).is_empty());
}

#[test]
fn the_rule_also_reaches_future_installments() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let installment = SourceInstallment {
        date: date!(2027 - 01 - 10),
        amount: dec!(-50),
        currency: "BRL".into(),
        description: "TENIS 2/3".into(),
        category: Some("Mercado".into()),
    };
    let mut data = with(vec![
        src_tx("t", "c", TODAY, dec!(-50), "TENIS 1/3"),
        lazer(src_tx("l", "c", TODAY, dec!(-1), "CINEMA")),
    ]);
    data.cards.push(SourceCard {
        id: "n".into(),
        name: "Cartão".into(),
        open_bill: dec!(50),
        currency: "BRL".into(),
        future_installments: vec![installment],
    });
    app.sync_open_finance(&FakeSource::new(data)).unwrap();
    app.change_expense_category(&tx("t"), "Lazer").unwrap();
    assert_eq!(total(&app, "Lazer", JAN), "50.00");
    assert_eq!(total(&app, "Mercado", JAN), "0.00");
    assert_eq!(app.category_expenses("Lazer", "2027-01").unwrap().len(), 1);
}

// ---- NC1 e NC2: regra com uma categoria nova ----

#[test]
fn a_rule_creates_the_category_and_moves_the_purchases_nc1() {
    let (app, _) = world();
    app.set_category_rule("Super Estação", "Feira").unwrap();
    assert_eq!(total(&app, "Feira", DEC), "40.00");
    assert_eq!(total(&app, "Feira", NOV), "30.00");
}

#[test]
fn the_category_of_a_rule_is_offered_before_the_first_expense_nc2() {
    let (app, _) = world();
    app.set_category_rule("CADEIRA", "Eletrônicos").unwrap();
    assert_eq!(
        app.category_names().unwrap(),
        ["Eletrônicos", "Lazer", "Mercado"]
    );
    app.set_category_rule("NOTEBOOK", "eletrônicos").unwrap();
    assert_eq!(
        rules(&app),
        [
            ("CADEIRA".into(), "Eletrônicos".into()),
            ("NOTEBOOK".into(), "Eletrônicos".into())
        ]
    );
    assert_eq!(app.category_names().unwrap().len(), 3);
}

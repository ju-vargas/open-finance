//! O extrato das contas e dos cartões (EX1–EX3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, StatementEntryView, StatementMark, StatementView};
use common::*;
use ingestion::{SourceCard, SourceSnapshot, SourceTransaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::{date, datetime};

fn card_tx(id: &str, on: Date, amount: Decimal, desc: &str) -> SourceTransaction {
    SourceTransaction {
        account_id: None,
        card_id: Some("nu".into()),
        ..src_tx(id, "", on, amount, desc)
    }
}

fn world(transactions: Vec<SourceTransaction>) -> SourceSnapshot {
    SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Cartão Nu".into(),
            open_bill: dec!(100),
            currency: "BRL".into(),
            future_installments: vec![],
        }],
        ..snapshot(vec![src_account("c", dec!(1000))], transactions)
    }
}

fn synced(transactions: Vec<SourceTransaction>) -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.sync_open_finance(&FakeSource::new(world(transactions)))
        .unwrap();
    app
}

fn descriptions(view: &StatementView) -> Vec<&str> {
    view.entries
        .iter()
        .map(|e| e.description.as_str())
        .collect()
}

fn entry<'a>(view: &'a StatementView, description: &str) -> &'a StatementEntryView {
    view.entries
        .iter()
        .find(|e| e.description == description)
        .unwrap()
}

#[test]
fn an_empty_app_has_the_months_and_nothing_else() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let view = app.statement(None).unwrap();
    assert_eq!(view.months, ["2026-09", "2026-10", "2026-11", "2026-12"]);
    assert_eq!(view.month, "2026-12");
    assert!(view.sources.is_empty());
    assert!(view.entries.is_empty());
    assert!(view.bank_updated_at.is_none());
}

#[test]
fn account_and_card_entries_come_together_from_the_newest() {
    let view = synced(vec![
        src_tx("t1", "c", date!(2026 - 12 - 01), dec!(-40), "PADARIA"),
        card_tx("t2", date!(2026 - 12 - 17), dec!(-89.9), "LIVRARIA"),
        src_tx("t3", "c", date!(2026 - 12 - 05), dec!(5000), "SALARIO"),
        src_tx("t4", "c", date!(2026 - 11 - 30), dec!(-1), "NOVEMBRO"),
    ])
    .statement(None)
    .unwrap();
    assert_eq!(descriptions(&view), ["LIVRARIA", "SALARIO", "PADARIA"]);
    let book = entry(&view, "LIVRARIA");
    assert_eq!(book.day, 17);
    assert_eq!(book.amount, "-89.90");
    assert_eq!(book.category, "Mercado");
    let source = |id: &str| view.sources.iter().find(|s| s.id == id).unwrap();
    assert!(source(&book.source).is_card);
    assert_eq!(source(&book.source).name, "Cartão Nu");
    let bakery = entry(&view, "PADARIA");
    assert!(!source(&bakery.source).is_card);
    assert_eq!(source(&bakery.source).name, "Conta c");
}

#[test]
fn an_account_and_a_card_with_the_same_id_stay_apart() {
    let mut card = card_tx("t2", date!(2026 - 12 - 02), dec!(-2), "NO CARTAO");
    card.card_id = Some("c".into());
    let mut snap = world(vec![
        src_tx("t1", "c", date!(2026 - 12 - 01), dec!(-1), "NA CONTA"),
        card,
    ]);
    snap.cards[0].id = "c".into();
    let app = App::in_memory(ManualClock::at(TODAY));
    app.sync_open_finance(&FakeSource::new(snap)).unwrap();
    let view = app.statement(None).unwrap();
    assert_eq!(view.sources.len(), 2);
    assert_ne!(
        entry(&view, "NA CONTA").source,
        entry(&view, "NO CARTAO").source
    );
}

#[test]
fn what_is_not_an_expense_is_listed_and_marked() {
    let view = synced(vec![
        src_tx("t1", "c", date!(2026 - 12 - 01), dec!(-40), "PADARIA"),
        src_tx("t2", "c", date!(2026 - 12 - 02), dec!(5000), "SALARIO"),
        src_tx("t3", "c", date!(2026 - 12 - 03), dec!(-900), "PAG FATURA"),
        src_tx("t4", "c", date!(2026 - 12 - 04), dec!(-50), "SAQUE 24H"),
        card_tx("t5", date!(2026 - 12 - 05), dec!(900), "PAGAMENTO"),
    ])
    .statement(None)
    .unwrap();
    for (description, mark) in [
        ("PADARIA", StatementMark::Expense),
        ("SALARIO", StatementMark::Inflow),
        ("PAG FATURA", StatementMark::Internal),
        ("SAQUE 24H", StatementMark::Withdrawal),
        ("PAGAMENTO", StatementMark::Internal),
    ] {
        assert_eq!(entry(&view, description).mark, mark, "{description}");
    }
}

#[test]
fn a_past_month_shows_its_own_entries_and_every_source() {
    let app = synced(vec![
        src_tx("t1", "c", date!(2026 - 11 - 01), dec!(-1), "PRIMEIRO DIA"),
        src_tx("t2", "c", date!(2026 - 11 - 30), dec!(-1), "ULTIMO DIA"),
        card_tx("t3", date!(2026 - 12 - 01), dec!(-1), "DEZEMBRO"),
    ]);
    let view = app.statement(Some("2026-11")).unwrap();
    assert_eq!(view.month, "2026-11");
    assert_eq!(descriptions(&view), ["ULTIMO DIA", "PRIMEIRO DIA"]);
    assert_eq!(view.sources.len(), 2, "o filtro não muda com o mês");
}

#[test]
fn a_month_outside_the_list_falls_back_to_this_one() {
    let app = synced(vec![card_tx("t1", TODAY, dec!(-1), "HOJE")]);
    for month in ["x", "2026-08", "2027-01"] {
        assert_eq!(app.statement(Some(month)).unwrap().month, "2026-12");
    }
}

#[test]
fn the_bank_date_is_kept_until_a_newer_one_arrives() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let mut snap = world(vec![]);
    snap.updated_at = Some(datetime!(2026-12-17 10:05 UTC));
    app.sync_open_finance(&FakeSource::new(snap)).unwrap();
    let shown = |app: &App<ManualClock>| app.statement(None).unwrap().bank_updated_at;
    assert_eq!(shown(&app), Some(datetime!(2026-12-17 10:05)));
    app.sync_open_finance(&FakeSource::new(world(vec![])))
        .unwrap();
    assert_eq!(shown(&app), Some(datetime!(2026-12-17 10:05)));
}

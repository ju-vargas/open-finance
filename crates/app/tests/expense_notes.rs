//! A nota do gasto e a troca de uma compra só, da tela ao total (NG1–NG3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, AppError, CategoryExpenseView, ExpenseKey, StatementEntryView};
use common::*;
use ingestion::SourceTransaction;
use rust_decimal_macros::dec;

fn purchases() -> Vec<SourceTransaction> {
    vec![
        src_tx("a1", "c", TODAY, dec!(-40), "AMAZON"),
        src_tx("a2", "c", TODAY, dec!(-30), "AMAZON"),
        src_tx("p", "c", TODAY, dec!(-5), "PIX ENVIADO"),
        src_tx("in", "c", TODAY, dec!(500), "DEPOSITO"),
        src_tx("sq", "c", TODAY, dec!(-5), "SAQUE 24H"),
    ]
}

fn world() -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(1000))], purchases()));
    app.sync_open_finance(&source).unwrap();
    app.record_cash_expense("e1", TODAY, dec!(7), "Feira", "Lazer")
        .unwrap();
    (app, source)
}

fn tx(id: &str) -> ExpenseKey {
    ExpenseKey::Transaction(id.into())
}

fn cash(id: &str) -> ExpenseKey {
    ExpenseKey::CashExpense(id.into())
}

fn in_statement(app: &App<ManualClock>, id: &str) -> StatementEntryView {
    let entries = app.statement(None).unwrap().entries;
    entries
        .into_iter()
        .find(|e| e.expense == Some(tx(id)))
        .unwrap()
}

fn in_category(app: &App<ManualClock>, name: &str, key: &ExpenseKey) -> CategoryExpenseView {
    let list = app.category_expenses(name, "2026-12").unwrap();
    list.into_iter()
        .find(|e| e.expense.as_ref() == Some(key))
        .unwrap()
}

fn total(app: &App<ManualClock>, name: &str) -> String {
    let history = app.spending_history().unwrap();
    let found = history.categories.iter().find(|c| c.name == name);
    found.map_or("0.00".to_owned(), |c| c.totals[3].clone())
}

#[test]
fn a_note_shows_in_both_lists_only_on_that_purchase_ng1() {
    let (app, source) = world();
    let before = app.today_limit().unwrap();
    app.annotate_expense(&tx("a1"), "  fone ").unwrap();
    let shown = in_statement(&app, "a1");
    assert_eq!(shown.note.as_deref(), Some("fone"));
    assert_eq!(shown.description, "AMAZON");
    assert_eq!(in_statement(&app, "a2").note, None);
    let listed = in_category(&app, "Mercado", &tx("a1"));
    assert_eq!(listed.note.as_deref(), Some("fone"));

    app.sync_open_finance(&source).unwrap();
    assert_eq!(in_statement(&app, "a1").note.as_deref(), Some("fone"));
    assert_eq!(total(&app, "Mercado"), "75.00");
    assert!(app.today_limit().unwrap() == before);
}

#[test]
fn a_note_can_be_changed_and_erased_ng1() {
    let (app, _) = world();
    for (typed, kept) in [
        ("fone", Some("fone")),
        ("livro", Some("livro")),
        (" ", None),
    ] {
        app.annotate_expense(&tx("a1"), typed).unwrap();
        assert_eq!(in_statement(&app, "a1").note.as_deref(), kept);
    }
}

#[test]
fn a_cash_expense_takes_a_note_too_ng1() {
    let (app, _) = world();
    app.annotate_expense(&cash("e1"), "banana").unwrap();
    let listed = in_category(&app, "Lazer", &cash("e1"));
    assert_eq!(listed.note.as_deref(), Some("banana"));
}

#[test]
fn an_invalid_note_or_expense_is_refused_ng3() {
    let (app, _) = world();
    app.annotate_expense(&tx("a1"), &"é".repeat(100)).unwrap();
    for key in [tx("a1"), cash("e1")] {
        for note in ["é".repeat(101), "a\nb".to_owned()] {
            assert_eq!(
                app.annotate_expense(&key, &note).unwrap_err(),
                AppError::InvalidNote
            );
        }
    }
    assert_eq!(in_statement(&app, "a1").note, Some("é".repeat(100)));
    for key in [tx("in"), tx("sq"), tx("nada"), cash("nada"), tx("")] {
        assert_eq!(
            app.annotate_expense(&key, "x").unwrap_err(),
            AppError::UnknownExpense,
            "{key:?}"
        );
    }
}

#[test]
fn only_this_purchase_changes_and_no_rule_is_made_ng2() {
    let (app, source) = world();
    app.change_only_this_expense(&tx("a1"), "Livros").unwrap();
    assert!(app.category_rules().unwrap().is_empty());
    assert_eq!(total(&app, "Livros"), "40.00");
    assert_eq!(total(&app, "Mercado"), "35.00");
    assert!(in_statement(&app, "a1").has_own_category);
    assert!(in_category(&app, "Livros", &tx("a1")).has_own_category);
    assert!(!in_statement(&app, "a2").has_own_category);

    app.change_expense_category(&tx("a2"), "Eletrônicos")
        .unwrap();
    app.set_category_rule("AMAZON", "Lazer").unwrap();
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Livros"), "40.00");
    assert_eq!(total(&app, "Lazer"), "37.00");
}

#[test]
fn a_purchase_already_moved_by_a_rule_can_leave_it_ng2() {
    let (app, source) = world();
    app.change_expense_category(&tx("a1"), "Eletrônicos")
        .unwrap();
    app.change_only_this_expense(&tx("a1"), "Livros").unwrap();
    app.sync_open_finance(&source).unwrap();
    assert_eq!(total(&app, "Livros"), "40.00");
    assert_eq!(total(&app, "Eletrônicos"), "30.00");
    assert_eq!(app.category_rules().unwrap()[0].category, "Eletrônicos");
}

#[test]
fn the_same_category_still_protects_the_purchase_ng3() {
    let (app, _) = world();
    app.change_only_this_expense(&tx("a1"), "Mercado").unwrap();
    app.change_expense_category(&tx("a2"), "Livros").unwrap();
    assert_eq!(total(&app, "Mercado"), "45.00");
    assert_eq!(total(&app, "Livros"), "30.00");
}

#[test]
fn choosing_all_purchases_puts_it_back_under_the_rule_ng2() {
    let (app, _) = world();
    app.change_only_this_expense(&tx("a1"), "Livros").unwrap();
    app.change_expense_category(&tx("a1"), "Livros").unwrap();
    assert!(!in_statement(&app, "a1").has_own_category);
    assert_eq!(total(&app, "Livros"), "70.00");
    app.set_category_rule("AMAZON", "Lazer").unwrap();
    assert_eq!(total(&app, "Livros"), "0.00");
}

#[test]
fn a_note_and_a_change_at_the_same_time_are_both_kept_ng1() {
    let (app, _) = world();
    let gate = std::sync::Barrier::new(2);
    // Cada lado só grava o seu campo: depois de gravar, tem de ler o que pôs.
    std::thread::scope(|s| {
        s.spawn(|| {
            gate.wait();
            for i in 0..500 {
                let note = format!("nota {i}");
                app.annotate_expense(&tx("a1"), &note).unwrap();
                assert_eq!(in_statement(&app, "a1").note, Some(note));
            }
        });
        s.spawn(|| {
            gate.wait();
            for i in 0..500 {
                let name = ["Livros", "Lazer"][i % 2];
                app.change_only_this_expense(&tx("a1"), name).unwrap();
                assert_eq!(in_statement(&app, "a1").category, name);
            }
        });
    });
}

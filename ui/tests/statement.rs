//! Os textos e o filtro do extrato (EX1–EX3).
#![allow(clippy::unwrap_used)]

use app::{StatementEntryView, StatementMark, StatementView};
use time::macros::datetime;
use ui::statement::{bank_date_text, entries_of, mark_label, signed_amount, statement_summary};

fn entry(source: &str, amount: &str, mark: StatementMark) -> StatementEntryView {
    StatementEntryView {
        expense: None,
        rule_name: None,
        note: None,
        has_own_category: false,
        source: source.into(),
        day: 3,
        description: "X".into(),
        category: "Mercado".into(),
        amount: amount.into(),
        mark,
    }
}

fn view() -> StatementView {
    StatementView {
        months: vec!["2026-12".into()],
        month: "2026-12".into(),
        sources: vec![],
        entries: vec![
            entry("account:c", "-10.50", StatementMark::Expense),
            entry("card:n", "-1000.00", StatementMark::Expense),
            entry("account:c", "-900.00", StatementMark::Internal),
            entry("account:c", "-50.00", StatementMark::Withdrawal),
            entry("account:c", "5000.00", StatementMark::Inflow),
        ],
        bank_updated_at: None,
    }
}

#[test]
fn the_total_has_only_the_expenses() {
    assert_eq!(
        statement_summary(&entries_of(&view(), None), "2026-12"),
        "5 lançamentos em dezembro, R$ 1.010,50 em gastos"
    );
    assert_eq!(
        statement_summary(&entries_of(&view(), Some("card:n")), "2026-12"),
        "1 lançamento em dezembro, R$ 1.000,00 em gastos"
    );
    assert_eq!(
        statement_summary(&entries_of(&view(), Some("card:x")), "2026-12"),
        "0 lançamentos em dezembro, R$ 0,00 em gastos"
    );
}

#[test]
fn only_what_is_not_an_expense_has_a_label() {
    assert_eq!(mark_label(StatementMark::Expense), None);
    for mark in [StatementMark::Internal, StatementMark::Withdrawal] {
        assert!(
            mark_label(mark)
                .unwrap()
                .to_lowercase()
                .contains("não conta como gasto")
        );
    }
    assert_eq!(mark_label(StatementMark::Inflow), Some("Entrada"));
}

#[test]
fn an_inflow_has_a_plus_sign() {
    assert_eq!(signed_amount("-89.90"), "R$ 89,90");
    assert_eq!(signed_amount("5000.00"), "+R$ 5.000,00");
}

#[test]
fn the_bank_date_says_the_day_and_the_hour() {
    assert!(
        bank_date_text(datetime!(2026-12-07 09:05))
            .starts_with("Dados do banco de 07/12 às 09:05.")
    );
}

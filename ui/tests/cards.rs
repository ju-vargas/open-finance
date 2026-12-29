//! Os textos da aba Cartão (BC6).
#![allow(clippy::unwrap_used)]

use time::macros::date;
use ui::cards::{billing_days, day_month, days_left, installment_note};

#[test]
fn both_days_are_needed_and_must_be_from_1_to_31() {
    assert_eq!(billing_days("4", " 10 "), Some((4, 10)));
    for (closing, due) in [("", "10"), ("4", ""), ("0", "10"), ("4", "32"), ("x", "10")] {
        assert_eq!(billing_days(closing, due), None, "{closing} {due}");
    }
}

#[test]
fn dates_name_the_month() {
    assert_eq!(day_month(date!(2027 - 01 - 04)), "4 de janeiro");
    assert_eq!(day_month(date!(2027 - 03 - 01)), "1º de março");
}

#[test]
fn the_closing_day_itself_no_longer_counts() {
    let closing = date!(2027 - 01 - 04);
    assert_eq!(
        days_left(date!(2026 - 12 - 28), closing),
        "Faltam 7 dias, com hoje"
    );
    assert_eq!(
        days_left(date!(2027 - 01 - 03), closing),
        "Hoje é o último dia"
    );
}

#[test]
fn an_installment_says_if_it_was_already_charged() {
    let day = date!(2027 - 01 - 12);
    assert_eq!(installment_note(day, true), "Lançada em 12 de janeiro");
    assert_eq!(installment_note(day, false), "Entra em 12 de janeiro");
}

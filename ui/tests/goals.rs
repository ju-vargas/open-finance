//! A lógica das telas de caixinhas, contas fixas e empates (UI19–UI22).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::str::FromStr;

use app::{GoalCandidateKind, GoalCandidateView, SavingsBoxStatusView};
use rust_decimal::Decimal;
use time::macros::date;
use ui::goals::{
    box_status_text, candidate_label, day_text, deadline_month, deadline_text, parse_day,
    parse_month, progress_percent, signed_yield, status_label, suggestion_detail,
};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

#[test]
fn the_deadline_month_ends_on_its_last_day() {
    assert_eq!(parse_month("2027-06"), Some(date!(2027 - 06 - 30)));
    assert_eq!(parse_month("2028-02"), Some(date!(2028 - 02 - 29)));
    assert_eq!(parse_month("2027-02"), Some(date!(2027 - 02 - 28)));
    assert_eq!(parse_month("2027-12"), Some(date!(2027 - 12 - 31)));
    for bad in [
        "",
        "2027",
        "2027-13",
        "2027-00",
        "27-06",
        "2027-6",
        "2027-06-30",
        "abcd-ef",
        "2027-0a",
    ] {
        assert_eq!(parse_month(bad), None, "{bad}");
    }
}

#[test]
fn the_deadline_is_shown_as_month_and_year() {
    assert_eq!(deadline_text("2027-06-30"), "06/2027");
    assert_eq!(deadline_month("2027-06-30"), "2027-06");
    assert_eq!(deadline_text("x"), "x");
    assert_eq!(deadline_month("x"), "");
}

#[test]
fn days_are_optional_and_between_1_and_31() {
    assert_eq!(parse_day(""), Ok(None));
    assert_eq!(parse_day("  "), Ok(None));
    assert_eq!(parse_day("1"), Ok(Some(1)));
    assert_eq!(parse_day(" 31 "), Ok(Some(31)));
    for bad in ["0", "32", "-1", "x", "1.5", "300"] {
        assert!(parse_day(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_loss_is_a_negative_yield() {
    assert_eq!(signed_yield(dec("12.34"), false), dec("12.34"));
    assert_eq!(signed_yield(dec("12.34"), true), dec("-12.34"));
}

#[test]
fn each_status_has_its_own_label() {
    let all = [
        SavingsBoxStatusView::InProgress,
        SavingsBoxStatusView::FulfilledThisMonth,
        SavingsBoxStatusView::DeadlinePassed,
        SavingsBoxStatusView::Concluded,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for s in all {
        assert!(seen.insert(status_label(s)));
    }
    assert_eq!(
        status_label(SavingsBoxStatusView::FulfilledThisMonth),
        "aporte do mês cumprido"
    );
}

#[test]
fn a_candidate_says_what_the_choice_does() {
    let c = |kind, name: &str| GoalCandidateView {
        kind,
        id: "x".into(),
        name: name.into(),
    };
    assert_eq!(
        candidate_label(&c(GoalCandidateKind::FixedBill, "Luz")),
        "Conta Luz"
    );
    assert_eq!(
        candidate_label(&c(GoalCandidateKind::Contribution, "Viagem")),
        "Aporte em Viagem"
    );
    assert_eq!(
        candidate_label(&c(GoalCandidateKind::Withdrawal, "Viagem")),
        "Resgate de Viagem"
    );
}

#[test]
fn the_transaction_date_is_shown_the_brazilian_way() {
    assert_eq!(day_text("2026-12-20"), "20/12/2026");
    assert_eq!(day_text("2026-12"), "2026-12");
    assert_eq!(day_text("x"), "x");
}

#[test]
fn a_suggestion_says_how_much_when_and_for_how_long() {
    let s = app::SuggestedFixedBillView {
        key: "LUZ ENEL".into(),
        description: "LUZ ENEL 12/2026".into(),
        amount: "1142.86".into(),
        day: 20,
        match_keyword: Some("LUZ ENEL".into()),
        months: 3,
    };
    assert_eq!(
        suggestion_detail(&s),
        "R$ 1.142,86, por volta do dia 20, há 3 meses seguidos"
    );
}

#[test]
fn a_missed_contribution_replaces_the_status() {
    use app::SavingsBoxStatusView::InProgress;
    assert_eq!(box_status_text(InProgress, false), "em andamento");
    assert_eq!(box_status_text(InProgress, true), "aporte do mês perdido");
}

#[test]
fn progress_rounds_down_and_stays_between_0_and_100_nb5() {
    for (saved, goal, expected) in [
        ("0.00", "1000.00", 0),
        ("600.00", "1000.00", 60),
        ("999.99", "1000.00", 99),
        ("1000.00", "1000.00", 100),
        ("2500.00", "1000.00", 100),
        ("-10.00", "1000.00", 0),
        ("10.00", "0.00", 0),
        ("x", "1000.00", 0),
    ] {
        assert_eq!(progress_percent(saved, goal), expected, "{saved} de {goal}");
    }
}

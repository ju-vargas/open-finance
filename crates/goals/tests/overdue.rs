//! Conta atrasada e aporte perdido (G5, OV1–OV5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{GoalsEvent, MatchKind, SavingsBox, YearMonth};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

const DEFAULT_DAY: u8 = 10;

fn overdue(month: YearMonth) -> GoalsEvent {
    GoalsEvent::FixedBillOverdue {
        fixed_bill_id: bill_id("aluguel"),
        occurred_on: NOW,
        month,
    }
}

fn missed(month: YearMonth) -> GoalsEvent {
    GoalsEvent::ContributionMissed {
        savings_box_id: box_id("viagem"),
        occurred_on: NOW,
        month,
    }
}

// ---- Conta atrasada (OV1): aluguel vence no dia 5 ----

fn checked_rent(today: Date) -> Vec<GoalsEvent> {
    let mut b = rent();
    b.take_events();
    b.check_overdue(today, NOW);
    b.take_events()
}

#[test]
fn a_bill_is_not_overdue_until_two_days_after_its_due_day() {
    assert!(checked_rent(date!(2026 - 12 - 05)).is_empty());
    assert!(checked_rent(date!(2026 - 12 - 07)).is_empty());
}

#[test]
fn an_unpaid_bill_is_overdue_three_days_after_its_due_day() {
    assert_eq!(
        checked_rent(date!(2026 - 12 - 08)),
        vec![overdue(december())]
    );
}

#[test]
fn a_bill_is_overdue_once_per_month() {
    let mut b = rent();
    b.check_overdue(date!(2026 - 12 - 08), NOW);
    b.take_events();
    b.check_overdue(date!(2026 - 12 - 09), NOW);
    assert!(b.take_events().is_empty());
    assert!(b.is_overdue_in(december()));
    b.check_overdue(date!(2027 - 01 - 08), NOW);
    assert_eq!(b.take_events(), vec![overdue(january())]);
}

#[test]
fn a_paid_bill_is_never_overdue() {
    let mut b = rent();
    b.mark_paid(december(), tx("t1"), NOW).unwrap();
    b.take_events();
    b.check_overdue(date!(2026 - 12 - 20), NOW);
    assert!(b.take_events().is_empty());
    assert!(!b.is_overdue_in(december()));
}

#[test]
fn a_removed_bill_is_never_overdue() {
    let mut b = rent();
    b.remove(NOW).unwrap();
    b.take_events();
    b.check_overdue(date!(2026 - 12 - 20), NOW);
    assert!(b.take_events().is_empty());
}

#[test]
fn a_bill_due_at_the_end_of_the_month_is_not_overdue_in_it() {
    let mut b =
        goals::FixedBill::register(bill_id("aluguel"), bill_details(dec!(10), 29), NOW).unwrap();
    b.take_events();
    b.check_overdue(date!(2026 - 12 - 31), NOW);
    assert!(b.take_events().is_empty());
}

#[test]
fn the_overdue_months_survive_a_snapshot() {
    let mut b = rent();
    b.check_overdue(date!(2026 - 12 - 08), NOW);
    let restored = goals::FixedBill::restore(b.snapshot()).unwrap();
    assert!(restored.is_overdue_in(december()));
}

// ---- Aporte perdido (OV2, OV3) ----

/// Viagem: R$ 1.200,00 até junho de 2027, criada em `created`.
fn trip_created(created: Date, day: Option<u8>) -> SavingsBox {
    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.contribution_day = day;
    let mut b = SavingsBox::create(box_id("viagem"), d, brl(Decimal::ZERO), created, NOW).unwrap();
    b.take_events();
    b
}

fn checked(mut b: SavingsBox, today: Date) -> Vec<GoalsEvent> {
    b.check_contribution(today, DEFAULT_DAY, NOW);
    b.take_events()
}

#[test]
fn the_contribution_is_missed_the_day_after_the_default_day() {
    let early = date!(2026 - 12 - 01);
    assert!(checked(trip_created(early, None), date!(2026 - 12 - 10)).is_empty());
    assert_eq!(
        checked(trip_created(early, None), date!(2026 - 12 - 11)),
        vec![missed(december())]
    );
}

#[test]
fn the_boxs_own_day_wins_over_the_default() {
    let early = date!(2026 - 12 - 01);
    assert!(checked(trip_created(early, Some(15)), date!(2026 - 12 - 15)).is_empty());
    assert_eq!(
        checked(trip_created(early, Some(15)), date!(2026 - 12 - 16)),
        vec![missed(december())]
    );
}

#[test]
fn a_fulfilled_month_is_not_missed() {
    let mut b = trip_created(date!(2026 - 12 - 01), None);
    let monthly = b.monthly_contribution();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 09),
        monthly,
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.take_events();
    assert!(checked(b, date!(2026 - 12 - 11)).is_empty());
}

#[test]
fn a_partial_contribution_is_still_missed() {
    let mut b = trip_created(date!(2026 - 12 - 01), None);
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 09),
        brl(dec!(10)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.take_events();
    assert_eq!(checked(b, date!(2026 - 12 - 11)), vec![missed(december())]);
}

#[test]
fn a_contribution_is_missed_once_per_month() {
    let mut b = trip_created(date!(2026 - 12 - 01), None);
    b.check_contribution(date!(2026 - 12 - 11), DEFAULT_DAY, NOW);
    b.take_events();
    b.check_contribution(date!(2026 - 12 - 12), DEFAULT_DAY, NOW);
    assert!(b.take_events().is_empty());
    assert!(b.missed_contribution_in(december()));
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    b.take_events();
    b.check_contribution(date!(2027 - 01 - 11), DEFAULT_DAY, NOW);
    assert_eq!(b.take_events(), vec![missed(january())]);
}

#[test]
fn a_closed_box_misses_nothing() {
    let mut b = trip_created(date!(2026 - 12 - 01), None);
    b.close(NOW).unwrap();
    b.take_events();
    assert!(checked(b, date!(2026 - 12 - 11)).is_empty());
}

#[test]
fn a_concluded_box_misses_nothing() {
    let mut b = SavingsBox::create(
        box_id("viagem"),
        details(dec!(1200), date!(2027 - 06 - 30)),
        brl(dec!(1200)),
        date!(2026 - 12 - 01),
        NOW,
    )
    .unwrap();
    b.take_events();
    assert!(checked(b, date!(2026 - 12 - 11)).is_empty());
}

#[test]
fn a_box_past_its_deadline_misses_nothing() {
    let mut b = SavingsBox::create(
        box_id("viagem"),
        details(dec!(1200), date!(2026 - 12 - 31)),
        brl(Decimal::ZERO),
        date!(2026 - 12 - 01),
        NOW,
    )
    .unwrap();
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    b.take_events();
    assert!(checked(b, date!(2027 - 01 - 11)).is_empty());
}

#[test]
fn a_box_not_yet_turned_to_this_month_waits() {
    let b = trip_created(date!(2026 - 12 - 01), None);
    assert!(checked(b, date!(2027 - 01 - 11)).is_empty());
}

#[test]
fn a_box_created_after_its_day_is_not_missed_that_month() {
    let mut b = trip_created(date!(2026 - 12 - 20), None);
    b.check_contribution(date!(2026 - 12 - 21), DEFAULT_DAY, NOW);
    assert!(b.take_events().is_empty());
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    b.take_events();
    b.check_contribution(date!(2027 - 01 - 11), DEFAULT_DAY, NOW);
    assert_eq!(b.take_events(), vec![missed(january())]);
}

#[test]
fn a_box_created_on_its_day_can_miss_that_month() {
    let b = trip_created(date!(2026 - 12 - 10), None);
    assert_eq!(checked(b, date!(2026 - 12 - 11)), vec![missed(december())]);
}

#[test]
fn creation_date_and_missed_months_survive_a_snapshot() {
    let mut b = trip_created(date!(2026 - 12 - 20), None);
    b.check_contribution(date!(2026 - 12 - 21), DEFAULT_DAY, NOW);
    let restored = SavingsBox::restore(b.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), b.snapshot());

    let mut old = trip_created(date!(2026 - 12 - 20), None).snapshot();
    old.created_on = None;
    let mut b = SavingsBox::restore(old).unwrap();
    b.check_contribution(date!(2026 - 12 - 21), DEFAULT_DAY, NOW);
    assert_eq!(
        b.take_events(),
        vec![missed(december())],
        "sem data, checa normalmente"
    );
}

#[test]
fn a_box_with_no_monthly_contribution_misses_nothing() {
    // Concluída no começo do mês e com um resgate depois: volta a estar em
    // andamento, mas o aporte do mês é zero até a próxima virada.
    let mut b = SavingsBox::create(
        box_id("viagem"),
        details(dec!(1200), date!(2027 - 06 - 30)),
        brl(dec!(1200)),
        date!(2026 - 12 - 01),
        NOW,
    )
    .unwrap();
    b.record_withdrawal(tx("t1"), date!(2026 - 12 - 05), brl(dec!(100)), NOW)
        .unwrap();
    b.take_events();
    assert_eq!(b.status(), goals::SavingsBoxStatus::InProgress);
    assert!(!b.monthly_contribution().is_positive());
    assert!(checked(b, date!(2026 - 12 - 11)).is_empty());
}

//! Conta atrasada e aporte perdido pela entrega da fila (G5, OV1–OV5, AV8).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{App, FixedBillInput, SavingsBoxInput};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

fn bill<'a>(amount: Decimal, due_day: u8) -> FixedBillInput<'a> {
    FixedBillInput {
        description: "Aluguel",
        amount,
        due_day,
        match_keyword: Some("ALUGUEL"),
    }
}

fn trip<'a>(day: Option<u8>) -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(1200),
        deadline: date!(2027 - 06 - 30),
        contribution_day: day,
        match_keyword: Some("CAIXINHA VIAGEM"),
    }
}

fn overdue(app: &App<ManualClock>) -> bool {
    app.fixed_bills().unwrap()[0].overdue
}

fn missed(app: &App<ManualClock>) -> bool {
    app.savings_boxes().unwrap()[0].contribution_missed
}

#[test]
fn an_unpaid_bill_shows_as_overdue_three_days_after_its_due_day() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 17)));
    app.register_fixed_bill("aluguel", bill(dec!(2000), 15))
        .unwrap();
    assert!(!overdue(&app));
    app.clock().set(date!(2026 - 12 - 18));
    assert!(overdue(&app));
}

#[test]
fn a_late_payment_clears_the_overdue_status() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 17)));
    app.register_fixed_bill("aluguel", bill(dec!(2000), 5))
        .unwrap();
    assert!(overdue(&app));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 12 - 17),
            dec!(-2000),
            "PIX ALUGUEL",
        )],
    ));
    app.sync_open_finance(&source).unwrap();
    let b = &app.fixed_bills().unwrap()[0];
    assert!(b.paid_this_month);
    assert!(!b.overdue);
}

#[test]
fn a_payment_imported_before_registering_is_never_overdue() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 17)));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 12 - 05),
            dec!(-2000),
            "PIX ALUGUEL",
        )],
    ));
    app.sync_open_finance(&source).unwrap();
    app.register_fixed_bill("aluguel", bill(dec!(2000), 5))
        .unwrap();
    let b = &app.fixed_bills().unwrap()[0];
    assert!(b.paid_this_month);
    assert!(!b.overdue);
}

#[test]
fn a_contribution_is_missed_the_day_after_the_contribution_day() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.create_savings_box("viagem", trip(Some(15)), dec!(0))
        .unwrap();
    app.clock().set(date!(2026 - 12 - 15));
    assert!(!missed(&app));
    app.clock().set(date!(2026 - 12 - 16));
    assert!(missed(&app));
}

#[test]
fn a_box_created_after_its_day_is_not_missed_this_month() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 17)));
    app.create_savings_box("viagem", trip(None), dec!(0))
        .unwrap();
    app.clock().set(date!(2026 - 12 - 31));
    assert!(!missed(&app));
    app.clock().set(date!(2027 - 01 - 11));
    assert!(missed(&app));
}

#[test]
fn the_default_day_from_the_settings_is_used() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.set_default_contribution_day(20).unwrap();
    app.create_savings_box("viagem", trip(None), dec!(0))
        .unwrap();
    app.clock().set(date!(2026 - 12 - 20));
    assert!(!missed(&app));
    app.clock().set(date!(2026 - 12 - 21));
    assert!(missed(&app));
}

#[test]
fn a_contribution_that_fulfils_the_month_clears_the_missed_status() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.create_savings_box("viagem", trip(None), dec!(0))
        .unwrap();
    app.clock().set(date!(2026 - 12 - 11));
    assert!(missed(&app));
    let monthly: Decimal = app.savings_boxes().unwrap()[0]
        .monthly_contribution
        .parse()
        .unwrap();
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 12 - 11),
            -monthly,
            "PIX CAIXINHA VIAGEM",
        )],
    ));
    app.sync_open_finance(&source).unwrap();
    assert!(!missed(&app));
}

#[test]
fn a_box_concluded_after_missing_does_not_show_the_missed_contribution() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.create_savings_box("viagem", trip(None), dec!(0))
        .unwrap();
    app.clock().set(date!(2026 - 12 - 11));
    assert!(missed(&app));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 12 - 15),
            dec!(-1200),
            "PIX CAIXINHA VIAGEM",
        )],
    ));
    app.clock().set(date!(2026 - 12 - 15));
    app.sync_open_finance(&source).unwrap();
    let b = &app.savings_boxes().unwrap()[0];
    assert_eq!(b.status, app::SavingsBoxStatusView::Concluded);
    assert!(!b.contribution_missed);
}

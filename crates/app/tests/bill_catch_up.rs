//! Conta fixa cadastrada ou editada depois que o pagamento do mês já foi
//! importado (SG10, PB1–PB5). Hoje é 17/12/2026; R$ 1.500,00 na conta dão
//! R$ 100,00 por dia.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use app::{App, FixedBillInput, GoalCandidateKind, SavingsBoxInput};
use common::*;
use ingestion::SourceTransaction;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

fn app_with(txs: Vec<SourceTransaction>) -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(1500))], txs));
    app.sync_open_finance(&source).unwrap();
    app
}

fn electricity_paid_on_the_15th() -> Vec<SourceTransaction> {
    vec![src_tx(
        "luz-dez",
        "c",
        date!(2026 - 12 - 15),
        dec!(-142.86),
        "LUZ ENEL",
    )]
}

fn bill<'a>(amount: Decimal, due_day: u8, keyword: Option<&'a str>) -> FixedBillInput<'a> {
    FixedBillInput {
        description: "Luz",
        amount,
        due_day,
        match_keyword: keyword,
    }
}

fn paid(app: &App<ManualClock>, id: &str) -> bool {
    app.fixed_bills()
        .unwrap()
        .into_iter()
        .find(|b| b.id == id)
        .unwrap()
        .paid_this_month
}

fn limit(app: &App<ManualClock>) -> String {
    app.today_limit().unwrap().limit
}

#[test]
fn a_bill_registered_after_its_payment_was_imported_is_paid() {
    let app = app_with(electricity_paid_on_the_15th());
    assert_eq!(limit(&app), "100.00");
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
        .unwrap();
    assert!(paid(&app, "luz"));
    assert_eq!(
        limit(&app),
        "100.00",
        "o pagamento não é descontado duas vezes"
    );
    assert!(app.refusals().is_empty());
}

#[test]
fn editing_a_bill_to_add_its_keyword_finds_the_payment() {
    let app = app_with(electricity_paid_on_the_15th());
    app.register_fixed_bill("luz", bill(dec!(999), 1, None))
        .unwrap();
    assert!(!paid(&app, "luz"));
    app.update_fixed_bill("luz", bill(dec!(999), 1, Some("ENEL")))
        .unwrap();
    assert!(paid(&app, "luz"));
}

#[test]
fn last_months_payment_does_not_pay_this_month() {
    let app = app_with(vec![src_tx(
        "luz-nov",
        "c",
        date!(2026 - 11 - 16),
        dec!(-142.86),
        "LUZ ENEL",
    )]);
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, Some("ENEL")))
        .unwrap();
    assert!(!paid(&app, "luz"));
}

#[test]
fn a_payment_already_linked_to_another_bill_is_not_taken() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("agua", bill(dec!(142.86), 15, None))
        .unwrap();
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        electricity_paid_on_the_15th(),
    ));
    app.sync_open_finance(&source).unwrap();
    assert!(paid(&app, "agua"));
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
        .unwrap();
    assert!(!paid(&app, "luz"));
    assert!(paid(&app, "agua"));
}

fn box_paid_like_the_bill(day: u8) -> SavingsBoxInput<'static> {
    // R$ 428,58 em 3 meses (dez a fev): aporte de R$ 142,86.
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(428.58),
        deadline: date!(2027 - 02 - 28),
        contribution_day: Some(day),
        match_keyword: None,
    }
}

#[test]
fn a_payment_that_also_fits_a_savings_box_becomes_a_tie() {
    let app = app_with(vec![src_tx(
        "luz-dez",
        "c",
        TODAY,
        dec!(-142.86),
        "LUZ ENEL",
    )]);
    app.create_savings_box("viagem", box_paid_like_the_bill(17), dec!(0))
        .unwrap();
    app.register_fixed_bill("luz", bill(dec!(142.86), 17, None))
        .unwrap();
    assert!(!paid(&app, "luz"));
    let ties = app.goal_ties().unwrap();
    assert_eq!(ties.len(), 1);
    let kinds: Vec<_> = ties[0].candidates.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            GoalCandidateKind::FixedBill,
            GoalCandidateKind::Contribution
        ]
    );
    app.resolve_goal_tie("luz-dez", GoalCandidateKind::FixedBill, "luz")
        .unwrap();
    assert!(paid(&app, "luz"));
}

#[test]
fn a_payment_from_before_the_box_existed_only_fits_the_bill_sl5() {
    let app = app_with(electricity_paid_on_the_15th());
    app.create_savings_box("viagem", box_paid_like_the_bill(15), dec!(0))
        .unwrap();
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
        .unwrap();
    assert!(paid(&app, "luz"));
    assert!(app.goal_ties().unwrap().is_empty());
}

#[test]
fn a_clear_payment_wins_over_a_tie() {
    let mut txs = electricity_paid_on_the_15th();
    txs.push(src_tx(
        "outra",
        "c",
        date!(2026 - 12 - 14),
        dec!(-142.86),
        "PAGAMENTO DIVERSO",
    ));
    let app = app_with(txs);
    app.create_savings_box(
        "viagem",
        SavingsBoxInput {
            name: "Viagem",
            goal: dec!(428.58),
            deadline: date!(2027 - 02 - 28),
            contribution_day: Some(15),
            match_keyword: None,
        },
        dec!(0),
    )
    .unwrap();
    // "PAGAMENTO DIVERSO" empata a conta e a caixinha pelo valor e dia;
    // "LUZ ENEL" bate só com a conta, pela palavra-chave.
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, Some("ENEL")))
        .unwrap();
    assert!(paid(&app, "luz"));
    assert!(app.goal_ties().unwrap().is_empty());
}

#[test]
fn editing_a_paid_bill_changes_nothing() {
    let app = app_with(electricity_paid_on_the_15th());
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
        .unwrap();
    app.update_fixed_bill("luz", bill(dec!(150), 15, None))
        .unwrap();
    app.update_fixed_bill("luz", bill(dec!(150), 15, Some("ENEL")))
        .unwrap();
    assert!(paid(&app, "luz"));
    assert!(app.refusals().is_empty());
    assert!(app.goal_ties().unwrap().is_empty());
}

#[test]
fn a_payment_imported_after_the_bill_is_linked_once() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
        .unwrap();
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(1500))],
        electricity_paid_on_the_15th(),
    ));
    app.sync_open_finance(&source).unwrap();
    assert!(paid(&app, "luz"));
    assert!(app.refusals().is_empty());
    assert_eq!(limit(&app), "100.00");
}

#[test]
fn simultaneous_deliveries_link_the_payment_once() {
    let app = Arc::new(app_with(electricity_paid_on_the_15th()));
    let barrier = Arc::new(Barrier::new(3));
    let handles: Vec<_> = (0..3)
        .map(|i| {
            let (app, barrier) = (app.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                if i == 0 {
                    app.register_fixed_bill("luz", bill(dec!(142.86), 15, None))
                        .unwrap();
                } else {
                    app.dispatch();
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    app.dispatch();
    assert!(paid(&app, "luz"));
    assert!(app.refusals().is_empty());
    assert_eq!(limit(&app), "100.00");
}

fn box_input<'a>(name: &'a str, keyword: Option<&'a str>) -> SavingsBoxInput<'a> {
    // R$ 428,58 em 3 meses (dez a fev): aporte de R$ 142,86 no dia 15.
    SavingsBoxInput {
        name,
        goal: dec!(428.58),
        deadline: date!(2027 - 02 - 28),
        contribution_day: Some(15),
        match_keyword: keyword,
    }
}

#[test]
fn the_catch_up_never_links_a_transaction_to_another_item() {
    let app = app_with(vec![src_tx(
        "aporte",
        "c",
        date!(2026 - 12 - 10),
        dec!(-50),
        "PIX CAIXINHA VIAGEM",
    )]);
    app.create_savings_box(
        "viagem",
        box_input("Viagem", Some("CAIXINHA VIAGEM")),
        dec!(0),
    )
    .unwrap();
    app.register_fixed_bill("luz", bill(dec!(999), 1, None))
        .unwrap();
    assert_eq!(
        app.savings_boxes().unwrap()[0].contributed_this_month,
        "0.00"
    );
    assert!(!paid(&app, "luz"));
}

#[test]
fn the_catch_up_never_adds_a_tie_without_its_bill() {
    let app = app_with(electricity_paid_on_the_15th());
    app.create_savings_box("a", box_input("A", None), dec!(0))
        .unwrap();
    app.create_savings_box("b", box_input("B", None), dec!(0))
        .unwrap();
    app.register_fixed_bill("luz", bill(dec!(999), 1, None))
        .unwrap();
    assert!(app.goal_ties().unwrap().is_empty());
}

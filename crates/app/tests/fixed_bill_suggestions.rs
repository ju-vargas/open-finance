//! Sugestão de contas fixas pelo app (G6, SG1–SG8). Hoje é 17/12/2026.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use app::{App, AppError, FixedBillInput};
use common::*;
use ingestion::SourceTransaction;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

const DATES: [Date; 3] = [
    date!(2026 - 10 - 15),
    date!(2026 - 11 - 16),
    date!(2026 - 12 - 15),
];

fn monthly(prefix: &str, description: &str) -> Vec<SourceTransaction> {
    DATES
        .iter()
        .enumerate()
        .map(|(i, d)| {
            src_tx(
                &format!("{prefix}{i}"),
                "c",
                *d,
                dec!(-142.86),
                &format!("{description} {i}"),
            )
        })
        .collect()
}

fn app_with(txs: Vec<SourceTransaction>) -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(1500))], txs));
    app.sync_open_finance(&source).unwrap();
    app
}

fn keys(app: &App<ManualClock>) -> Vec<String> {
    app.fixed_bill_suggestions()
        .unwrap()
        .into_iter()
        .map(|s| s.key)
        .collect()
}

#[test]
fn imported_outflows_three_months_in_a_row_are_suggested() {
    let app = app_with(monthly("t", "LUZ ENEL"));
    let got = app.fixed_bill_suggestions().unwrap();
    assert_eq!(got.len(), 1);
    let s = &got[0];
    assert_eq!(s.key, "LUZ ENEL");
    assert_eq!(s.description, "LUZ ENEL 2");
    assert_eq!(s.amount, "142.86");
    assert_eq!(s.day, 15);
    assert_eq!(s.months, 3);
    assert_eq!(s.match_keyword.as_deref(), Some("LUZ ENEL"));
}

#[test]
fn cash_withdrawals_are_not_suggested() {
    let app = app_with(monthly("t", "SAQUE BANCO 24H"));
    assert!(keys(&app).is_empty());
}

#[test]
fn internal_transfers_are_not_suggested() {
    let txs = monthly("t", "TED PARA MIM")
        .into_iter()
        .map(|mut t| {
            t.counterparty_is_self = Some(true);
            t
        })
        .collect();
    let app = app_with(txs);
    assert!(keys(&app).is_empty());
}

#[test]
fn listing_suggestions_never_creates_a_fixed_bill() {
    let app = app_with(monthly("t", "LUZ ENEL"));
    let before = app.today_limit().unwrap().limit;
    app.fixed_bill_suggestions().unwrap();
    app.fixed_bill_suggestions().unwrap();
    assert!(app.fixed_bills().unwrap().is_empty());
    assert_eq!(app.today_limit().unwrap().limit, before);
}

#[test]
fn a_bill_registered_from_the_suggestion_hides_it() {
    let app = app_with(monthly("t", "LUZ ENEL"));
    let s = app.fixed_bill_suggestions().unwrap().remove(0);
    // Valor e dia bem diferentes: só a palavra-chave sugerida esconde (SG6, SG7).
    app.register_fixed_bill(
        "luz",
        FixedBillInput {
            description: &s.description,
            amount: dec!(999),
            due_day: 1,
            match_keyword: s.match_keyword.as_deref(),
        },
    )
    .unwrap();
    assert!(keys(&app).is_empty());
}

#[test]
fn a_removed_bill_brings_the_suggestion_back() {
    let app = app_with(monthly("t", "LUZ ENEL"));
    app.register_fixed_bill(
        "luz",
        FixedBillInput {
            description: "Luz",
            amount: dec!(999),
            due_day: 1,
            match_keyword: Some("ENEL"),
        },
    )
    .unwrap();
    assert!(keys(&app).is_empty());
    app.remove_fixed_bill("luz").unwrap();
    assert_eq!(keys(&app), ["LUZ ENEL"]);
}

// ---- "Não é conta fixa" (SG8) ----

#[test]
fn a_dismissed_suggestion_never_comes_back() {
    let mut txs = monthly("a", "LUZ ENEL");
    txs.extend(monthly("b", "ACADEMIA"));
    let app = app_with(txs);
    app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
    assert_eq!(keys(&app), ["ACADEMIA"]);
    app.dismiss_fixed_bill_suggestion("ACADEMIA").unwrap();
    assert!(keys(&app).is_empty());
}

#[test]
fn dismissing_twice_is_fine() {
    let app = app_with(monthly("t", "LUZ ENEL"));
    app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
    app.dismiss_fixed_bill_suggestion("LUZ ENEL").unwrap();
    assert!(keys(&app).is_empty());
}

#[test]
fn two_dismissals_at_the_same_time_both_succeed() {
    let app = Arc::new(app_with(monthly("t", "LUZ ENEL")));
    let barrier = Arc::new(Barrier::new(2));
    let results: Vec<_> = (0..2)
        .map(|_| {
            let (app, barrier) = (app.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                app.dismiss_fixed_bill_suggestion("LUZ ENEL")
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(results, [Ok(()), Ok(())]);
    assert!(keys(&app).is_empty());
}

#[test]
fn an_invalid_key_is_refused() {
    let app = app_with(vec![]);
    for key in ["", "   ", "LUZ\nENEL", &"A".repeat(201)] {
        assert_eq!(
            app.dismiss_fixed_bill_suggestion(key),
            Err(AppError::InvalidSuggestion),
            "{key:?}"
        );
    }
    app.dismiss_fixed_bill_suggestion(&"A".repeat(200)).unwrap();
}

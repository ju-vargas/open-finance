//! Gasto em dinheiro, carteira, receitas esperadas e a composição do limite
//! (AP1-AP6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};

use app::{App, AppError, CashExpenseOutcome};
use common::*;
use rust_decimal_macros::dec;
use time::macros::date;

/// R$ 1.500,00 na conta corrente em 17/12: 15 dias, R$ 100,00 por dia.
fn app_with_balance() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(1500))], vec![]));
    app.sync_open_finance(&source).unwrap();
    app
}

fn limit(app: &App<ManualClock>) -> String {
    app.today_limit().unwrap().available_to_spend
}

// ---- Gasto em dinheiro (I9, AP1) ----

#[test]
fn a_cash_expense_reduces_today_and_the_wallet() {
    let app = app_with_balance();
    assert_eq!(limit(&app), "100.00");
    let outcome = app
        .record_cash_expense("gasto-1", TODAY, dec!(30), "Feira", "Mercado")
        .unwrap();
    assert_eq!(outcome, CashExpenseOutcome::Recorded);
    assert_eq!(app.today_limit().unwrap().spent, "30.00");
    assert_eq!(limit(&app), "70.00");
    assert_eq!(app.wallet().unwrap(), "-30.00");
}

#[test]
fn sending_the_same_form_twice_records_it_once() {
    let app = app_with_balance();
    app.record_cash_expense("gasto-1", TODAY, dec!(30), "Feira", "Mercado")
        .unwrap();
    let again = app
        .record_cash_expense("gasto-1", TODAY, dec!(30), "Feira", "Mercado")
        .unwrap();
    assert_eq!(again, CashExpenseOutcome::AlreadyRecorded);
    assert_eq!(app.today_limit().unwrap().spent, "30.00");
}

#[test]
fn two_simultaneous_sends_of_the_same_form_record_it_once() {
    let app = Arc::new(app_with_balance());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let app = app.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                app.record_cash_expense("gasto-1", TODAY, dec!(30), "Feira", "Mercado")
                    .unwrap()
            })
        })
        .collect();
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let recorded = outcomes
        .iter()
        .filter(|o| **o == CashExpenseOutcome::Recorded)
        .count();
    assert_eq!(recorded, 1);
    assert_eq!(app.today_limit().unwrap().spent, "30.00");
}

#[test]
fn an_invalid_cash_expense_is_refused() {
    let app = app_with_balance();
    let cases = [
        ("a", TODAY, dec!(0), "Feira", "Mercado"),
        ("b", TODAY, dec!(-5), "Feira", "Mercado"),
        ("c", date!(2026 - 12 - 18), dec!(5), "Feira", "Mercado"),
        ("d", TODAY, dec!(5), "", "Mercado"),
        ("e", TODAY, dec!(5), "Feira", ""),
        ("", TODAY, dec!(5), "Feira", "Mercado"),
    ];
    for (id, date, amount, description, category) in cases {
        assert_eq!(
            app.record_cash_expense(id, date, amount, description, category),
            Err(AppError::InvalidExpense),
            "{id}"
        );
    }
    assert_eq!(app.today_limit().unwrap().spent, "0.00");
}

#[test]
fn a_cash_expense_from_an_earlier_day_is_accepted() {
    let app = app_with_balance();
    assert_eq!(
        app.record_cash_expense(
            "ontem",
            date!(2026 - 12 - 16),
            dec!(20),
            "Padaria",
            "Mercado"
        ),
        Ok(CashExpenseOutcome::Recorded)
    );
}

// ---- Carteira (D16, AP2) ----

#[test]
fn the_wallet_is_set_to_what_she_has_now() {
    let app = app_with_balance();
    assert_eq!(app.wallet().unwrap(), "0.00");
    app.set_wallet(dec!(300)).unwrap();
    assert_eq!(app.wallet().unwrap(), "300.00");
    // R$ 1.800,00 em 15 dias.
    assert_eq!(limit(&app), "120.00");
    app.record_cash_expense("gasto-1", TODAY, dec!(50), "Feira", "Mercado")
        .unwrap();
    assert_eq!(app.wallet().unwrap(), "250.00");
    app.set_wallet(dec!(100)).unwrap();
    assert_eq!(app.wallet().unwrap(), "100.00");
    app.set_wallet(dec!(0)).unwrap();
    assert_eq!(app.wallet().unwrap(), "0.00");
}

#[test]
fn a_negative_wallet_amount_is_refused() {
    let app = app_with_balance();
    assert_eq!(app.set_wallet(dec!(-1)), Err(AppError::InvalidWalletAmount));
    assert_eq!(app.wallet().unwrap(), "0.00");
}

#[test]
fn two_simultaneous_wallet_settings_leave_one_of_the_values_not_their_sum() {
    for _ in 0..20 {
        let app = Arc::new(app_with_balance());
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = [dec!(100), dec!(200)]
            .into_iter()
            .map(|amount| {
                let app = app.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    app.set_wallet(amount).unwrap();
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let wallet = app.wallet().unwrap();
        assert!(wallet == "100.00" || wallet == "200.00", "{wallet}");
    }
}

// ---- Receitas esperadas (D6, AP1, AP5) ----

#[test]
fn an_expected_income_counts_until_it_is_received() {
    let app = app_with_balance();
    app.register_expected_income("salario", "Salário", dec!(1500), 20, Some("empresa"))
        .unwrap();
    // (1.500 + 1.500) / 34: até 19 de janeiro, a véspera do próximo.
    assert_eq!(limit(&app), "88.23");
    let list = app.expected_incomes().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "salario");
    assert_eq!(list[0].description, "Salário");
    assert_eq!(list[0].amount, "1500.00");
    assert_eq!(list[0].day, 20);
    assert_eq!(list[0].match_keyword.as_deref(), Some("EMPRESA"));
    assert!(!list[0].received);

    app.mark_expected_income_received("salario").unwrap();
    assert!(app.expected_incomes().unwrap()[0].received);
    assert_eq!(limit(&app), "44.11");
}

#[test]
fn registering_again_edits_and_keeps_received() {
    let app = app_with_balance();
    app.register_expected_income("salario", "Salário", dec!(1500), 20, None)
        .unwrap();
    app.mark_expected_income_received("salario").unwrap();
    app.register_expected_income("salario", "Salário novo", dec!(1800), 22, None)
        .unwrap();
    let list = app.expected_incomes().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].description, "Salário novo");
    assert_eq!(list[0].amount, "1800.00");
    assert!(list[0].received);
}

#[test]
fn a_removed_income_stops_counting() {
    let app = app_with_balance();
    app.register_expected_income("salario", "Salário", dec!(1500), 20, None)
        .unwrap();
    app.remove_expected_income("salario").unwrap();
    assert!(app.expected_incomes().unwrap().is_empty());
    assert_eq!(limit(&app), "100.00");
}

#[test]
fn incomes_are_listed_by_day() {
    let app = app_with_balance();
    // Os ids em ordem contrária à dos dias.
    app.register_expected_income("a", "Freela", dec!(300), 28, None)
        .unwrap();
    app.register_expected_income("b", "Salário", dec!(1500), 5, None)
        .unwrap();
    let days: Vec<u8> = app
        .expected_incomes()
        .unwrap()
        .iter()
        .map(|i| i.day)
        .collect();
    assert_eq!(days, vec![5, 28]);
}

#[test]
fn an_income_past_its_day_is_overdue_and_out_of_the_limit() {
    let app = app_with_balance();
    app.register_expected_income("atrasada", "Freela", dec!(300), 5, None)
        .unwrap();
    app.register_expected_income("hoje", "Aula", dec!(300), 17, None)
        .unwrap();
    let overdue = |app: &App<ManualClock>| -> Vec<bool> {
        let list = app.expected_incomes().unwrap();
        list.iter().map(|i| i.overdue).collect()
    };
    assert_eq!(overdue(&app), [true, false]);
    app.mark_expected_income_received("atrasada").unwrap();
    assert_eq!(overdue(&app), [false, false]);
}

#[test]
fn an_invalid_income_is_refused() {
    let app = app_with_balance();
    let cases = [
        ("a", "Salário", dec!(0), 20),
        ("b", "Salário", dec!(-1), 20),
        ("c", "Salário", dec!(100), 0),
        ("d", "Salário", dec!(100), 32),
        ("e", "", dec!(100), 20),
        ("", "Salário", dec!(100), 20),
    ];
    for (id, description, amount, day) in cases {
        assert_eq!(
            app.register_expected_income(id, description, amount, day, None),
            Err(AppError::InvalidIncome),
            "{id}"
        );
    }
    assert!(app.expected_incomes().unwrap().is_empty());
}

#[test]
fn marking_an_unknown_income_is_an_error() {
    let app = app_with_balance();
    assert_eq!(
        app.mark_expected_income_received("nao-existe"),
        Err(AppError::UnknownIncome)
    );
}

#[test]
fn incomes_carry_over_to_the_next_month_as_pending() {
    let app = app_with_balance();
    app.register_expected_income("salario", "Salário", dec!(1500), 5, None)
        .unwrap();
    app.mark_expected_income_received("salario").unwrap();
    app.clock().set(date!(2027 - 01 - 02));
    let list = app.expected_incomes().unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].received);
}

// ---- Composição do limite (AP3) ----

#[test]
fn the_breakdown_explains_the_limit() {
    let app = app_with_balance();
    app.set_wallet(dec!(300)).unwrap();
    app.register_expected_income("salario", "Salário", dec!(1500), 20, None)
        .unwrap();
    let b = app.limit_breakdown().unwrap();
    assert_eq!(b.balance, "1800.00");
    assert_eq!(b.wallet, "300.00");
    assert_eq!(b.pending_income, "1500.00");
    assert_eq!(b.pending_fixed_bills, "0.00");
    assert_eq!(b.pending_goal_contributions, "0.00");
    assert_eq!(b.remaining_days, 34);
    assert_eq!(b.day_base, "1800.00");
    assert_eq!(b.today_limit, "97.05");
    let before = b.before_income.unwrap();
    assert_eq!(
        (before.until.as_str(), before.income.as_str()),
        ("2027-01-19", "Salário")
    );
}

#[test]
fn the_breakdown_starts_from_the_day_base_so_it_adds_up() {
    let app = app_with_balance();
    app.set_wallet(dec!(300)).unwrap();
    app.record_cash_expense("padaria", TODAY, dec!(12.50), "Padaria", "Mercado")
        .unwrap();
    let b = app.limit_breakdown().unwrap();
    // O saldo de agora já caiu, mas o limite de hoje conta do começo do dia (D2).
    assert_eq!(b.balance, "1787.50");
    assert_eq!(b.day_base, "1800.00");
    assert_eq!(b.today_limit, "120.00");
    assert_eq!(b.today_limit, app.today_limit().unwrap().limit);
}

//! Reconhecimento das receitas esperadas: desempate pelo dia, depósito já
//! importado e um depósito por receita (IR1–IR3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::inbound::TransactionImported;
use daily_limit::{DailyLimit, DailyLimitError, ExpectedIncomeId, YearMonth};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

fn id(name: &str) -> ExpectedIncomeId {
    ExpectedIncomeId::new(name).unwrap()
}

fn register(dl: &mut DailyLimit, name: &str, amount: Decimal, day: u8, keyword: Option<&str>) {
    dl.register_expected_income(id(name), name, brl(amount), day, keyword, NOW)
        .unwrap();
}

fn received(dl: &DailyLimit, name: &str) -> bool {
    dl.expected_incomes()
        .find(|(i, _)| *i == &id(name))
        .unwrap()
        .1
        .received()
}

/// Salário em duas partes com a mesma descrição e a mesma palavra-chave.
fn two_parts() -> DailyLimit {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "adiantamento", dec!(2000), 15, Some("ACME"));
    register(&mut dl, "saldo", dec!(3000), 30, Some("ACME"));
    dl
}

// ---------- IR1: desempate pelo dia mais próximo ----------

#[test]
fn the_same_keyword_goes_to_the_income_of_the_closest_day() {
    let mut dl = two_parts();
    dl.apply_transaction_imported(
        income("p1", date!(2026 - 12 - 14), dec!(2000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    assert!(received(&dl, "adiantamento"));
    assert!(!received(&dl, "saldo"));
}

#[test]
fn the_second_part_then_goes_to_the_other_income() {
    let mut dl = two_parts();
    dl.apply_transaction_imported(
        income("p1", date!(2026 - 12 - 14), dec!(2000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    dl.apply_transaction_imported(
        income("p2", date!(2026 - 12 - 17), dec!(3000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    assert!(received(&dl, "saldo"));
    assert_eq!(dl.pending_income().amount(), dec!(0));
}

#[test]
fn two_incomes_at_the_same_distance_mark_none() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "a", dec!(1000), 15, Some("ACME"));
    register(&mut dl, "b", dec!(1000), 19, Some("ACME"));
    dl.apply_transaction_imported(income("x", TODAY, dec!(1000), "PIX ACME"), NOW)
        .unwrap();
    assert!(!received(&dl, "a") && !received(&dl, "b"));
}

#[test]
fn the_tie_break_also_applies_to_amount_and_day() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "a", dec!(1000), 13, None);
    register(&mut dl, "b", dec!(1000), 18, None);
    dl.apply_transaction_imported(income("x", TODAY, dec!(1000), "PIX"), NOW)
        .unwrap();
    assert!(received(&dl, "b"));
    assert!(!received(&dl, "a"));
}

#[test]
fn a_day_past_the_month_end_counts_as_the_last_day() {
    let november = YearMonth::new(2026, time::Month::November);
    let mut dl = DailyLimit::start(
        daily_limit::DailyLimitId::for_month(november),
        november,
        date!(2026 - 11 - 30),
        "BRL",
        NOW,
    )
    .unwrap();
    // Em novembro, o dia 31 vale 30: fica a 0 dia do depósito, e o 29 a 1.
    register(&mut dl, "fim", dec!(1000), 31, Some("ACME"));
    register(&mut dl, "penultimo", dec!(1000), 29, Some("ACME"));
    dl.apply_transaction_imported(income("x", date!(2026 - 11 - 30), dec!(1000), "ACME"), NOW)
        .unwrap();
    assert!(received(&dl, "fim"));
}

// ---------- IR2: depósito já importado ----------

fn imported_before(dl: &mut DailyLimit, txs: &[TransactionImported]) {
    for tx in txs {
        dl.apply_transaction_imported(tx.clone(), NOW).unwrap();
    }
}

#[test]
fn an_income_registered_after_the_deposit_finds_it() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let deposit = income("sal", date!(2026 - 12 - 05), dec!(4000), "PIX ACME");
    imported_before(&mut dl, std::slice::from_ref(&deposit));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    assert!(!received(&dl, "salario"));

    dl.recognize_imported_income(&id("salario"), vec![deposit], NOW)
        .unwrap();
    assert!(received(&dl, "salario"));
    assert_eq!(dl.pending_income().amount(), dec!(0));
}

#[test]
fn the_search_marks_only_the_registered_income() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "outra", dec!(500), 10, Some("ACME"));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    let deposit = income("sal", date!(2026 - 12 - 10), dec!(500), "PIX ACME");
    dl.recognize_imported_income(&id("salario"), vec![deposit], NOW)
        .unwrap();
    // O depósito é mais da "outra", pelo dia: a busca do salário não o pega.
    assert!(!received(&dl, "salario"));
    assert!(!received(&dl, "outra"));
}

#[test]
fn the_search_skips_what_does_not_count_as_income() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    let mut internal = income("i", date!(2026 - 12 - 05), dec!(4000), "TED ACME");
    internal.is_internal_transfer = true;
    let mut withdrawal = income("w", date!(2026 - 12 - 05), dec!(4000), "SAQUE ACME");
    withdrawal.is_cash_withdrawal = true;
    let outflow = income("o", date!(2026 - 12 - 05), dec!(-4000), "PIX ACME");
    let november = income("n", date!(2026 - 11 - 30), dec!(4000), "PIX ACME");
    dl.recognize_imported_income(
        &id("salario"),
        vec![internal, withdrawal, outflow, november],
        NOW,
    )
    .unwrap();
    assert!(!received(&dl, "salario"));
}

#[test]
fn the_first_matching_deposit_by_date_wins() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    let late = income("b-late", date!(2026 - 12 - 09), dec!(4000), "PIX ACME");
    let early = income("z-early", date!(2026 - 12 - 04), dec!(4000), "PIX ACME");
    dl.recognize_imported_income(&id("salario"), vec![late, early], NOW)
        .unwrap();
    assert_eq!(
        dl.snapshot().expected_incomes[&id("salario")].received_by,
        Some(tx_id("z-early"))
    );
}

#[test]
fn an_income_already_received_does_not_change() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    dl.mark_expected_income_received(id("salario"), NOW)
        .unwrap();
    let before = dl.snapshot();
    let deposit = income("sal", date!(2026 - 12 - 05), dec!(4000), "PIX ACME");
    dl.recognize_imported_income(&id("salario"), vec![deposit], NOW)
        .unwrap();
    assert_eq!(dl.snapshot(), before);
}

#[test]
fn searching_for_an_unknown_income_is_refused() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    assert_eq!(
        dl.recognize_imported_income(&id("nada"), vec![], NOW),
        Err(DailyLimitError::UnknownExpectedIncome)
    );
}

// ---------- IR3: um depósito, uma receita ----------

#[test]
fn a_deposit_that_marked_one_income_does_not_mark_another() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "adiantamento", dec!(2000), 5, Some("ACME"));
    let deposit = income("p1", date!(2026 - 12 - 05), dec!(2000), "PIX ACME");
    imported_before(&mut dl, std::slice::from_ref(&deposit));
    assert!(received(&dl, "adiantamento"));

    register(&mut dl, "saldo", dec!(2000), 20, Some("ACME"));
    dl.recognize_imported_income(&id("saldo"), vec![deposit], NOW)
        .unwrap();
    assert!(!received(&dl, "saldo"));
}

#[test]
fn the_deposit_is_recorded_only_when_matched_automatically() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "auto", dec!(2000), 5, Some("ACME"));
    register(&mut dl, "manual", dec!(900), 20, None);
    dl.apply_transaction_imported(
        income("p1", date!(2026 - 12 - 05), dec!(2000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    dl.mark_expected_income_received(id("manual"), NOW).unwrap();
    let s = dl.snapshot();
    assert_eq!(
        s.expected_incomes[&id("auto")].received_by,
        Some(tx_id("p1"))
    );
    assert_eq!(s.expected_incomes[&id("manual")].received_by, None);
}

#[test]
fn editing_a_received_income_keeps_its_deposit() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(2000), 5, Some("ACME"));
    dl.apply_transaction_imported(
        income("p1", date!(2026 - 12 - 05), dec!(2000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    register(&mut dl, "salario", dec!(2100), 6, Some("ACME"));
    assert_eq!(
        dl.snapshot().expected_incomes[&id("salario")].received_by,
        Some(tx_id("p1"))
    );
}

#[test]
fn the_month_turnover_clears_the_deposit() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(2000), 5, Some("ACME"));
    dl.apply_transaction_imported(
        income("p1", date!(2026 - 12 - 05), dec!(2000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    let january = YearMonth::new(2027, time::Month::January);
    let next = DailyLimit::start_next(
        daily_limit::DailyLimitId::for_month(january),
        january,
        date!(2027 - 01 - 02),
        &dl,
        NOW,
    )
    .unwrap();
    let income = &next.snapshot().expected_incomes[&id("salario")];
    assert!(!income.received);
    assert_eq!(income.received_by, None);
}

// ---------- IR4: palavra-chave só no mês ----------

#[test]
fn a_deposit_from_last_month_with_the_keyword_does_not_mark_this_month() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    register(&mut dl, "salario", dec!(4000), 5, Some("ACME"));
    dl.apply_transaction_imported(
        income("old", date!(2026 - 11 - 05), dec!(4000), "PIX ACME"),
        NOW,
    )
    .unwrap();
    assert!(!received(&dl, "salario"));
}

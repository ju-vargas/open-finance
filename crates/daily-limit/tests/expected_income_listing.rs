//! A lista das receitas esperadas, só de leitura (AP5).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::ExpectedIncomeId;
use rust_decimal_macros::dec;
use time::macros::date;

fn id(value: &str) -> ExpectedIncomeId {
    ExpectedIncomeId::new(value).unwrap()
}

#[test]
fn a_new_month_has_no_expected_incomes() {
    let dl = daily_limit_with_balance(date!(2026 - 12 - 17), dec!(1000));
    assert_eq!(dl.expected_incomes().count(), 0);
}

#[test]
fn the_list_has_every_expected_income_with_its_id() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 17), dec!(1000));
    dl.register_expected_income(
        id("salario"),
        "Salário",
        brl(dec!(5000)),
        20,
        Some("empresa"),
        NOW,
    )
    .unwrap();
    dl.register_expected_income(id("freela"), "Freela", brl(dec!(800)), 28, None, NOW)
        .unwrap();
    dl.mark_expected_income_received(id("freela"), NOW).unwrap();

    let list: Vec<_> = dl.expected_incomes().collect();
    assert_eq!(list.len(), 2);
    let (freela_id, freela) = list.iter().find(|(i, _)| i.as_str() == "freela").unwrap();
    assert_eq!(freela_id.as_str(), "freela");
    assert!(freela.received());
    let (_, salary) = list.iter().find(|(i, _)| i.as_str() == "salario").unwrap();
    assert_eq!(salary.description(), "Salário");
    assert_eq!(salary.amount(), brl(dec!(5000)));
    assert_eq!(salary.day(), 20);
    assert_eq!(salary.match_keyword(), Some("EMPRESA"));
    assert!(!salary.received());
}

#[test]
fn a_removed_income_leaves_the_list() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 17), dec!(1000));
    dl.register_expected_income(id("salario"), "Salário", brl(dec!(5000)), 20, None, NOW)
        .unwrap();
    dl.remove_expected_income(&id("salario"), NOW).unwrap();
    assert_eq!(dl.expected_incomes().count(), 0);
}

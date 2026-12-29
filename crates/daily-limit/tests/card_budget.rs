//! O orçamento do cartão (OC1, OC5).
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use daily_limit::{ExpectedIncomeId, FixedBillId, SavingsBoxId, split_purchase};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

#[test]
fn the_budget_is_the_repeating_income_minus_what_is_not_on_the_card() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 17), dec!(9999));
    let off_card = brl(dec!(700));
    assert!(dl.card_budget(off_card).unwrap().is_none(), "sem receitas");

    let salary = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(salary.clone(), "Salário", brl(dec!(5000)), 5, None, NOW)
        .unwrap();
    let rent = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(rent.clone(), brl(dec!(1500)), 10, NOW)
        .unwrap();
    dl.set_goal_contribution(SavingsBoxId::new("v").unwrap(), brl(dec!(300)), NOW)
        .unwrap();
    // O que já aconteceu neste mês se repete no próximo.
    dl.mark_expected_income_received(salary, NOW).unwrap();
    dl.mark_fixed_bill_paid(rent, tx_id("p"), december(), NOW)
        .unwrap();

    let budget = dl.card_budget(off_card).unwrap().unwrap();
    assert_eq!(budget.per_bill().unwrap(), brl(dec!(2500)));
    assert_eq!(budget.room(brl(dec!(2600))).unwrap(), brl(dec!(-100)));
}

#[test]
fn the_installments_add_up_to_the_purchase() {
    let parts = |amount, n| -> Vec<Decimal> {
        split_purchase(brl(amount), n)
            .unwrap()
            .iter()
            .map(|p| p.amount())
            .collect()
    };
    assert_eq!(parts(dec!(100), 3), [dec!(33.34), dec!(33.33), dec!(33.33)]);
    assert_eq!(parts(dec!(59.90), 1), [dec!(59.90)]);
}

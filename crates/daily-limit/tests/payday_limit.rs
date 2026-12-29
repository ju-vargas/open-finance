//! O limite até a véspera de cada receita (PD1–PD4).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use common::*;
use daily_limit::{
    AccountKind, CardId, DailyLimit, DailyLimitError, DailyLimitId, DatedBill, ExpectedIncomeId,
    FixedBillId, SavingsBoxId, YearMonth,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn income(dl: &mut DailyLimit, id: &str, amount: Decimal, day: u8) {
    dl.register_expected_income(
        ExpectedIncomeId::new(id).unwrap(),
        id,
        brl(amount),
        day,
        None,
        NOW,
    )
    .unwrap();
}

fn bill(dl: &mut DailyLimit, id: &str, amount: Decimal, due_day: u8) {
    dl.register_fixed_bill(FixedBillId::new(id).unwrap(), brl(amount), due_day, NOW)
        .unwrap();
}

fn limits(dl: &DailyLimit) -> Vec<Decimal> {
    dl.days().iter().map(|d| d.limit().amount()).collect()
}

fn next_day(dl: &DailyLimit, today: Date) -> DailyLimit {
    let mut dl = dl.clone();
    dl.advance_day(today, NOW).unwrap();
    dl
}

#[test]
fn before_an_income_only_the_money_at_hand_counts() {
    // Do dia 22 ao 25 só há 100; no dia 26 caem 1.200. Depois, o dinheiro vai
    // até 25/01, a véspera da receita seguinte.
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    let expected: Vec<Decimal> = [vec![dec!(25); 4], vec![dec!(40); 6]].concat();
    assert_eq!(limits(&dl), expected);
}

#[test]
fn an_income_counts_on_its_own_day() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 26), dec!(0));
    income(&mut dl, "salario", dec!(1240), 26);
    assert_eq!(limits(&dl), vec![dec!(40); 6]);
}

#[test]
fn an_income_is_overdue_only_after_its_day_and_until_received() {
    let mut dl = DailyLimit::start(
        DailyLimitId::for_month(YearMonth::of(date!(2027 - 02 - 27))),
        YearMonth::of(date!(2027 - 02 - 27)),
        date!(2027 - 02 - 27),
        "BRL",
        NOW,
    )
    .unwrap();
    income(&mut dl, "fim", dec!(100), 31);
    income(&mut dl, "antes", dec!(100), 26);
    let overdue = |dl: &DailyLimit, id: &str| {
        let id = ExpectedIncomeId::new(id).unwrap();
        dl.is_income_overdue(dl.expected_income(&id).unwrap())
    };
    assert!(overdue(&dl, "antes"));
    let last_day = next_day(&dl, date!(2027 - 02 - 28));
    assert!(!overdue(&last_day, "fim"), "o dia 31 vale 28, que é hoje");
    let mut received = last_day;
    received
        .mark_expected_income_received(ExpectedIncomeId::new("antes").unwrap(), NOW)
        .unwrap();
    assert!(!overdue(&received, "antes"));
}

#[test]
fn a_late_income_stops_counting_until_it_arrives() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 26), dec!(0));
    income(&mut dl, "salario", dec!(1240), 26);
    let mut late = next_day(&dl, date!(2026 - 12 - 27));
    assert_eq!(limits(&late), vec![dec!(0); 5]);
    assert_eq!(late.pending_income().amount(), dec!(0));
    late.update_account_balance(account(), AccountKind::Checking, brl(dec!(1200)), NOW)
        .unwrap();
    late.mark_expected_income_received(ExpectedIncomeId::new("salario").unwrap(), NOW)
        .unwrap();
    assert_eq!(limits(&late), vec![dec!(40); 5]);
}

#[test]
fn bills_weigh_only_before_the_income_that_comes_after_them() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    bill(&mut dl, "luz", dec!(40), 24);
    assert_eq!(limits(&dl)[0], dec!(15), "(100 − 40) ÷ 4");
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    bill(&mut dl, "luz", dec!(310), 27);
    assert_eq!(limits(&dl)[0], dec!(25), "vence depois do salário");
    assert_eq!(limits(&dl)[4], dec!(30), "(1.240 − 310) ÷ 31");
}

#[test]
fn an_overdue_bill_still_weighs_before_the_income() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    bill(&mut dl, "luz", dec!(40), 3);
    assert_eq!(limits(&dl)[0], dec!(15));
}

#[test]
fn next_months_bills_and_card_bills_before_the_income_are_kept_aside() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 28), dec!(800));
    income(&mut dl, "salario", dec!(50000), 5);
    assert_eq!(limits(&dl)[0], dec!(100), "800 até 4 de janeiro");
    bill(&mut dl, "luz", dec!(80), 3);
    // A de dezembro está atrasada, e a de janeiro vence antes do salário.
    assert_eq!(limits(&dl)[0], dec!(80));

    let card = CardId::new("nu").unwrap();
    let due = |due, owed| DatedBill {
        due,
        owed: brl(owed),
        installments: brl(dec!(8)),
        is_open: false,
    };
    dl.update_card_open_bill(card.clone(), brl(dec!(400)), NOW)
        .unwrap();
    dl.update_card_bills(
        card,
        vec![
            due(date!(2027 - 01 - 02), dec!(80)),
            due(date!(2027 - 01 - 10), dec!(320)),
        ],
        NOW,
    )
    .unwrap();
    assert_eq!(limits(&dl)[0], dec!(69), "(640 − 88) ÷ 8");
}

#[test]
fn spending_over_the_limit_is_diluted_until_the_income() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    dl.apply_transaction_imported(spend("a", date!(2026 - 12 - 22), dec!(70)), NOW)
        .unwrap();
    assert_eq!(
        limits(&dl)[..5],
        [dec!(25), dec!(10), dec!(10), dec!(10), dec!(40)]
    );
}

#[test]
fn a_deficit_before_the_income_is_paid_by_it_only_once() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 24), dec!(-310));
    income(&mut dl, "salario", dec!(1550), 26);
    let l = limits(&dl);
    assert_eq!(l[0], dec!(-155));
    assert_eq!(l[2], dec!(40), "(1.550 − 310) ÷ 31");
}

#[test]
fn the_limit_does_not_jump_when_the_month_turns() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 28), dec!(80));
    income(&mut dl, "salario", dec!(3100), 5);
    assert_eq!(limits(&dl), vec![dec!(10); 4]);
    let forecast = dl.forecast_next_month(NOW).unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(40)), NOW)
        .unwrap();
    let today = date!(2027 - 01 - 01);
    let month = YearMonth::of(today);
    let january =
        DailyLimit::start_next(DailyLimitId::for_month(month), month, today, &dl, NOW).unwrap();
    assert_eq!(january.days(), forecast.days);
    let l = limits(&january);
    assert_eq!((l[0], l[3], l[4]), (dec!(10), dec!(10), dec!(100)));
    assert!(forecast.is_held_back, "guarda até 4 de fevereiro");
}

#[test]
fn a_day_the_month_does_not_have_is_its_last() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 31), dec!(59));
    income(&mut dl, "salario", dec!(100), 31);
    dl.mark_expected_income_received(ExpectedIncomeId::new("salario").unwrap(), NOW)
        .unwrap();
    let january = DailyLimit::start_next(
        DailyLimitId::for_month(YearMonth::of(date!(2027 - 01 - 31))),
        YearMonth::of(date!(2027 - 01 - 31)),
        date!(2027 - 01 - 31),
        &dl,
        NOW,
    )
    .unwrap();
    // 59 + 100 de hoje até 27 de fevereiro: 28 dias.
    assert_eq!(limits(&january), [dec!(5.67)]);
}

#[test]
fn the_breakdown_says_which_income_it_waits_for() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    let parts = dl.breakdown().unwrap();
    let valid = parts.iter().min_by_key(|p| p.per_day.amount()).unwrap();
    assert_eq!(valid.before_income.as_deref(), Some("salario"));
    assert_eq!(valid.until, date!(2026 - 12 - 25));
    assert_eq!((valid.days, valid.income.amount()), (4, dec!(0)));
    assert_eq!(parts[0].before_income, None);
}

#[test]
fn the_bases_and_due_days_survive_a_restore_after_a_purchase() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    bill(&mut dl, "luz", dec!(40), 24);
    dl.apply_transaction_imported(spend("a", date!(2026 - 12 - 22), dec!(7)), NOW)
        .unwrap();
    let restored = DailyLimit::restore(dl.snapshot()).unwrap();
    assert_eq!(restored.days(), dl.days());
    assert_eq!(restored.snapshot(), dl.snapshot());
}

#[test]
fn a_bill_needs_a_real_due_day() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    for day in [0, 32] {
        let id = FixedBillId::new("luz").unwrap();
        assert_eq!(
            dl.register_fixed_bill(id, brl(dec!(1)), day, NOW),
            Err(DailyLimitError::InvalidDueDay)
        );
    }
}

#[test]
fn a_contribution_weighs_only_at_the_end_of_the_month() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(100));
    income(&mut dl, "salario", dec!(1240), 26);
    dl.set_goal_contribution(SavingsBoxId::new("viagem").unwrap(), brl(dec!(310)), NOW)
        .unwrap();
    let l = limits(&dl);
    assert_eq!((l[0], l[4]), (dec!(25), dec!(30)), "(1.240 − 310) ÷ 31");
}

#[test]
fn the_long_horizon_ends_before_the_first_income_of_the_month_after_next() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 28), dec!(4700));
    let card = CardId::new("nu").unwrap();
    let open = DatedBill {
        due: date!(2027 - 01 - 10),
        owed: brl(dec!(0)),
        installments: brl(dec!(0)),
        is_open: true,
    };
    dl.update_card_bills(card, vec![open], NOW).unwrap();
    income(&mut dl, "a", dec!(1), 10);
    income(&mut dl, "b", dec!(1), 5);
    assert_eq!(limits(&dl)[0], dec!(120.56), "4.702 ÷ 39: até 4/02");
    // A de dezembro, atrasada, a de janeiro e a de fevereiro.
    bill(&mut dl, "luz", dec!(100), 2);
    assert_eq!(limits(&dl)[0], dec!(112.87), "4.402 ÷ 39");
    dl.set_goal_contribution(SavingsBoxId::new("viagem").unwrap(), brl(dec!(50)), NOW)
        .unwrap();
    assert_eq!(limits(&dl)[0], dec!(110.30), "dois aportes: 4.302 ÷ 39");
}

#[test]
fn leftover_cents_do_not_split_equal_days() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 22), dec!(133.33));
    income(&mut dl, "a", dec!(133.35), 26);
    income(&mut dl, "b", dec!(100000), 30);
    assert_eq!(limits(&dl)[..8], [dec!(33.33); 8]);
}

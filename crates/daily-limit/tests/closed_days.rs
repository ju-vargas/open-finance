//! O limite dos dias que já fecharam (CL1).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::{DailyLimit, DailyLimitError, DailyLimitId, Money, YearMonth};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, Month, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn closed(dl: &DailyLimit) -> Vec<(Date, Decimal)> {
    dl.closed_days()
        .iter()
        .map(|(date, limit)| (*date, limit.amount()))
        .collect()
}

#[test]
fn a_new_month_has_no_closed_days() {
    assert!(closed(&daily_limit_with_balance(TODAY, dec!(3000))).is_empty());
}

#[test]
fn the_day_closes_with_its_last_limit_and_keeps_it() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(1500));
    dl.adjust_wallet(brl(dec!(1500)), NOW).unwrap();
    dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
    assert_eq!(closed(&dl), [(TODAY, dec!(200))]);
    dl.adjust_wallet(brl(dec!(700)), NOW).unwrap();
    dl.apply_transaction_imported(spend("late", TODAY, dec!(999)), NOW)
        .unwrap();
    assert_eq!(closed(&dl), [(TODAY, dec!(200))]);
}

#[test]
fn a_skipped_day_has_no_limit() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.advance_day(date!(2026 - 12 - 20), NOW).unwrap();
    dl.advance_day(date!(2026 - 12 - 21), NOW).unwrap();
    let days: Vec<Date> = dl.closed_days().keys().copied().collect();
    assert_eq!(days, [TODAY, date!(2026 - 12 - 20)]);
}

#[test]
fn a_refused_turnover_closes_nothing() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    assert!(dl.advance_day(TODAY, NOW).is_err());
    assert!(dl.advance_day(date!(2027 - 01 - 01), NOW).is_err());
    assert!(closed(&dl).is_empty());
}

#[test]
fn a_negative_limit_is_kept_as_it_was() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(-1500));
    dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
    assert_eq!(closed(&dl), [(TODAY, dec!(-100))]);
}

#[test]
fn the_next_month_starts_empty() {
    let mut december = daily_limit_with_balance(TODAY, dec!(3000));
    december.advance_day(date!(2026 - 12 - 31), NOW).unwrap();
    let january = YearMonth::new(2027, Month::January);
    let next = DailyLimit::start_next(
        DailyLimitId::for_month(january),
        january,
        date!(2027 - 01 - 01),
        &december,
        NOW,
    )
    .unwrap();
    assert!(closed(&next).is_empty());
    assert_eq!(december.today_limit().limit().amount(), dec!(3000));
}

#[test]
fn closed_days_survive_the_snapshot_and_are_validated() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
    let good = dl.snapshot();
    assert_eq!(
        closed(&DailyLimit::restore(good.clone()).unwrap()),
        closed(&dl)
    );
    for (day, limit, error) in [
        (
            date!(2026 - 12 - 01),
            Money::new(dec!(1), "USD").unwrap(),
            DailyLimitError::CurrencyMismatch,
        ),
        (
            date!(2026 - 11 - 30),
            brl(dec!(1)),
            DailyLimitError::DateOutsideMonth,
        ),
        // Hoje ainda não fechou.
        (
            date!(2026 - 12 - 18),
            brl(dec!(1)),
            DailyLimitError::InvalidSnapshot,
        ),
    ] {
        let mut bad = good.clone();
        bad.closed_days.insert(day, limit);
        assert_eq!(DailyLimit::restore(bad).unwrap_err(), error);
    }
}

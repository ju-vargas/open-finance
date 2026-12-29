//! O teto da fatura (BC15).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use daily_limit::{
    BillCeiling, BillCeilingError, BillCeilingEvent, BillCeilingRepository, CardId, CeilingStatus,
    DatedBill, Money, RepositoryError, in_memory::InMemoryBillCeilingRepository,
};
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

const OPENING: Date = date!(2027 - 01 - 04);
const CLOSING: Date = date!(2027 - 02 - 04);

fn card() -> CardId {
    CardId::new("nu").unwrap()
}

/// 400 de parcelas e 100 por dia nos 31 dias: 3.500.
fn ceiling() -> BillCeiling {
    let mut c = BillCeiling::open(
        card(),
        CLOSING,
        OPENING,
        brl(dec!(400)),
        brl(dec!(3100)),
        NOW,
    )
    .unwrap();
    c.take_events();
    c
}

#[test]
fn the_automatic_ceiling_is_what_is_in_the_bill_plus_what_the_limit_allows() {
    let mut c = BillCeiling::open(
        card(),
        CLOSING,
        OPENING,
        brl(dec!(400)),
        brl(dec!(3100)),
        NOW,
    )
    .unwrap();
    assert_eq!(c.amount().amount(), dec!(3500));
    assert_eq!(c.automatic(), c.amount());
    assert!(matches!(
        c.take_events().as_slice(),
        [BillCeilingEvent::BillCeilingSet { .. }]
    ));
    assert_eq!(c.status(OPENING).unwrap(), CeilingStatus::Within);
    assert_eq!(c.days_left(OPENING), 31);
    assert_eq!(c.left_per_day(OPENING).unwrap().amount(), dec!(100));
}

#[test]
fn the_ceiling_stays_while_purchases_change_and_warns_once() {
    let mut c = ceiling();
    let status = |c: &BillCeiling, day| c.status(day).unwrap();
    // No dia 5 de compras, o ritmo é 400 + 5 × 100.
    let day = date!(2027 - 01 - 08);
    c.update_committed(brl(dec!(900)), NOW).unwrap();
    assert_eq!(status(&c, day), CeilingStatus::Within);
    c.update_committed(brl(dec!(900.01)), NOW).unwrap();
    assert_eq!(status(&c, day), CeilingStatus::AheadOfPace);
    c.update_committed(brl(dec!(3500)), NOW).unwrap();
    assert_eq!(status(&c, day), CeilingStatus::AheadOfPace);
    assert!(c.take_events().is_empty());
    c.update_committed(brl(dec!(3600)), NOW).unwrap();
    c.update_committed(brl(dec!(3700)), NOW).unwrap();
    assert_eq!(status(&c, day), CeilingStatus::Exceeded);
    assert_eq!(c.take_events().len(), 1);
    assert_eq!(c.amount().amount(), dec!(3500), "fixo até fechar");
    assert_eq!(c.left().unwrap().amount(), dec!(-200));
    assert_eq!(c.left_per_day(day).unwrap().amount(), dec!(0));
}

#[test]
fn the_user_lowers_it_but_never_passes_the_automatic() {
    let mut c = ceiling();
    c.set_amount(brl(dec!(2000)), NOW).unwrap();
    assert_eq!(c.amount().amount(), dec!(2000));
    assert_eq!(c.automatic().amount(), dec!(3500));
    assert_eq!(
        c.set_amount(brl(dec!(3500.01)), NOW),
        Err(BillCeilingError::AboveAutomatic)
    );
    assert_eq!(
        c.set_amount(brl(dec!(-1)), NOW),
        Err(BillCeilingError::NegativeAmount)
    );
    assert_eq!(
        c.set_amount(Money::new(dec!(1), "USD").unwrap(), NOW),
        Err(BillCeilingError::CurrencyMismatch)
    );
    assert_eq!(c.amount().amount(), dec!(2000));
    // Um engano ao digitar tem volta, até o automático.
    c.set_amount(brl(dec!(3500)), NOW).unwrap();
    // Abaixo do que já está na fatura, já nasce passado.
    c.take_events();
    c.set_amount(brl(dec!(300)), NOW).unwrap();
    assert_eq!(c.status(OPENING).unwrap(), CeilingStatus::Exceeded);
    assert_eq!(c.take_events().len(), 2);
}

#[test]
fn a_closed_bill_gets_no_ceiling() {
    let open = |today| {
        BillCeiling::open(card(), CLOSING, today, brl(dec!(0)), brl(dec!(0)), NOW).map(|_| ())
    };
    assert_eq!(open(CLOSING), Err(BillCeilingError::BillClosed));
    assert_eq!(open(date!(2027 - 02 - 03)), Ok(()));
}

#[test]
fn a_snapshot_restores_the_same_and_a_broken_one_is_refused() {
    let mut c = ceiling();
    c.set_amount(brl(dec!(2000)), NOW).unwrap();
    let s = c.snapshot();
    assert_eq!(BillCeiling::restore(s.clone()).unwrap().snapshot(), s);
    let mut above = s.clone();
    above.amount = brl(dec!(9999));
    assert!(BillCeiling::restore(above).is_err());
    let mut currency = s;
    currency.committed = Money::new(dec!(1), "USD").unwrap();
    assert!(BillCeiling::restore(currency).is_err());
}

fn race(
    write: impl Fn(&InMemoryBillCeilingRepository) -> Result<(), RepositoryError> + Sync,
    repo: &InMemoryBillCeilingRepository,
) -> Vec<Result<(), RepositoryError>> {
    thread::scope(|s| {
        let handles: Vec<_> = (0..2).map(|_| s.spawn(|| write(repo))).collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

#[test]
fn one_ceiling_per_bill_and_one_winner_per_version() {
    let repo = InMemoryBillCeilingRepository::default();
    let barrier = Barrier::new(2);
    let results = race(
        |r| {
            let mut c = ceiling();
            barrier.wait();
            r.add(&mut c)
        },
        &repo,
    );
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));

    let results = race(
        |r| {
            let mut c = r.by_bill(&card(), CLOSING).unwrap().unwrap();
            c.set_amount(brl(dec!(1000)), NOW).unwrap();
            barrier.wait();
            r.save(&mut c)
        },
        &repo,
    );
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
}

#[test]
fn what_the_limit_allows_goes_day_by_day_across_the_month_turn() {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 28), dec!(3500));
    dl.update_card_bills(
        card(),
        vec![DatedBill {
            due: date!(2027 - 01 - 10),
            owed: brl(dec!(0)),
            installments: brl(dec!(0)),
            is_open: true,
        }],
        NOW,
    )
    .unwrap();
    // 3.500 ÷ 35 = 100.
    let until = |dl: &daily_limit::DailyLimit, day| dl.spendable_before(day, NOW).unwrap().amount();
    assert_eq!(until(&dl, date!(2026 - 12 - 30)), dec!(200));
    // Sem receitas, janeiro já guarda para fevereiro: 3.100 ÷ 59 = 52,54.
    assert_eq!(
        until(&dl, date!(2027 - 01 - 04)),
        dec!(400) + dec!(52.54) * dec!(3)
    );
    // O que já foi gasto hoje não se gasta de novo.
    dl.apply_transaction_imported(spend("a", date!(2026 - 12 - 28), dec!(60)), NOW)
        .unwrap();
    assert_eq!(until(&dl, date!(2026 - 12 - 29)), dec!(40));
    // Um limite negativo não tira nada.
    let poor = daily_limit_with_balance(date!(2026 - 12 - 28), dec!(-900));
    assert_eq!(until(&poor, date!(2027 - 01 - 04)), dec!(0));
}

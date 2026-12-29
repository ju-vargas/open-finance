//! Snapshots para o banco local (P6): o estado volta igual, e o `restore`
//! recusa o que o domínio não aceitaria.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{
    FixedBill, FixedBillSnapshot, GoalsError, MatchKind, SavingsBox, SavingsBoxSnapshot,
    Withdrawal, YearMonth,
};
use rust_decimal_macros::dec;
use time::macros::date;

fn busy_box() -> SavingsBox {
    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.match_keyword = Some("caixinha");
    d.contribution_day = Some(12);
    let mut b =
        SavingsBox::create(box_id("viagem"), d, brl(dec!(100)), START_OF_MONTH, NOW).unwrap();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(150)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
    b.record_contribution(
        tx("t2"),
        date!(2026 - 12 - 11),
        brl(dec!(20)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.record_withdrawal(tx("t3"), date!(2026 - 12 - 15), brl(dec!(30)), NOW)
        .unwrap();
    b.record_yield(brl(dec!(2.5)), TODAY, NOW).unwrap();
    b.take_events();
    b
}

#[test]
fn a_box_comes_back_the_same_without_events() {
    let b = busy_box();
    let mut restored = SavingsBox::restore(b.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), b.snapshot());
    assert_eq!(restored.version(), 0);
    assert!(restored.take_events().is_empty());
    assert_eq!(restored.status(), b.status());
    assert_eq!(restored.monthly_contribution(), b.monthly_contribution());

    let mut closed = busy_box();
    closed.close(NOW).unwrap();
    let restored = SavingsBox::restore(closed.snapshot()).unwrap();
    assert!(restored.is_closed());
}

fn refused(change: impl FnOnce(&mut SavingsBoxSnapshot)) -> Option<GoalsError> {
    let mut s = busy_box().snapshot();
    change(&mut s);
    SavingsBox::restore(s).err()
}

#[test]
fn an_invalid_box_snapshot_is_refused() {
    assert_eq!(
        refused(|s| s.goal = brl(dec!(0))),
        Some(GoalsError::NonPositiveGoal)
    );
    assert_eq!(
        refused(|s| s.goal = goals::Money::new(dec!(1200), "USD").unwrap()),
        Some(GoalsError::CurrencyMismatch)
    );
    assert_eq!(
        refused(|s| s.saved_amount = goals::Money::new(dec!(1), "USD").unwrap()),
        Some(GoalsError::CurrencyMismatch)
    );
    assert_eq!(
        refused(|s| s.name = " ".into()),
        Some(GoalsError::InvalidText)
    );
    assert_eq!(
        refused(|s| s.match_keyword = Some("caixinha".into())),
        Some(GoalsError::InvalidText)
    );
    assert_eq!(
        refused(|s| s.contribution_day = Some(0)),
        Some(GoalsError::InvalidDay)
    );
    assert_eq!(
        refused(|s| s.saved_amount = brl(dec!(-1))),
        Some(GoalsError::NegativeSavedAmount)
    );
    assert_eq!(
        refused(|s| s.monthly_contribution = brl(dec!(-1))),
        Some(GoalsError::NegativeAmount)
    );
    assert_eq!(
        refused(|s| s.contributions[0].amount = brl(dec!(0))),
        Some(GoalsError::NonPositiveAmount)
    );
    assert_eq!(
        refused(|s| s.withdrawals[0].amount = brl(dec!(-3))),
        Some(GoalsError::NonPositiveAmount)
    );
    assert_eq!(
        refused(|s| s.contributions[1].transaction_id = tx("t1")),
        Some(GoalsError::InvalidSnapshot)
    );
    assert_eq!(
        refused(|s| s.withdrawals.push(Withdrawal {
            month: december(),
            amount: brl(dec!(1)),
            transaction_id: tx("t2"),
        })),
        Some(GoalsError::InvalidSnapshot)
    );
    assert_eq!(
        refused(|s| s.contributions[1].how = MatchKind::AmountAndDate),
        Some(GoalsError::InvalidSnapshot)
    );
    assert_eq!(
        refused(|s| s.yields_this_month = goals::Money::new(dec!(1), "USD").unwrap()),
        Some(GoalsError::CurrencyMismatch)
    );
}

#[test]
fn a_bill_comes_back_the_same_without_events() {
    let mut b = rent();
    b.mark_paid(december(), tx("t1"), NOW).unwrap();
    b.mark_paid(january(), tx("t2"), NOW).unwrap();
    b.take_events();
    let mut restored = FixedBill::restore(b.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), b.snapshot());
    assert!(restored.take_events().is_empty());
    assert!(restored.is_paid_in(january()));

    let mut removed = rent();
    removed.remove(NOW).unwrap();
    assert!(FixedBill::restore(removed.snapshot()).unwrap().is_removed());
}

fn bill_refused(change: impl FnOnce(&mut FixedBillSnapshot)) -> Option<GoalsError> {
    let mut s = rent().snapshot();
    change(&mut s);
    FixedBill::restore(s).err()
}

#[test]
fn an_invalid_bill_snapshot_is_refused() {
    assert_eq!(
        bill_refused(|s| s.amount = brl(dec!(0))),
        Some(GoalsError::NonPositiveAmount)
    );
    assert_eq!(
        bill_refused(|s| s.amount = goals::Money::new(dec!(10), "USD").unwrap()),
        Some(GoalsError::CurrencyMismatch)
    );
    assert_eq!(
        bill_refused(|s| s.due_day = 32),
        Some(GoalsError::InvalidDay)
    );
    assert_eq!(
        bill_refused(|s| s.description = "".into()),
        Some(GoalsError::InvalidText)
    );
    assert_eq!(
        bill_refused(|s| s.match_keyword = Some("aluguel".into())),
        Some(GoalsError::InvalidText)
    );
    assert_eq!(
        bill_refused(|s| {
            s.payments.insert(december(), tx("t1"));
            s.payments
                .insert(YearMonth::new(2027, time::Month::February), tx("t1"));
        }),
        Some(GoalsError::InvalidSnapshot)
    );
}

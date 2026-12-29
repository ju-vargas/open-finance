//! Invariantes e regras da FixedBill (G7, G9, G12, G15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{BillState, FixedBill, FixedBillStatus, GoalsError, GoalsEvent};
use rust_decimal_macros::dec;

// ---- Invariante: só existe pelo cadastro do usuário ----
// No domínio, o único jeito de criar uma FixedBill é `register`, o comando
// RegisterFixedBill. O reconhecimento (G4) só lê contas já cadastradas.

#[test]
fn registering_announces_amount_and_due_day() {
    let mut b = rent();
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::FixedBillRegistered {
            fixed_bill_id: bill_id("aluguel"),
            occurred_on: NOW,
            amount: brl(dec!(2000)),
            due_day: 5,
        }]
    );
    assert_eq!(b.description(), "Aluguel");
    assert_eq!(b.amount(), brl(dec!(2000)));
    assert_eq!(b.due_day(), 5);
    assert_eq!(
        b.status_in(december()),
        FixedBillStatus {
            month: december(),
            value: BillState::ToPay
        }
    );
}

#[test]
fn amount_day_and_texts_are_validated() {
    let register = |d| FixedBill::register(bill_id("x"), d, NOW);
    for amount in [dec!(0), dec!(-1)] {
        assert_eq!(
            register(bill_details(amount, 5)).err(),
            Some(GoalsError::NonPositiveAmount),
            "{amount}"
        );
    }
    for day in [0, 32] {
        assert_eq!(
            register(bill_details(dec!(10), day)).err(),
            Some(GoalsError::InvalidDay),
            "{day}"
        );
    }
    let mut d = bill_details(dec!(10), 5);
    d.description = " ";
    assert_eq!(register(d).err(), Some(GoalsError::InvalidText));
    let long_keyword = "K".repeat(65);
    let mut d = bill_details(dec!(10), 5);
    d.match_keyword = Some(long_keyword.as_str());
    assert_eq!(register(d).err(), Some(GoalsError::InvalidText));
    let mut d = bill_details(dec!(10), 5);
    d.amount = goals::Money::new(dec!(10), "USD").unwrap();
    assert_eq!(register(d).err(), Some(GoalsError::CurrencyMismatch));
    let mut d = bill_details(dec!(10), 5);
    d.match_keyword = Some(" aluguel ");
    assert_eq!(register(d).unwrap().match_keyword(), Some("ALUGUEL"));
}

#[test]
fn paying_marks_the_month_and_announces_with_the_transaction() {
    let mut b = rent();
    b.take_events();
    b.mark_paid(december(), tx("t1"), NOW).unwrap();
    assert!(b.is_paid_in(december()));
    assert!(!b.is_paid_in(january()));
    let paid = FixedBillStatus {
        month: december(),
        value: BillState::Paid,
    };
    assert_eq!(b.status_in(december()), paid);
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::FixedBillPaid {
            fixed_bill_id: bill_id("aluguel"),
            occurred_on: NOW,
            amount: brl(dec!(2000)),
            month_status: paid,
            transaction_id: tx("t1"),
        }]
    );
}

#[test]
fn one_payment_per_month_and_the_same_one_is_idempotent() {
    let mut b = rent();
    b.mark_paid(december(), tx("t1"), NOW).unwrap();
    b.take_events();
    b.mark_paid(december(), tx("t1"), NOW).unwrap();
    assert!(b.take_events().is_empty());
    assert_eq!(
        b.mark_paid(december(), tx("t2"), NOW),
        Err(GoalsError::AlreadyPaidThisMonth)
    );
    assert_eq!(b.paid_transaction(december()), Some(&tx("t1")));
    b.mark_paid(january(), tx("t2"), NOW).unwrap();
    assert!(b.is_paid_in(january()));
}

#[test]
fn updating_changes_the_details_and_announces() {
    let mut b = rent();
    b.take_events();
    let mut d = bill_details(dec!(2100), 10);
    d.description = "Aluguel novo";
    b.update(d, NOW).unwrap();
    assert_eq!(b.amount(), brl(dec!(2100)));
    assert_eq!(b.due_day(), 10);
    assert_eq!(b.description(), "Aluguel novo");
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::FixedBillUpdated {
            fixed_bill_id: bill_id("aluguel"),
            occurred_on: NOW,
            amount: brl(dec!(2100)),
            due_day: 10,
        }]
    );
    assert_eq!(
        b.update(bill_details(dec!(0), 10), NOW),
        Err(GoalsError::NonPositiveAmount)
    );
    assert_eq!(b.amount(), brl(dec!(2100)));
}

#[test]
fn a_removed_bill_stays_removed_and_accepts_nothing() {
    let mut b = rent();
    b.take_events();
    b.remove(NOW).unwrap();
    assert!(b.is_removed());
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::FixedBillRemoved {
            fixed_bill_id: bill_id("aluguel"),
            occurred_on: NOW,
        }]
    );
    b.remove(NOW).unwrap();
    assert!(b.take_events().is_empty());
    assert_eq!(
        b.mark_paid(december(), tx("t1"), NOW),
        Err(GoalsError::Removed)
    );
    assert_eq!(
        b.update(bill_details(dec!(10), 5), NOW),
        Err(GoalsError::Removed)
    );
}

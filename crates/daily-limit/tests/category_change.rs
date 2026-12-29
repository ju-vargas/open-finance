//! A reação do SpendingCategory a CategoryChanged (TC2).
#![allow(clippy::unwrap_used)]

use daily_limit::inbound::{CashExpenseRecorded, CategoryChanged, ExpenseRef};
use daily_limit::{
    CashExpenseId, Money, SpendingCategory, SpendingCategoryError, SpendingCategoryEvent,
    SpendingCategoryId, YearMonth,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};

const TODAY: Date = date!(2026 - 12 - 17);
const NOW: OffsetDateTime = datetime!(2026-12-17 13:00 UTC);

fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

fn category(name: &str) -> SpendingCategory {
    let id = SpendingCategoryId::new(&name.to_lowercase()).unwrap();
    SpendingCategory::new(id, name, "BRL").unwrap()
}

fn recorded(category: &str, date: Date, amount: Decimal) -> CashExpenseRecorded {
    CashExpenseRecorded {
        cash_expense_id: CashExpenseId::new("e").unwrap(),
        date,
        amount: brl(amount),
        category: category.into(),
    }
}

fn changed(from: &str, to: &str, amount: Decimal) -> CategoryChanged {
    CategoryChanged {
        expense: ExpenseRef::CashExpense(CashExpenseId::new("e").unwrap()),
        date: TODAY,
        amount: brl(amount),
        previous_category: from.into(),
        category: to.into(),
    }
}

fn total(c: &SpendingCategory) -> Decimal {
    c.month_total(YearMonth::of(TODAY)).amount()
}

#[test]
fn each_side_applies_its_part_and_twice_is_the_same() {
    let (mut old, mut new) = (category("Mercado"), category("Lazer"));
    old.apply_cash_expense_recorded(recorded("Mercado", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    for _ in 0..2 {
        for side in [&mut old, &mut new] {
            side.apply_category_changed(changed("MERCADO", "lazer", dec!(30)), TODAY, NOW)
                .unwrap();
        }
        assert_eq!((total(&old), total(&new)), (dec!(0), dec!(30)));
    }
    // A importação repetida não devolve o gasto à categoria antiga.
    old.apply_cash_expense_recorded(recorded("Mercado", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    assert_eq!(total(&old), dec!(0));
    // De volta: as duas já viram este gasto, e mesmo assim ele muda.
    for side in [&mut old, &mut new] {
        side.apply_category_changed(changed("Lazer", "Mercado", dec!(30)), TODAY, NOW)
            .unwrap();
    }
    assert_eq!((total(&old), total(&new)), (dec!(30), dec!(0)));
}

#[test]
fn the_new_category_can_deviate() {
    let mut new = category("Lazer");
    let mut before = recorded("Lazer", date!(2026 - 11 - 10), dec!(100));
    before.cash_expense_id = CashExpenseId::new("nov").unwrap();
    new.apply_cash_expense_recorded(before, TODAY, NOW).unwrap();
    new.take_events();
    new.apply_category_changed(changed("Mercado", "Lazer", dec!(121)), TODAY, NOW)
        .unwrap();
    let events = new.take_events();
    assert!(matches!(
        events.as_slice(),
        [SpendingCategoryEvent::SpendingDeviationDetected { .. }]
    ));
}

#[test]
fn an_unrelated_category_or_a_bad_amount_is_refused() {
    let mut other = category("Farmácia");
    let apply = |c: &mut SpendingCategory, amount| {
        c.apply_category_changed(changed("Mercado", "Lazer", amount), TODAY, NOW)
    };
    assert_eq!(
        apply(&mut other, dec!(30)),
        Err(SpendingCategoryError::WrongCategory)
    );
    assert_eq!(
        apply(&mut category("Lazer"), dec!(-30)),
        Err(SpendingCategoryError::NonPositiveAmount)
    );
}

#[test]
fn an_import_after_the_change_does_not_count_in_the_old_category() {
    let mut old = category("Mercado");
    old.apply_category_changed(changed("Mercado", "Lazer", dec!(30)), TODAY, NOW)
        .unwrap();
    old.apply_cash_expense_recorded(recorded("Mercado", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    assert_eq!(total(&old), dec!(0));
}

//! A lista única das próximas faturas e o aviso de quando nada cabe (CD1, CD2).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use app::{
    BudgetBillView, CardBudgetView, CardView, InstallmentPurchaseView, InstallmentScheduleView,
    ScheduledBillView,
};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromStr;
use time::macros::date;
use time::{Date, Month};
use ui::later_bills::{bill_texts, items_note, later_bills, shortfall_message};

fn dec(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

fn due(month: u8) -> Date {
    Date::from_calendar_date(2027, Month::try_from(month).unwrap(), 10).unwrap()
}

/// Uma fatura fechada em dezembro, a aberta em janeiro e mais duas.
fn card(id: &str) -> CardView {
    let bill = |due, amount: &str, is_open| ScheduledBillView {
        due,
        installments: amount.into(),
        other: "0.00".into(),
        total: amount.into(),
        is_open,
    };
    let part = |amount: &str, is_forecast| Some((amount.to_owned(), is_forecast));
    CardView {
        id: id.into(),
        name: id.into(),
        owed: "0.00".into(),
        days: Some((4, 10)),
        bills: None,
        schedule: Some(InstallmentScheduleView {
            bills: vec![
                bill(date!(2026 - 12 - 10), "400.00", false),
                bill(due(1), "490.00", true),
                bill(due(2), "490.00", false),
                bill(due(3), "400.00", false),
            ],
            purchases: vec![
                InstallmentPurchaseView {
                    name: "TENIS".into(),
                    installments: vec![None, part("90.00", false), part("90.00", false), None],
                    remaining: "180.00".into(),
                    last_due: due(2),
                },
                InstallmentPurchaseView {
                    name: "NOTEBOOK".into(),
                    installments: vec![
                        part("400.00", false),
                        part("400.00", false),
                        part("400.00", false),
                        part("400.00", true),
                    ],
                    remaining: "1200.00".into(),
                    last_due: due(3),
                },
            ],
        }),
    }
}

fn budget(per_bill: &str, bills: &[(&str, &str, &str)]) -> CardBudgetView {
    CardBudgetView {
        income: "5000.00".into(),
        fixed_bills: "1500.00".into(),
        goal_contributions: "300.00".into(),
        off_card: "3500.00".into(),
        off_card_days: 90,
        off_card_expenses: vec![],
        per_bill: per_bill.into(),
        bills: bills
            .iter()
            .map(|(month, used, room)| BudgetBillView {
                month: (*month).into(),
                used: (*used).into(),
                room: (*room).into(),
            })
            .collect(),
        cards: vec![],
        has_card_without_dates: false,
    }
}

#[test]
fn the_list_starts_after_the_open_bill_and_its_items_add_up() {
    let budget = budget(
        "1000.00",
        &[
            ("2027-01", "1600.00", "-600.00"),
            ("2027-02", "490.00", "510.00"),
            ("2027-03", "400.00", "600.00"),
        ],
    );
    let bills = later_bills(&[card("a")], Some(&budget));
    let months: Vec<_> = bills.iter().map(|b| b.month.as_str()).collect();
    assert_eq!(months, ["2027-02", "2027-03"]);
    let items = |i: usize| -> Vec<_> {
        let items = bills[i].items.iter();
        items
            .map(|x| (x.name.as_str(), x.amount, x.is_forecast))
            .collect()
    };
    assert_eq!(
        items(0),
        [("NOTEBOOK", dec("400"), false), ("TENIS", dec("90"), false)]
    );
    assert_eq!(items(1), [("NOTEBOOK", dec("400"), true)]);
    assert_eq!(bills[0].room, Some(dec("510")));
    for bill in &bills {
        assert_eq!(bill.other, Decimal::ZERO);
        assert_eq!(
            bill.items.iter().map(|i| i.amount).sum::<Decimal>(),
            bill.used
        );
    }
}

#[test]
fn what_is_not_an_installment_has_its_own_line() {
    let budget = budget(
        "1000.00",
        &[
            ("2027-01", "0.00", "1000.00"),
            ("2027-02", "620.00", "380.00"),
        ],
    );
    let bills = later_bills(&[card("a")], Some(&budget));
    assert_eq!((bills[0].items.len(), bills[0].other), (2, dec("130")));
}

#[test]
fn without_a_budget_the_list_shows_the_installments_of_every_card() {
    let bills = later_bills(&[card("a"), card("b")], None);
    assert_eq!(bills.len(), 2);
    assert_eq!(bills[0].used, dec("980"));
    assert_eq!(bills[0].room, None);
    assert_eq!(bills[0].items.len(), 4);
}

#[test]
fn a_bill_says_how_much_it_has_of_how_much_fits() {
    let bills = [("2027-01", "0", "0"), ("2027-02", "490.00", "510.00")];
    let mut bill = later_bills(&[card("a")], Some(&budget("1000.00", &bills))).remove(0);
    assert_eq!(
        bill_texts(&bill, Some(dec("1000"))),
        (
            "R$ 490,00 de R$ 1.000,00".to_owned(),
            Some(("Ainda cabem R$ 510,00".to_owned(), false))
        )
    );
    bill.room = Some(dec("-20.10"));
    assert_eq!(
        bill_texts(&bill, Some(dec("469.90"))).1,
        Some(("Passa R$ 20,10 do que cabe".to_owned(), true))
    );
    // Se nada cabe em mês nenhum, o aviso é um só, em cima da lista.
    for nothing_fits in [None, Some(dec("0")), Some(dec("-300"))] {
        assert_eq!(
            bill_texts(&bill, nothing_fits),
            ("R$ 490,00".to_owned(), None)
        );
    }
}

#[test]
fn a_bill_counts_its_installments() {
    let bills = later_bills(&[card("a")], None);
    assert_eq!(items_note(&bills[0]), "2 parcelas");
    assert_eq!(items_note(&bills[1]), "1 parcela");
}

#[test]
fn the_warning_says_how_much_is_missing_and_the_largest_weight() {
    assert_eq!(shortfall_message(&budget("0.01", &[])), None);
    let mut b = budget("-300.00", &[]);
    let text = shortfall_message(&b).unwrap();
    assert!(text.contains("faltam R$ 300,00 por mês"), "{text}");
    assert!(
        text.contains("o gasto médio fora do cartão, de R$ 3.500,00"),
        "{text}"
    );
    assert!(text.contains("Não se repete"), "{text}");
    b.fixed_bills = "4000.00".into();
    let text = shortfall_message(&b).unwrap();
    assert!(text.contains("as contas fixas, de R$ 4.000,00"), "{text}");
    assert!(!text.contains("Não se repete"), "{text}");
}

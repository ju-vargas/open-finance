//! Os textos do gráfico das parcelas (BC13).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use app::{InstallmentPurchaseView, InstallmentScheduleView, ScheduledBillView};
use rust_decimal::Decimal;
use time::macros::date;
use ui::installment_chart::{
    bill_segments, month_label, purchase_colors, purchase_note, whole_reais,
};

#[test]
fn the_year_shows_in_january_and_in_the_first_column() {
    assert_eq!(month_label(date!(2027 - 03 - 10), false), "mar");
    assert_eq!(month_label(date!(2027 - 03 - 10), true), "mar 27");
    assert_eq!(month_label(date!(2027 - 01 - 10), false), "jan 27");
}

#[test]
fn amounts_over_the_bars_have_no_cents() {
    assert_eq!(whole_reais("1234.60"), "R$ 1.235");
    assert_eq!(whole_reais("0.00"), "R$ 0");
}

#[test]
fn a_purchase_says_until_when_and_how_much_is_left() {
    let mut p = InstallmentPurchaseView {
        name: "NOTEBOOK".into(),
        installments: vec![],
        remaining: "800.00".into(),
        last_due: date!(2027 - 03 - 10),
    };
    assert_eq!(purchase_note(&p), "Até mar 27 · faltam R$ 800,00");
    p.remaining = "0.00".into();
    assert_eq!(
        purchase_note(&p),
        "Última parcela já lançada, na fatura de mar 27"
    );
}

fn purchase(name: &str, amount: &str, remaining: &str) -> InstallmentPurchaseView {
    InstallmentPurchaseView {
        name: name.into(),
        installments: vec![Some((amount.into(), false))],
        remaining: remaining.into(),
        last_due: date!(2027 - 03 - 10),
    }
}

#[test]
fn the_pieces_of_a_bill_add_up_to_its_total() {
    let schedule = InstallmentScheduleView {
        bills: vec![ScheduledBillView {
            due: date!(2027 - 01 - 10),
            installments: "500.00".into(),
            other: "70.00".into(),
            total: "570.00".into(),
            is_open: true,
        }],
        purchases: vec![
            purchase("TENIS", "90.00", "90.00"),
            purchase("NOTEBOOK", "400.00", "2800.00"),
        ],
    };
    let pieces: Vec<_> = bill_segments(&schedule, 0)
        .into_iter()
        .map(|s| (s.name, s.amount))
        .collect();
    assert_eq!(
        pieces,
        [
            ("NOTEBOOK".to_owned(), Decimal::from(400)),
            ("TENIS".to_owned(), Decimal::from(90)),
            ("Outras parcelas".to_owned(), Decimal::from(10)),
            ("Outras compras".to_owned(), Decimal::from(70)),
        ]
    );
    assert!(bill_segments(&schedule, 1).is_empty());
}

#[test]
fn only_the_six_with_the_most_left_have_their_own_color() {
    let purchases: Vec<_> = (1..=8)
        .map(|i| purchase("X", "10.00", &format!("{i}0.00")))
        .collect();
    let colors = purchase_colors(&purchases);
    assert_eq!(colors[0], colors[1]);
    let own: std::collections::BTreeSet<_> = colors[2..].iter().collect();
    assert_eq!(own.len(), 6);
    assert!(!own.contains(&colors[0]));
}

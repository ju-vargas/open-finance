//! Os textos do orçamento do cartão (OC5).

use app::{OffCardExpenseView, SimulatedInstallmentView};
use time::macros::date;
use ui::card_budget::{
    expense_note, off_card_note, parse_installments, room_text, simulation_message,
};

fn bill(month: &str, room: &str) -> SimulatedInstallmentView {
    SimulatedInstallmentView {
        month: month.into(),
        amount: "100.00".into(),
        room: room.into(),
    }
}

#[test]
fn the_room_says_when_the_bill_is_over() {
    assert_eq!(
        room_text("cabem", "1234.50"),
        ("cabem R$ 1.234,50".into(), false)
    );
    assert_eq!(
        room_text("sobram", "0.00"),
        ("sobram R$ 0,00".into(), false)
    );
    assert_eq!(
        room_text("cabem", "-20.10"),
        ("passa R$ 20,10".into(), true)
    );
}

#[test]
fn installments_go_from_one_to_forty_eight() {
    assert_eq!(parse_installments(""), Some(1));
    assert_eq!(parse_installments(" 48 "), Some(48));
    for bad in ["0", "49", "-1", "2x", "300"] {
        assert_eq!(parse_installments(bad), None, "{bad}");
    }
}

#[test]
fn the_simulation_names_the_first_bill_that_is_over() {
    let fits = [bill("2027-01", "0.00"), bill("2027-02", "5.00")];
    assert_eq!(
        simulation_message(&fits),
        ("Cabe em todas as faturas.".into(), false)
    );
    let one = [bill("2027-01", "1.00"), bill("2027-02", "-5.00")];
    assert_eq!(
        simulation_message(&one),
        ("Passa do que cabe na fatura de fevereiro.".into(), true)
    );
    let two = [bill("2027-03", "-1.00"), bill("2027-04", "-5.00")];
    assert_eq!(
        simulation_message(&two),
        (
            "Passa do que cabe em 2 faturas. A primeira é a de março.".into(),
            true
        )
    );
}

#[test]
fn without_history_the_note_warns_that_the_value_is_high() {
    assert!(off_card_note(0).contains("está alto"));
    assert!(off_card_note(91).contains("91 dias"));
}

#[test]
fn an_expense_says_how_much_it_weighs_or_that_it_is_out() {
    let mut e = OffCardExpenseView {
        transaction_id: "t".into(),
        date: date!(2026 - 11 - 10),
        description: "LOJA".into(),
        note: None,
        amount: "3000.00".into(),
        per_month: "989.01".into(),
        is_one_off: false,
    };
    assert_eq!(expense_note(&e), "10 de novembro, pesa R$ 989,01 por mês");
    e.is_one_off = true;
    assert_eq!(expense_note(&e), "10 de novembro, fora da média");
}

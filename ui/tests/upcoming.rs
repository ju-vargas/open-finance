//! "Até o fim do mês" e o mês em dias (VS5, VS6).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use app::{ExpectedIncomeView, FixedBillView, SavingsBoxStatusView, SavingsBoxView};
use rust_decimal::Decimal;
use ui::upcoming::{
    BillState, bill_summary, income_state, income_summary, month_days, sorted_bills, upcoming,
};

fn bill(name: &str, amount: &str, day: u8, paid: bool, overdue: bool) -> FixedBillView {
    FixedBillView {
        id: name.into(),
        description: name.into(),
        amount: amount.into(),
        due_day: day,
        match_keyword: None,
        paid_this_month: paid,
        overdue,
    }
}

fn income(name: &str, amount: &str, day: u8, received: bool) -> ExpectedIncomeView {
    ExpectedIncomeView {
        id: name.into(),
        description: name.into(),
        amount: amount.into(),
        day,
        match_keyword: None,
        received,
        overdue: false,
    }
}

fn savings(name: &str, due: &str, done: &str, status: SavingsBoxStatusView) -> SavingsBoxView {
    SavingsBoxView {
        id: name.into(),
        name: name.into(),
        goal: "1000.00".into(),
        deadline: "2027-12-31".into(),
        saved: "0.00".into(),
        monthly_contribution: due.into(),
        contributed_this_month: done.into(),
        contribution_day: None,
        match_keyword: None,
        bank_group: None,
        status,
        contribution_missed: false,
    }
}

#[test]
fn what_is_still_open_comes_by_day_with_its_sign() {
    let bills = [
        bill("Luz", "186.40", 27, false, false),
        bill("Internet", "119.90", 15, false, true),
        bill("Aluguel", "1850.00", 5, true, false),
    ];
    let incomes = [
        income("Aula", "850.00", 29, false),
        income("Salário", "4200.00", 5, true),
    ];
    let boxes = [savings(
        "Viagem",
        "700.00",
        "100.00",
        SavingsBoxStatusView::InProgress,
    )];
    let lines = upcoming(&bills, &incomes, &boxes, 20, 31);
    let seen: Vec<_> = lines
        .iter()
        .map(|l| (l.day, l.name.as_str(), l.detail, l.amount.as_str(), l.late))
        .collect();
    assert_eq!(
        seen,
        [
            (15, "Internet", "Conta fixa atrasada", "− R$ 119,90", true),
            (
                20,
                "Aporte em Viagem",
                "Aporte do mês",
                "− R$ 600,00",
                false
            ),
            (27, "Luz", "Conta fixa a pagar", "− R$ 186,40", false),
            (29, "Aula", "Receita a receber", "+ R$ 850,00", false),
        ]
    );
}

#[test]
fn a_late_income_says_it_is_out_of_the_limit() {
    let mut late = income("Salário", "4200.00", 5, false);
    late.overdue = true;
    let lines = upcoming(&[], &[late], &[], 15, 31);
    assert_eq!(lines[0].detail, "Receita atrasada, fora do limite até cair");
    assert!(lines[0].late);
}

#[test]
fn an_income_says_if_it_came_is_coming_or_is_late() {
    let mut i = income("Salário", "4200.00", 5, true);
    assert_eq!(income_state(&i), "recebida");
    i.received = false;
    assert_eq!(income_state(&i), "a receber");
    i.overdue = true;
    assert_eq!(income_state(&i), "atrasada, fora do limite até cair");
}

#[test]
fn only_boxes_in_progress_ask_for_a_contribution() {
    use SavingsBoxStatusView::*;
    let boxes = [
        savings("a", "700.00", "700.00", FulfilledThisMonth),
        savings("b", "700.00", "0.00", Concluded),
        savings("c", "700.00", "0.00", DeadlinePassed),
        savings("d", "0.00", "0.00", InProgress),
    ];
    assert!(upcoming(&[], &[], &boxes, 15, 31).is_empty());
}

#[test]
fn a_box_uses_its_own_day_and_says_when_it_was_missed() {
    let mut b = savings("a", "10.00", "0.00", SavingsBoxStatusView::InProgress);
    b.contribution_day = Some(31);
    b.contribution_missed = true;
    let lines = upcoming(&[], &[], &[b], 15, 30);
    assert_eq!(lines[0].day, 30, "o mês não tem dia 31");
    assert_eq!(lines[0].detail, "Aporte do mês perdido");
    assert!(lines[0].late);
}

#[test]
fn the_summaries_split_done_and_pending() {
    let s = income_summary(&[
        income("a", "7000.00", 5, true),
        income("b", "1000.00", 29, false),
    ]);
    assert_eq!(s.pending, "R$ 1.000,00");
    assert_eq!(s.done, "R$ 7.000,00");
    assert_eq!(s.total, "R$ 8.000,00");
    assert_eq!(s.done_percent, Decimal::new(875, 1));
    let empty = bill_summary(&[]);
    assert_eq!(empty.total, "R$ 0,00");
    assert_eq!(empty.done_percent, Decimal::ZERO);
}

#[test]
fn late_bills_come_first_and_paid_ones_last() {
    let list = sorted_bills(vec![
        bill("paga", "1.00", 1, true, false),
        bill("depois", "1.00", 28, false, false),
        bill("antes", "1.00", 20, false, false),
        bill("atrasada", "1.00", 25, false, true),
    ]);
    let names: Vec<_> = list.iter().map(|b| b.description.as_str()).collect();
    assert_eq!(names, ["atrasada", "antes", "depois", "paga"]);
}

#[test]
fn a_day_shows_its_worst_bill_and_lists_them_all() {
    let days = month_days(
        &[
            bill("Luz", "10.00", 10, true, false),
            bill("Gás", "20.00", 10, false, true),
            bill("Fim", "30.00", 31, false, false),
        ],
        28,
    );
    assert_eq!(days.len(), 28);
    assert_eq!(days[9].state, Some(BillState::Late));
    assert_eq!(
        days[9].label,
        "Luz: R$ 10,00 · paga\nGás: R$ 20,00 · atrasada"
    );
    assert_eq!(days[27].state, Some(BillState::Due), "dia 31 em fevereiro");
    assert_eq!(days[0].state, None);
}

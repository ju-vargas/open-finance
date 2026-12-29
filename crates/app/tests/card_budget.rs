//! Quanto cabe no cartão por mês (OC1–OC5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, AppError, CardBudgetView, FixedBillInput, SavingsBoxInput};
use common::*;
use ingestion::{SourceCard, SourceInstallment, SourceSnapshot, SourceTransaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn on_card(card: &str, tx: SourceTransaction) -> SourceTransaction {
    SourceTransaction {
        account_id: None,
        card_id: Some(card.into()),
        ..tx
    }
}

fn card(id: &str, name: &str, installments: Vec<SourceInstallment>) -> SourceCard {
    SourceCard {
        id: id.into(),
        name: name.into(),
        open_bill: dec!(300),
        currency: "BRL".into(),
        future_installments: installments,
    }
}

fn installment(on: Date, amount: Decimal, description: &str) -> SourceInstallment {
    SourceInstallment {
        date: on,
        amount,
        currency: "BRL".into(),
        description: description.into(),
        category: None,
    }
}

fn sync(app: &App<ManualClock>, cards: Vec<SourceCard>, transactions: Vec<SourceTransaction>) {
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards,
        ..snapshot(vec![src_account("c", dec!(5000))], transactions)
    }))
    .unwrap();
}

fn salary(app: &App<ManualClock>, amount: Decimal) {
    app.register_expected_income("s", "Salário", amount, 5, None)
        .unwrap();
}

fn rent(app: &App<ManualClock>) {
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(1000),
            due_day: 10,
            match_keyword: Some("IMOBILIARIA"),
        },
    )
    .unwrap();
}

/// Hoje é 17/12/2026. A fatura aberta do Nu vence em 10/01.
fn example() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let nov = date!(2026 - 11 - 10);
    sync(
        &app,
        vec![card(
            "nu",
            "Nu",
            vec![installment(date!(2027 - 01 - 20), dec!(-50), "TENIS 2/3")],
        )],
        vec![
            // Antes dos 3 meses: não conta, e diz que eles estão completos.
            src_tx("old", "c", date!(2026 - 08 - 20), dec!(-999), "PADARIA"),
            src_tx("a", "c", date!(2026 - 09 - 02), dec!(-300), "MERCADO"),
            src_tx("b", "c", nov, dec!(-610), "PIX FEIRA"),
            src_tx("rent", "c", nov, dec!(-1000), "BOLETO IMOBILIARIA"),
            src_tx("cdb", "c", nov, dec!(-700), "APLICACAO CDB"),
            src_tx("pay", "c", nov, dec!(4000), "SALARIO"),
            on_card("nu", src_tx("shop", "", nov, dec!(-800), "LOJA")),
            src_tx("dec", "c", TODAY, dec!(-77), "PADARIA"),
            on_card("nu", src_tx("tv", "", TODAY, dec!(-400), "TV")),
        ],
    );
    app.record_cash_expense("e", nov, dec!(0.60), "Bala", "Mercado")
        .unwrap();
    rent(&app);
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app
}

fn budget(app: &App<ManualClock>) -> CardBudgetView {
    app.card_budget().unwrap().unwrap()
}

fn bills(b: &CardBudgetView) -> Vec<(&str, &str, &str)> {
    b.bills
        .iter()
        .map(|b| (b.month.as_str(), b.used.as_str(), b.room.as_str()))
        .collect()
}

#[test]
fn the_budget_is_what_the_income_leaves_for_the_card() {
    let app = example();
    assert!(app.card_budget().unwrap().is_none(), "sem receitas");
    salary(&app, dec!(4000));
    app.create_savings_box(
        "viagem",
        SavingsBoxInput {
            name: "Viagem",
            goal: dec!(600),
            deadline: date!(2027 - 02 - 28),
            contribution_day: None,
            match_keyword: None,
        },
        dec!(0),
    )
    .unwrap();
    let b = budget(&app);
    assert_eq!(b.income, "4000.00");
    assert_eq!(b.fixed_bills, "1000.00");
    assert_eq!(b.goal_contributions, "200.00");
    // 300 + 610 + 0,60 em 91 dias. Sem o aluguel de antes do cadastro.
    assert_eq!((b.off_card.as_str(), b.off_card_days), ("300.20", 91));
    assert_eq!(b.per_bill, "2499.80");
    assert_eq!(
        bills(&b),
        [
            ("2027-01", "400.00", "2099.80"),
            ("2027-02", "50.00", "2449.80"),
            // Prevista pelo número (BC13).
            ("2027-03", "50.00", "2449.80"),
        ]
    );
    assert!(!b.has_card_without_dates);
}

#[test]
fn a_fixed_bill_paid_on_the_card_is_not_taken_twice() {
    let app = App::in_memory(ManualClock::at(TODAY));
    rent(&app);
    salary(&app, dec!(4000));
    sync(
        &app,
        vec![card("nu", "Nu", vec![])],
        vec![
            on_card("nu", src_tx("r", "", TODAY, dec!(-1000), "IMOBILIARIA")),
            on_card("nu", src_tx("x", "", TODAY, dec!(-30), "LOJA")),
        ],
    );
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let b = budget(&app);
    assert_eq!(bills(&b), [("2027-01", "30.00", "2970.00")]);
    assert_eq!((b.off_card.as_str(), b.off_card_days), ("0.00", 0));
}

#[test]
fn cards_share_the_budget_of_the_month_their_bills_are_due() {
    let app = App::in_memory(ManualClock::at(TODAY));
    salary(&app, dec!(1000));
    let buy = |card, id, amount| on_card(card, src_tx(id, "", TODAY, amount, id));
    sync(
        &app,
        vec![
            card("nu", "Nu", vec![]),
            card("azul", "azul", vec![]),
            card("x", "X", vec![]),
        ],
        vec![
            buy("nu", "a", dec!(-100)),
            buy("azul", "b", dec!(-200)),
            buy("x", "c", dec!(-5)),
        ],
    );
    assert!(app.card_budget().unwrap().is_none(), "sem as datas");
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.set_billing_cycle("azul", 2, 8).unwrap();
    let b = budget(&app);
    assert_eq!(bills(&b), [("2027-01", "300.00", "700.00")]);
    let names: Vec<&str> = b.cards.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["azul", "Nu"]);
    assert!(b.has_card_without_dates);
}

#[test]
fn an_import_that_starts_in_the_middle_averages_only_its_days() {
    let app = App::in_memory(ManualClock::at(TODAY));
    salary(&app, dec!(1000));
    sync(
        &app,
        vec![card("nu", "Nu", vec![])],
        vec![src_tx("a", "c", date!(2026 - 11 - 21), dec!(-100), "A")],
    );
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let b = budget(&app);
    assert_eq!((b.off_card.as_str(), b.off_card_days), ("300.00", 10));
}

#[test]
fn a_simulated_purchase_shows_what_is_left_in_each_bill() {
    let app = example();
    salary(&app, dec!(4000));
    let before = budget(&app);
    let shown: Vec<(String, String, String)> = app
        .simulate_card_purchase("nu", dec!(10000), 4)
        .unwrap()
        .into_iter()
        .map(|i| (i.month, i.amount, i.room))
        .collect();
    let expected = [
        ("2027-01", "2500.00", "-200.20"),
        ("2027-02", "2500.00", "149.80"),
        ("2027-03", "2500.00", "149.80"),
        ("2027-04", "2500.00", "199.80"),
    ]
    .map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()));
    assert_eq!(shown, expected);
    assert!(budget(&app) == before, "nada é gravado");
}

#[test]
fn an_invalid_simulation_is_refused() {
    let app = example();
    let simulate = |card, amount, n| app.simulate_card_purchase(card, amount, n).err();
    assert_eq!(
        simulate("nu", dec!(10), 1),
        Some(AppError::UnknownCard),
        "sem receitas não há orçamento"
    );
    salary(&app, dec!(4000));
    for (amount, n) in [
        (dec!(0), 1),
        (dec!(-5), 1),
        (dec!(1.005), 1),
        (dec!(10), 0),
        (dec!(10), 49),
    ] {
        assert_eq!(
            simulate("nu", amount, n),
            Some(AppError::InvalidPurchase),
            "{amount} em {n}"
        );
    }
    assert_eq!(simulate("x", dec!(10), 1), Some(AppError::UnknownCard));
    assert_eq!(
        simulate("nu", Decimal::MAX, 1),
        Some(AppError::InvalidPurchase)
    );
}

#[test]
fn the_automatic_ceiling_never_passes_the_budget() {
    let app = example();
    // 5.000 na conta deixariam gastar mais do que os 1.500 do orçamento.
    salary(&app, dec!(2800.20));
    let c = &app.bill_ceilings().unwrap()[0];
    assert_eq!(budget(&app).per_bill, "1500.00");
    assert_eq!(c.automatic, "1500.00", "400 já comprados e 1.100 que cabem");

    let app = example();
    salary(&app, dec!(1000));
    let c = &app.bill_ceilings().unwrap()[0];
    assert_eq!(c.automatic, "400.00", "nada mais cabe");
}

#[test]
fn an_installment_still_to_enter_the_open_bill_counts_once() {
    let app = App::in_memory(ManualClock::at(TODAY));
    salary(&app, dec!(1000));
    sync(
        &app,
        vec![card(
            "nu",
            "Nu",
            vec![installment(date!(2026 - 12 - 28), dec!(-70), "TENIS 2/2")],
        )],
        vec![on_card("nu", src_tx("a", "", TODAY, dec!(-30), "LOJA"))],
    );
    app.set_billing_cycle("nu", 4, 10).unwrap();
    assert_eq!(bills(&budget(&app)), [("2027-01", "100.00", "900.00")]);
}

fn largest(b: &CardBudgetView) -> Vec<(&str, &str, bool)> {
    b.off_card_expenses
        .iter()
        .map(|e| {
            (
                e.transaction_id.as_str(),
                e.per_month.as_str(),
                e.is_one_off,
            )
        })
        .collect()
}

#[test]
fn a_one_off_expense_leaves_the_average_and_nothing_else() {
    let app = example();
    salary(&app, dec!(4000));
    let before = budget(&app);
    // Sem o aluguel, a aplicação, o cartão, os meses antigos e dezembro.
    assert_eq!(
        largest(&before),
        [("b", "201.10", false), ("a", "98.90", false)]
    );
    let limit = app.today_limit().unwrap().limit;
    app.mark_one_off_expense("b", true).unwrap();
    let b = budget(&app);
    assert_eq!((b.off_card.as_str(), b.off_card_days), ("99.10", 91));
    assert_eq!(b.per_bill, "2900.90");
    assert_eq!(largest(&b), [("b", "201.10", true), ("a", "98.90", false)]);
    assert_eq!(app.today_limit().unwrap().limit, limit);
    let nov = app.calendar(Some("2026-11")).unwrap();
    assert_eq!(nov.summary.unwrap().account.everyday, "1610.00");

    app.mark_one_off_expense("b", false).unwrap();
    assert!(budget(&app) == before);
}

#[test]
fn only_an_expense_can_be_marked_as_one_off() {
    let app = example();
    for id in ["pay", "cdb", "nada", ""] {
        assert_eq!(
            app.mark_one_off_expense(id, true),
            Err(AppError::UnknownExpense),
            "{id}"
        );
    }
}

#[test]
fn the_ten_largest_expenses_are_listed_and_the_marked_ones_always() {
    let app = App::in_memory(ManualClock::at(TODAY));
    salary(&app, dec!(4000));
    let nov = date!(2026 - 11 - 10);
    let transactions = (1..=13)
        .map(|n| {
            let id = format!("t{n}");
            src_tx(&id, "c", nov, Decimal::from(-n), &id)
        })
        .collect();
    sync(&app, vec![card("nu", "Nu", vec![])], transactions);
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.mark_one_off_expense("t1", true).unwrap();
    let b = budget(&app);
    let ids: Vec<&str> = largest(&b).iter().map(|e| e.0).collect();
    assert_eq!(
        ids,
        [
            "t13", "t12", "t11", "t10", "t9", "t8", "t7", "t6", "t5", "t4", "t1"
        ]
    );
}

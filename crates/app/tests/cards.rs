//! A aba Cartão: as datas e as faturas (BC5, BC6).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, AppError, CardView};
use common::*;
use ingestion::{SourceCard, SourceInstallment, SourceSnapshot, SourceTransaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn card_tx(id: &str, on: Date, amount: Decimal) -> SourceTransaction {
    SourceTransaction {
        account_id: None,
        card_id: Some("nu".into()),
        ..src_tx(id, "", on, amount, id)
    }
}

/// Hoje é 17/12/2026.
fn synced() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let mut other = card_tx("outro", date!(2026 - 12 - 15), dec!(-999));
    other.card_id = Some("azul".into());
    let card = |id: &str, name: &str, owed| SourceCard {
        id: id.into(),
        name: name.into(),
        open_bill: owed,
        currency: "BRL".into(),
        future_installments: vec![],
    };
    let mut nu = card("nu", "Nu", dec!(300));
    nu.future_installments = vec![SourceInstallment {
        date: date!(2027 - 01 - 20),
        amount: dec!(-45.5),
        currency: "BRL".into(),
        description: "TENIS 2/2".into(),
        category: None,
    }];
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![nu, card("azul", "azul", dec!(999))],
        ..snapshot(
            vec![src_account("c", dec!(5000))],
            vec![
                card_tx("antes", date!(2026 - 12 - 03), dec!(-70)),
                card_tx("mercado", date!(2026 - 12 - 10), dec!(-400)),
                src_tx("pix", "c", date!(2026 - 12 - 10), dec!(-80), "PIX"),
                other,
            ],
        )
    }))
    .unwrap();
    app
}

fn nu(app: &App<ManualClock>) -> CardView {
    app.cards()
        .unwrap()
        .into_iter()
        .find(|c| c.id == "nu")
        .unwrap()
}

#[test]
fn cards_come_by_name_and_without_dates_have_no_bills() {
    let cards = synced().cards().unwrap();
    let names: Vec<_> = cards.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["azul", "Nu"]);
    assert_eq!(cards[1].owed, "300.00");
    assert!(cards.iter().all(|c| c.days.is_none() && c.bills.is_none()));
}

#[test]
fn with_dates_the_bill_is_split_with_this_cards_purchases_only() {
    let app = synced();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let card = nu(&app);
    assert_eq!(card.days, Some((4, 10)));
    let bills = card.bills.unwrap();
    assert_eq!(bills.open.closing, date!(2027 - 01 - 04));
    assert_eq!(bills.open.due, date!(2027 - 01 - 10));
    assert_eq!(bills.open.purchases, "400.00");
    assert_eq!(bills.open.paid_ahead, "100.00");
    assert_eq!(bills.open.owed, "300.00");
    assert!(bills.closed.is_none());
    assert_eq!(bills.later.len(), 1);
    assert_eq!(bills.later[0].due, date!(2027 - 02 - 10));
    assert_eq!(bills.later[0].installments, "45.50");
}

#[test]
fn the_dates_change_the_limit_and_the_breakdown_right_away() {
    let app = synced();
    let owed_now = app.limit_breakdown().unwrap();
    // (5.000 − 300 − 999) ÷ 15.
    assert_eq!(owed_now.today_limit, "246.73");
    assert_eq!(owed_now.balance, "3701.00");
    assert!(owed_now.card_bills.is_none() && owed_now.two_months.is_none());

    app.set_billing_cycle("nu", 4, 10).unwrap();
    let b = app.limit_breakdown().unwrap();
    // Dois prazos: (5.000 − 999) ÷ 15 = 266,73 e, o menor,
    // (5.000 − 999 − 300) ÷ 46. A parcela só vence em fevereiro.
    assert_eq!(b.today_limit, "80.45");
    assert_eq!(app.today_limit().unwrap().limit, "80.45");
    assert_eq!(b.day_base, "5000.00");
    assert_eq!(b.balance, "5000.00");
    assert_eq!(b.card_bills.as_deref(), Some("1299.00"));
    assert_eq!(b.remaining_days, 46);
    let two = b.two_months.unwrap();
    assert!(two.until_next_month);
    assert_eq!(two.other_limit, "266.73");
    assert_eq!(two.next_month_income, "0.00");
    assert_eq!(two.next_month_bills, "300.00");

    app.set_billing_cycle("nu", 20, 27).unwrap();
    assert_eq!(nu(&app).days, Some((20, 27)));
    // Agora a fatura vence neste mês.
    let two = app.limit_breakdown().unwrap().two_months.unwrap();
    assert_eq!(two.other_limit, "246.73");
}

#[test]
fn next_salary_enters_the_limit_and_a_purchase_counts_once() {
    let app = synced();
    app.register_expected_income("sal", "Salário", dec!(4600), 5, None)
        .unwrap();
    app.mark_expected_income_received("sal").unwrap();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    // (3.701 + 4.600) ÷ 50: até 4 de fevereiro.
    assert_eq!(app.today_limit().unwrap().limit, "166.02");

    let source = |id: &str, owed| SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: owed,
            currency: "BRL".into(),
            future_installments: vec![],
        }],
        ..snapshot(
            vec![src_account("c", dec!(5000))],
            vec![card_tx(id, TODAY, dec!(-100))],
        )
    };
    app.sync_open_finance(&FakeSource::new(source("tenis", dec!(400))))
        .unwrap();
    let today = app.today_limit().unwrap();
    assert_eq!(today.limit, "166.02");
    assert_eq!(today.spent, "100.00");
    assert!(app.refusals().is_empty());
}

#[test]
fn a_reserved_installment_is_not_todays_spending() {
    let app = synced();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let card = |owed, future: Vec<SourceInstallment>| SourceCard {
        id: "nu".into(),
        name: "Nu".into(),
        open_bill: owed,
        currency: "BRL".into(),
        future_installments: future,
    };
    let part = SourceInstallment {
        date: TODAY,
        amount: dec!(-60),
        currency: "BRL".into(),
        description: "p".into(),
        category: None,
    };
    let with = |card, txs| SourceSnapshot {
        cards: vec![card],
        ..snapshot(vec![src_account("c", dec!(5000))], txs)
    };
    app.sync_open_finance(&FakeSource::new(with(card(dec!(300), vec![part]), vec![])))
        .unwrap();
    let before = app.today_limit().unwrap();
    app.sync_open_finance(&FakeSource::new(with(
        card(dec!(360), vec![]),
        vec![card_tx("p", TODAY, dec!(-60))],
    )))
    .unwrap();
    assert!(app.today_limit().unwrap() == before);
    let day = |app: &App<ManualClock>| app.calendar(None).unwrap().days[16].spent.clone();
    assert_eq!(day(&app), "0.00", "o calendário também não a mostra");
    let categories = app.category_expenses("Mercado", "2026-12").unwrap();
    assert!(
        categories
            .iter()
            .any(|e| e.description.as_deref() == Some("p")),
        "a categoria a mostra"
    );
}

#[test]
fn invalid_dates_and_unknown_cards_are_refused() {
    let app = synced();
    for (closing, due) in [(0, 10), (4, 32), (4, 4)] {
        assert_eq!(
            app.set_billing_cycle("nu", closing, due).unwrap_err(),
            AppError::InvalidBillingCycle
        );
    }
    for id in ["outro", ""] {
        assert_eq!(
            app.set_billing_cycle(id, 4, 10).unwrap_err(),
            AppError::UnknownCard
        );
    }
    assert!(nu(&app).days.is_none());
}

#[test]
fn each_bill_lists_its_installments() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let future = |name: &str, on, amount| SourceInstallment {
        date: on,
        amount,
        currency: "BRL".into(),
        description: name.into(),
        category: None,
    };
    let mut other = card_tx("OUTRO 1/2", date!(2026 - 12 - 15), dec!(-9));
    other.card_id = Some("azul".into());
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: dec!(500),
            currency: "BRL".into(),
            future_installments: vec![
                future("TENIS 3/3", date!(2027 - 02 - 20), dec!(-30)),
                future("NOTEBOOK 4/10", date!(2027 - 01 - 12), dec!(-400)),
                future("TENIS 2/3", date!(2027 - 01 - 08), dec!(-30)),
                future("CURSO 1/2", date!(2026 - 12 - 28), dec!(-60)),
            ],
        }],
        ..snapshot(
            vec![],
            vec![
                card_tx("NOTEBOOK 3/10", date!(2026 - 12 - 12), dec!(-400)),
                card_tx("VELHA 1/5", date!(2026 - 12 - 01), dec!(-5)),
                card_tx("ESTORNO 1/2", date!(2026 - 12 - 13), dec!(5)),
                card_tx("PADARIA", date!(2026 - 12 - 13), dec!(-7)),
                other,
            ],
        )
    }))
    .unwrap();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let card = nu(&app);
    let schedule = card.schedule.unwrap();
    assert_eq!(schedule.bills[0].total, "467.00", "400 + 60 + 7");
    assert_eq!(schedule.bills[0].other, "7.00");
    assert!(schedule.bills[0].is_open);
    let last = schedule.purchases.last().unwrap();
    assert_eq!(
        (last.name.as_str(), last.remaining.as_str()),
        ("NOTEBOOK", "2800.00")
    );
    assert_eq!(last.installments[1], Some(("400.00".into(), false)));
    assert_eq!(last.installments[2], Some(("400.00".into(), true)));
    let bills = card.bills.unwrap();
    let shown = |items: &[app::InstallmentView]| -> Vec<(String, String, bool)> {
        items
            .iter()
            .map(|i| (i.description.clone(), i.amount.clone(), i.charged))
            .collect()
    };
    let row = |name: &str, amount: &str, charged| (name.to_owned(), amount.to_owned(), charged);
    assert_eq!(
        shown(&bills.open.installments),
        [
            row("NOTEBOOK 3/10", "400.00", true),
            row("CURSO 1/2", "60.00", false)
        ],
        "nem a fatura passada, nem estorno, compra à vista ou outro cartão"
    );
    assert_eq!(bills.later.len(), 2);
    assert_eq!(
        shown(&bills.later[0].items),
        [
            row("TENIS 2/3", "30.00", false),
            row("NOTEBOOK 4/10", "400.00", false)
        ]
    );
    assert_eq!(bills.later[0].installments, "430.00");
    assert_eq!(
        shown(&bills.later[1].items),
        [row("TENIS 3/3", "30.00", false)]
    );
}

#[test]
fn the_ceiling_opens_by_itself_stays_fixed_and_can_only_go_down() {
    use app::CeilingStatus;
    let app = synced();
    assert!(app.bill_ceilings().unwrap().is_empty(), "sem as datas");
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let list = app.bill_ceilings().unwrap();
    assert_eq!(list.len(), 1);
    let c = &list[0];
    // 400 já comprados, 80,45 em cada um dos 15 dias de dezembro e, sem
    // receitas, 41,50 nos 3 de janeiro.
    assert_eq!(c.automatic, "1731.25");
    assert_eq!(c.amount, c.automatic);
    assert_eq!(c.purchases, "400.00", "e não o que falta pagar");
    assert_eq!(c.days_left, 18);
    assert!(c.status == CeilingStatus::Within);

    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: dec!(1300),
            currency: "BRL".into(),
            future_installments: vec![],
        }],
        ..snapshot(
            vec![src_account("c", dec!(5000))],
            vec![card_tx("tv", TODAY, dec!(-1000))],
        )
    }))
    .unwrap();
    let c = &app.bill_ceilings().unwrap()[0];
    assert_eq!(c.automatic, "1731.25", "fixo até fechar");
    assert_eq!(c.committed, "1400.00");
    assert_eq!(c.left, "331.25");
    assert!(c.status == CeilingStatus::AheadOfPace);

    assert_eq!(
        app.set_bill_ceiling("nu", dec!(2000)),
        Err(AppError::CeilingAboveAutomatic)
    );
    assert_eq!(
        app.set_bill_ceiling("nu", dec!(-1)),
        Err(AppError::InvalidBillCeiling)
    );
    for card in ["azul", "x"] {
        assert_eq!(
            app.set_bill_ceiling(card, dec!(1)),
            Err(AppError::UnknownCard)
        );
    }
    app.set_bill_ceiling("nu", dec!(1200)).unwrap();
    let c = &app.bill_ceilings().unwrap()[0];
    assert_eq!((c.amount.as_str(), c.left.as_str()), ("1200.00", "-200.00"));
    assert!(c.status == CeilingStatus::Exceeded);
}

#[test]
fn a_new_bill_gets_a_new_ceiling() {
    let app = synced();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.bill_ceilings().unwrap();
    app.set_bill_ceiling("nu", dec!(500)).unwrap();
    app.clock().set(date!(2027 - 01 - 04));
    let c = &app.bill_ceilings().unwrap()[0];
    assert_eq!(c.closing, date!(2027 - 02 - 04));
    assert_eq!(c.purchases, "0.00");
    assert_eq!(c.coming, "45.50", "a parcela que já vence nela");
    assert_eq!(c.amount, c.automatic, "o valor baixado era da outra");
}

//! O calendário de gastos e limites (CL1–CL3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{
    App, CalendarDayView, CalendarEventKind, CalendarView, DayPhase, FixedBillInput,
    LimitPeriodView, MonthSummaryView, SavingsBoxInput,
};
use common::*;
use ingestion::{
    AccountKind, SourceAccount, SourceCard, SourceInstallment, SourceSnapshot, SourceTransaction,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn sync(app: &App<ManualClock>, balance: Decimal, transactions: Vec<SourceTransaction>) {
    app.sync_open_finance(&FakeSource::new(snapshot(
        vec![src_account("c", balance)],
        transactions,
    )))
    .unwrap();
}

fn day(view: &CalendarView, on: Date) -> &CalendarDayView {
    view.days.iter().find(|d| d.date == on).unwrap()
}

#[test]
fn an_empty_app_shows_the_whole_month() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let view = app.calendar(None).unwrap();
    assert_eq!(
        view.months,
        ["2026-09", "2026-10", "2026-11", "2026-12", "2027-01"]
    );
    assert_eq!(view.month, "2026-12");
    let dates: Vec<u8> = view.days.iter().map(|d| d.date.day()).collect();
    assert_eq!(dates, (1..=31).collect::<Vec<u8>>());
    assert!(view.days.iter().all(|d| d.spent == "0.00"));
}

#[test]
fn past_today_and_next_days_each_have_their_limit() {
    let clock = ManualClock::at(TODAY);
    let app = App::in_memory(clock);
    sync(&app, dec!(1500), vec![]);
    app.clock().set(date!(2026 - 12 - 19));
    sync(
        &app,
        dec!(1300),
        vec![
            src_tx("a", "c", TODAY, dec!(-150), "ATRASADA"),
            src_tx("b", "c", date!(2026 - 12 - 19), dec!(-50), "HOJE"),
        ],
    );
    let view = app.calendar(None).unwrap();

    let first = day(&view, TODAY);
    assert_eq!(first.phase, DayPhase::Past);
    assert_eq!(first.limit.as_deref(), Some("100.00"));
    assert_eq!(first.spent, "150.00");

    let skipped = day(&view, date!(2026 - 12 - 18));
    assert_eq!(
        (skipped.phase, skipped.limit.as_deref()),
        (DayPhase::Past, None)
    );

    let today = day(&view, date!(2026 - 12 - 19));
    let start = app.today_limit().unwrap();
    assert_eq!(today.phase, DayPhase::Today);
    assert_eq!(today.limit.as_deref(), Some(start.limit.as_str()));
    assert_eq!(today.spent, start.spent);
    assert_eq!(today.spent, "50.00");

    let next = day(&view, date!(2026 - 12 - 20));
    assert_eq!(next.phase, DayPhase::Next);
    assert!(next.limit.is_some());
}

#[test]
fn cash_counts_on_its_day() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.record_cash_expense("e", date!(2026 - 12 - 10), dec!(12.5), "Feira", "Lazer")
        .unwrap();
    app.record_cash_expense("f", date!(2026 - 12 - 10), dec!(7.5), "Feira", "Mercado")
        .unwrap();
    let view = app.calendar(None).unwrap();
    assert_eq!(day(&view, date!(2026 - 12 - 10)).spent, "20.00");
}

#[test]
fn a_past_month_keeps_only_the_limits_that_were_recorded() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 29)));
    sync(&app, dec!(300), vec![]);
    app.clock().set(date!(2026 - 12 - 30));
    app.today_limit().unwrap();
    app.clock().set(date!(2027 - 01 - 02));
    let view = app.calendar(Some("2026-12")).unwrap();
    assert!(view.days.iter().all(|d| d.phase == DayPhase::Past));
    let limits: Vec<(u8, &str)> = view
        .days
        .iter()
        .filter_map(|d| Some((d.date.day(), d.limit.as_deref()?)))
        .collect();
    // O dia 31 era só previsão: o app não foi aberto nele.
    assert_eq!(limits, [(29, "100.00"), (30, "150.00")]);
}

#[test]
fn an_unknown_month_becomes_the_current_one() {
    let app = App::in_memory(ManualClock::at(TODAY));
    for month in ["2026-08", "2027-02", "x"] {
        assert_eq!(app.calendar(Some(month)).unwrap().month, "2026-12");
    }
}

#[test]
fn a_bill_recognized_in_the_next_month_leaves_its_original_day() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 31)));
    let paid_on = date!(2026 - 12 - 31);
    let transactions = vec![
        src_tx("t1", "c", paid_on, dec!(-600), "BOLETO IMOBILIARIA"),
        src_tx("t2", "c", paid_on, dec!(-40), "PADARIA"),
    ];
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(600),
            due_day: 31,
            match_keyword: Some("IMOBILIARIA"),
        },
    )
    .unwrap();
    app.clock().set(date!(2027 - 01 - 02));
    sync(&app, dec!(1000), transactions);
    let view = app.calendar(Some("2026-12")).unwrap();
    assert_eq!(day(&view, paid_on).spent, "40.00");
}

#[test]
fn a_payment_from_before_the_bill_existed_still_counts_as_spending() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let paid_on = date!(2026 - 11 - 17);
    sync(
        &app,
        dec!(1000),
        vec![
            src_tx("nov", "c", paid_on, dec!(-600), "BOLETO IMOBILIARIA"),
            src_tx("dez", "c", TODAY, dec!(-601), "BOLETO IMOBILIARIA"),
        ],
    );
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(600),
            due_day: 17,
            match_keyword: Some("IMOBILIARIA"),
        },
    )
    .unwrap();
    let november = app.calendar(Some("2026-11")).unwrap();
    assert_eq!(day(&november, paid_on).spent, "600.00");
    assert_eq!(day(&app.calendar(None).unwrap(), TODAY).spent, "0.00");
}

#[test]
fn next_month_shows_the_forecast_and_what_falls_on_each_day() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: dec!(300),
            currency: "BRL".into(),
            future_installments: vec![SourceInstallment {
                date: date!(2027 - 01 - 02),
                amount: dec!(-50),
                currency: "BRL".into(),
                description: "TENIS 2/2".into(),
                category: None,
            }],
        }],
        ..snapshot(vec![src_account("c", dec!(1500))], vec![])
    }))
    .unwrap();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.register_expected_income("s", "Salário", dec!(3000), 5, None)
        .unwrap();
    app.mark_expected_income_received("s").unwrap();
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(800),
            due_day: 31,
            match_keyword: None,
        },
    )
    .unwrap();

    let view = app.calendar(Some("2027-01")).unwrap();
    assert_eq!(view.month, "2027-01");
    assert_eq!(view.days.len(), 31);
    let f = view.forecast.clone().unwrap();
    assert_eq!(f.income, "3000.00");
    assert_eq!(f.card_bills, "350.00");
    assert_eq!(f.fixed_bills, "800.00");
    let periods: Vec<(u8, u8)> = f
        .periods
        .iter()
        .map(|p| (p.first_day, p.last_day))
        .collect();
    assert_eq!(periods, [(1, 4), (5, 31)], "o salário cai no dia 5");
    for d in &view.days {
        let of_day = |p: &&LimitPeriodView| (p.first_day..=p.last_day).contains(&d.date.day());
        let period = f.periods.iter().find(of_day).unwrap();
        assert_eq!(d.phase, DayPhase::Next);
        assert_eq!(d.limit.as_ref(), Some(&period.limit));
    }
    let events = |on| -> Vec<(CalendarEventKind, String, String)> {
        day(&view, on)
            .events
            .iter()
            .map(|e| (e.kind, e.description.clone(), e.amount.clone()))
            .collect()
    };
    let one = |kind, name: &str, amount: &str| vec![(kind, name.to_owned(), amount.to_owned())];
    assert_eq!(
        events(date!(2027 - 01 - 05)),
        one(CalendarEventKind::Income, "Salário", "3000.00")
    );
    assert_eq!(
        events(date!(2027 - 01 - 10)),
        one(CalendarEventKind::CardBill, "Fatura Nu", "350.00")
    );
    assert_eq!(
        events(date!(2027 - 01 - 31)),
        one(CalendarEventKind::FixedBill, "Aluguel", "800.00")
    );
    // Ver a previsão não muda nada: janeiro só nasce quando chega.
    assert!(app.calendar(None).unwrap().forecast.is_none());
    assert_eq!(app.calendar(Some("2027-02")).unwrap().month, "2026-12");
}

// ---------- o resumo do mês (CL6) ----------

fn summary(app: &App<ManualClock>, month: &str) -> MonthSummaryView {
    app.calendar(Some(month)).unwrap().summary.unwrap()
}

/// Do saldo do começo ao do fim, na ordem de `AccountFlowView`.
fn flow(s: &MonthSummaryView) -> [&str; 10] {
    let a = &s.account;
    [
        &a.start,
        &a.income,
        &a.everyday,
        &a.committed,
        &a.card_bills,
        &a.invested,
        &a.redeemed,
        &a.withdrawn,
        &a.own_transfers,
        &a.end,
    ]
}

/// Na conta, no cartão e em dinheiro.
fn per_day(s: &MonthSummaryView) -> [&str; 3] {
    [&s.per_day.account, &s.per_day.card, &s.per_day.wallet]
}

fn purchases(s: &MonthSummaryView) -> Vec<(Option<Date>, &str)> {
    s.card
        .iter()
        .map(|c| (c.period.as_ref().map(|p| p.due), c.amount.as_str()))
        .collect()
}

/// O primeiro e o último dia das compras de cada fatura.
fn purchase_days(s: &MonthSummaryView) -> Vec<(Date, Option<Date>)> {
    s.card
        .iter()
        .filter_map(|c| c.period.as_ref())
        .map(|p| (p.first, p.last))
        .collect()
}

fn on_card(tx: SourceTransaction) -> SourceTransaction {
    SourceTransaction {
        account_id: None,
        card_id: Some("nu".into()),
        ..tx
    }
}

fn card(future_installments: Vec<SourceInstallment>) -> SourceCard {
    SourceCard {
        id: "nu".into(),
        name: "Nu".into(),
        open_bill: dec!(300),
        currency: "BRL".into(),
        future_installments,
    }
}

fn savings_box(match_keyword: Option<&str>) -> SavingsBoxInput<'_> {
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(1500),
        deadline: date!(2027 - 02 - 28),
        contribution_day: None,
        match_keyword,
    }
}

#[test]
fn a_past_month_goes_from_its_first_balance_to_its_last() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let nov = |d| date!(2026 - 11 - 01).replace_day(d).unwrap();
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![card(vec![])],
        ..snapshot(
            vec![src_account("c", dec!(1000))],
            vec![
                src_tx("old", "c", date!(2026 - 10 - 20), dec!(-9), "PADARIA"),
                src_tx("early", "c", date!(2026 - 10 - 30), dec!(900), "SALARIO"),
                src_tx("pay", "c", nov(5), dec!(3000), "SALARIO"),
                src_tx("pix", "c", nov(6), dec!(50), "PIX RECEBIDO"),
                on_card(src_tx("buy", "c", nov(7), dec!(-300), "LOJA")),
                on_card(src_tx(
                    "before",
                    "c",
                    date!(2026 - 10 - 25),
                    dec!(-7),
                    "LOJA",
                )),
                on_card(src_tx(
                    "after",
                    "c",
                    date!(2026 - 12 - 03),
                    dec!(-8),
                    "LOJA",
                )),
                // O pagamento da fatura não conta a compra outra vez.
                src_tx("bill", "c", nov(10), dec!(-300), "PAGAMENTO DE FATURA"),
                on_card(src_tx("paid", "c", nov(10), dec!(300), "PAGAMENTO")),
                // Nem o saque, o gasto em dinheiro.
                src_tx("atm", "c", nov(11), dec!(-100), "SAQUE 24H"),
                src_tx("cdb", "c", nov(12), dec!(700), "RESGATE CDB"),
                src_tx("save", "c", nov(13), dec!(-2000), "APLICACAO CDB"),
                src_tx("rice", "c", nov(14), dec!(-40), "MERCADO"),
                // Depois do mês: só muda o saldo até ele.
                src_tx("dec", "c", date!(2026 - 12 - 02), dec!(-310), "PIX"),
            ],
        )
    }))
    .unwrap();
    app.record_cash_expense("e", nov(12), dec!(60), "Feira", "Mercado")
        .unwrap();

    let s = summary(&app, "2026-11");
    // 1.000 hoje, e 310 saíram em dezembro.
    assert_eq!(
        flow(&s),
        [
            "0.00", "3050.00", "40.00", "0.00", "300.00", "2000.00", "700.00", "100.00", "0.00",
            "1310.00"
        ]
    );
    assert_eq!(purchases(&s), [(None, "300.00")]);
    assert_eq!(s.wallet, "60.00");
    assert_eq!(per_day(&s), ["1.33", "10.00", "2.00"], "em 30 dias");
    assert_eq!(s.since, None);
    assert!(s.spendable.is_none(), "o mês já acabou");
}

#[test]
fn the_current_month_ends_with_todays_balance() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        dec!(1430),
        vec![
            src_tx("old", "c", date!(2026 - 11 - 20), dec!(-9), "PADARIA"),
            src_tx("a", "c", date!(2026 - 12 - 02), dec!(-100), "MERCADO"),
            src_tx("b", "c", TODAY, dec!(-70), "MERCADO"),
            src_tx("f", "c", date!(2026 - 12 - 20), dec!(-40), "AGENDADA"),
        ],
    );
    let s = summary(&app, "2026-12");
    let a = &s.account;
    assert_eq!(
        [&a.start, &a.everyday, &a.end],
        ["1600.00", "170.00", "1430.00"]
    );
    assert_eq!(per_day(&s), ["10.00", "0.00", "0.00"], "170 em 17 dias");
    let view = app.calendar(None).unwrap();
    assert_eq!(day(&view, date!(2026 - 12 - 20)).spent, "40.00");
}

#[test]
fn only_checking_accounts_count_and_own_transfers_are_apart() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let savings = SourceAccount {
        kind: AccountKind::Savings,
        ..src_account("p", dec!(5000))
    };
    app.sync_open_finance(&FakeSource::new(snapshot(
        vec![src_account("c", dec!(100)), savings],
        vec![
            src_tx("out", "c", TODAY, dec!(-250), "TRANSFERENCIA"),
            src_tx("in", "p", TODAY, dec!(250), "TRANSFERENCIA"),
        ],
    )))
    .unwrap();
    let s = summary(&app, "2026-12");
    let a = &s.account;
    assert_eq!(
        [&a.start, &a.income, &a.own_transfers, &a.end],
        ["350.00", "0.00", "-250.00", "100.00"]
    );
}

#[test]
fn debit_and_credit_are_left_to_spend_apart() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_expected_income("s", "Salário", dec!(3000), 20, None)
        .unwrap();
    app.register_fixed_bill(
        "luz",
        FixedBillInput {
            description: "Luz",
            amount: dec!(150),
            due_day: 28,
            match_keyword: None,
        },
    )
    .unwrap();
    app.set_wallet(dec!(50)).unwrap();
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![card(vec![])],
        ..snapshot(
            vec![src_account("c", dec!(1000))],
            vec![
                src_tx("t", "c", TODAY, dec!(-80), "MERCADO"),
                on_card(src_tx("a", "c", date!(2026 - 12 - 03), dec!(-90), "LOJA")),
                on_card(src_tx("b", "c", TODAY, dec!(-300), "LOJA B")),
            ],
        )
    }))
    .unwrap();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    let s = summary(&app, "2026-12");
    assert_eq!(
        purchases(&s),
        [
            (Some(date!(2026 - 12 - 10)), "90.00"),
            (Some(date!(2027 - 01 - 10)), "300.00")
        ]
    );
    assert_eq!(
        purchase_days(&s),
        [
            (date!(2026 - 12 - 01), Some(date!(2026 - 12 - 03))),
            (date!(2026 - 12 - 04), None)
        ]
    );
    let left = s.spendable.unwrap();
    // 1.000 na conta, já sem os 80, 50 na carteira, 3.000 e a luz. A fatura
    // só vence em janeiro.
    assert_eq!(left.account, "3900.00");
    let ceiling = &app.bill_ceilings().unwrap()[0];
    assert_eq!(left.cards.len(), 1);
    assert_eq!(left.cards[0].left, ceiling.left);
    assert_eq!(left.cards[0].closing, date!(2027 - 01 - 04));
    assert!(summary(&app, "2026-11").spendable.is_none());
}

#[test]
fn the_purchases_of_a_past_month_end_with_it() {
    // Em 2 de dezembro, a fatura das compras desde 4 de novembro ainda está
    // aberta.
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 02)));
    app.sync_open_finance(&FakeSource::new(SourceSnapshot {
        cards: vec![card(vec![])],
        ..snapshot(
            vec![src_account("c", dec!(1000))],
            vec![
                on_card(src_tx("a", "c", date!(2026 - 11 - 02), dec!(-90), "LOJA")),
                on_card(src_tx("b", "c", date!(2026 - 11 - 07), dec!(-30), "LOJA")),
                on_card(src_tx("d", "c", date!(2026 - 12 - 01), dec!(-20), "LOJA")),
            ],
        )
    }))
    .unwrap();
    app.set_billing_cycle("nu", 4, 10).unwrap();
    assert_eq!(
        purchase_days(&summary(&app, "2026-11")),
        [
            (date!(2026 - 11 - 01), Some(date!(2026 - 11 - 03))),
            (date!(2026 - 11 - 04), Some(date!(2026 - 11 - 30)))
        ]
    );
    let december = summary(&app, "2026-12");
    assert_eq!(purchase_days(&december), [(date!(2026 - 12 - 01), None)]);
    // Fechando no dia 3, hoje é o último dia desta fatura, e ainda recebe compras.
    app.set_billing_cycle("nu", 3, 10).unwrap();
    let december = summary(&app, "2026-12");
    assert_eq!(purchase_days(&december), [(date!(2026 - 12 - 01), None)]);
}

#[test]
fn what_is_missing_in_the_account_is_negative() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(&app, dec!(-500), vec![]);
    let left = summary(&app, "2026-12").spendable.unwrap();
    assert_eq!(left.account, "-500.00");
    assert!(left.cards.is_empty());
}

#[test]
fn a_fixed_bill_and_a_contribution_count_once_and_apart() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(600),
            due_day: 17,
            match_keyword: Some("IMOBILIARIA"),
        },
    )
    .unwrap();
    app.create_savings_box("viagem", savings_box(Some("caixinha viagem")), dec!(0))
        .unwrap();
    sync(
        &app,
        dec!(1000),
        vec![
            src_tx("t1", "c", TODAY, dec!(-600), "BOLETO IMOBILIARIA"),
            src_tx("t2", "c", TODAY, dec!(-200), "PIX CAIXINHA VIAGEM"),
            // Uma aplicação é transferência interna e não está nas categorias.
            src_tx("t3", "c", TODAY, dec!(-30), "APLICACAO CAIXINHA VIAGEM"),
            src_tx("t4", "c", TODAY, dec!(-5), "PADARIA"),
        ],
    );
    let s = summary(&app, "2026-12");
    let a = &s.account;
    assert_eq!(
        [&a.everyday, &a.committed, &a.invested],
        ["5.00", "800.00", "30.00"]
    );
}

#[test]
fn an_installment_the_limit_had_reserved_is_not_everyday_spending() {
    let clock = ManualClock::at(TODAY);
    let app = App::in_memory(clock);
    let due = date!(2026 - 12 - 18);
    let sync = |future, transactions| {
        app.sync_open_finance(&FakeSource::new(SourceSnapshot {
            cards: vec![card(future)],
            ..snapshot(vec![src_account("c", dec!(1500))], transactions)
        }))
        .unwrap();
    };
    let installment = SourceInstallment {
        date: due,
        amount: dec!(-50),
        currency: "BRL".into(),
        description: "TENIS 2/2".into(),
        category: None,
    };
    sync(vec![installment.clone()], vec![]);
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.clock().move_to(due);
    sync(
        vec![],
        vec![on_card(src_tx("t", "c", due, dec!(-50), "TENIS 2/2"))],
    );
    let s = summary(&app, "2026-12");
    assert_eq!(per_day(&s), ["0.00"; 3]);
    assert_eq!(purchases(&s), [(Some(date!(2027 - 01 - 10)), "50.00")]);
}

/// O risco aceito no HR5: o motivo de estar fora do gasto não é guardado.
#[test]
fn a_night_purchase_already_filed_as_an_installment_only_gets_its_day_back_hr5() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let utc_day = date!(2026 - 12 - 18);
    let sync = |future, transactions, former_dates| {
        app.sync_open_finance(&FakeSource::new(SourceSnapshot {
            cards: vec![card(future)],
            former_dates,
            ..snapshot(vec![src_account("c", dec!(1500))], transactions)
        }))
        .unwrap();
    };
    let filed = SourceInstallment {
        date: utc_day,
        amount: dec!(-50),
        currency: "BRL".into(),
        description: "BAR".into(),
        category: None,
    };
    let bought_on = |day| vec![on_card(src_tx("t", "c", day, dec!(-50), "BAR"))];
    sync(vec![filed], vec![], [].into());
    app.set_billing_cycle("nu", 4, 10).unwrap();
    app.clock().move_to(utc_day);
    sync(vec![], bought_on(utc_day), [].into());
    let limit = app.today_limit().unwrap();

    sync(vec![], bought_on(TODAY), [("t".to_owned(), utc_day)].into());
    let days: Vec<u8> = app
        .statement(None)
        .unwrap()
        .entries
        .iter()
        .map(|e| e.day)
        .collect();
    assert_eq!(days, [TODAY.day()]);
    let calendar = app.calendar(None).unwrap();
    assert_eq!(day(&calendar, TODAY).spent, "0.00");
    assert_eq!(day(&calendar, utc_day).spent, "0.00");
    let after = app.today_limit().unwrap();
    assert_eq!((after.limit, after.spent), (limit.limit, limit.spent));
}

#[test]
fn a_month_imported_from_the_middle_averages_only_its_known_days() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        dec!(1000),
        vec![src_tx(
            "t",
            "c",
            date!(2026 - 11 - 21),
            dec!(-100),
            "MERCADO",
        )],
    );
    let s = summary(&app, "2026-11");
    assert_eq!(s.since, Some(date!(2026 - 11 - 21)));
    assert_eq!(per_day(&s), ["10.00", "0.00", "0.00"], "100 em 10 dias");
    assert_eq!(summary(&app, "2026-12").since, None);
    assert_eq!(summary(&app, "2026-10").since, None, "nada importado");
}

#[test]
fn an_empty_month_is_all_zeros_and_next_month_has_no_summary() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let s = summary(&app, "2026-10");
    assert_eq!(flow(&s), ["0.00"; 10]);
    assert!(s.card.is_empty());
    assert_eq!((per_day(&s), s.since), (["0.00"; 3], None));
    let next = app.calendar(Some("2027-01")).unwrap();
    assert!(next.summary.is_none() && next.forecast.is_some());
}

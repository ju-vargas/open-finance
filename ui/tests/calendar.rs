//! As semanas e os textos do calendário (CL3).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use app::{
    AccountFlowView, CalendarDayView, CalendarEventKind, CalendarEventView, CardLeftView,
    CardPurchasesView, DayPhase, LimitPeriodView, MonthForecastView, PerDayView,
    PurchasePeriodView, SpendableView,
};
use time::{Date, macros::date};
use ui::calendar::{
    DayStatus, account_lines, day_label, day_status, flow_class, forecast_lines, forecast_note,
    limit_text, over_limit_text, per_day_lines, period_text, purchases_label, spendable_lines,
    spendable_note, summary_title, weeks,
};

fn day(date: Date, spent: &str, limit: Option<&str>, phase: DayPhase) -> CalendarDayView {
    CalendarDayView {
        date,
        spent: spent.into(),
        limit: limit.map(Into::into),
        phase,
        events: vec![],
    }
}

fn month(first: Date, length: u8) -> Vec<CalendarDayView> {
    (1..=length)
        .map(|d| day(first.replace_day(d).unwrap(), "0.00", None, DayPhase::Past))
        .collect()
}

#[test]
fn weeks_start_on_sunday_and_are_always_full() {
    // Dezembro de 2026 começa numa terça e termina numa quinta.
    let grid = weeks(&month(date!(2026 - 12 - 01), 31));
    assert_eq!(grid.len(), 5);
    assert!(grid.iter().all(|w| w.len() == 7));
    assert!(grid[0][0].is_none() && grid[0][1].is_none());
    assert_eq!(grid[0][2].as_ref().unwrap().date.day(), 1);
    assert_eq!(grid[1][0].as_ref().unwrap().date.day(), 6);
    assert_eq!(grid[4][4].as_ref().unwrap().date.day(), 31);
    assert!(grid[4][5].is_none() && grid[4][6].is_none());
}

#[test]
fn a_month_that_fits_in_four_weeks_has_no_blank_days() {
    // Fevereiro de 2026: 28 dias, começando num domingo.
    let grid = weeks(&month(date!(2026 - 02 - 01), 28));
    assert_eq!(grid.len(), 4);
    assert!(grid.iter().flatten().all(Option::is_some));
}

#[test]
fn the_status_compares_the_spending_with_the_limit() {
    let status = |spent: &str, limit: Option<&str>| {
        day_status(&day(date!(2026 - 12 - 01), spent, limit, DayPhase::Past))
    };
    assert_eq!(status("100.00", Some("100.00")), DayStatus::Within);
    assert_eq!(
        status("130.50", Some("100.00")),
        DayStatus::Over("R$ 30,50".into())
    );
    assert_eq!(status("0.00", Some("0.00")), DayStatus::Within);
    assert_eq!(
        status("0.00", Some("-40.00")),
        DayStatus::Deficit("R$ 40,00".into())
    );
    // Com limite negativo, passa o que foi gasto acima de zero (AV11).
    assert_eq!(
        status("10.00", Some("-40.00")),
        DayStatus::Over("R$ 10,00".into())
    );
    assert_eq!(status("500.00", None), DayStatus::Unknown);
}

#[test]
fn the_limit_is_never_shown_negative_and_a_missing_one_is_a_dash() {
    assert_eq!(limit_text(Some("-40.00")), "R$ 0,00");
    assert_eq!(limit_text(Some("1234.50")), "R$ 1.234,50");
    assert_eq!(limit_text(None), "—");
}

#[test]
fn the_label_says_everything_the_cell_shows() {
    let on = date!(2026 - 12 - 17);
    assert_eq!(
        day_label(&day(on, "130.00", Some("100.00"), DayPhase::Past)),
        "quinta-feira, 17/12/2026: gasto R$ 130,00, limite R$ 100,00, passou R$ 30,00"
    );
    assert_eq!(
        day_label(&day(on, "5.00", None, DayPhase::Past)),
        "quinta-feira, 17/12/2026: gasto R$ 5,00, sem limite registrado"
    );
    assert_eq!(
        day_label(&day(on, "0.00", Some("-9.00"), DayPhase::Next)),
        "quinta-feira, 17/12/2026: gasto R$ 0,00, limite previsto R$ 0,00, déficit de R$ 9,00"
    );
}

#[test]
fn the_summary_counts_only_days_that_happened_and_have_a_limit() {
    let mut days = vec![
        day(date!(2026 - 12 - 01), "1000.00", None, DayPhase::Past),
        day(
            date!(2026 - 12 - 02),
            "30.00",
            Some("20.00"),
            DayPhase::Past,
        ),
        day(
            date!(2026 - 12 - 03),
            "10.00",
            Some("20.00"),
            DayPhase::Today,
        ),
        day(date!(2026 - 12 - 04), "0.00", Some("20.00"), DayPhase::Next),
    ];
    assert_eq!(
        over_limit_text(&days),
        "Passou do limite em 1 de 2 dias com limite registrado."
    );
    days.truncate(1);
    assert_eq!(over_limit_text(&days), "Nenhum dia com limite registrado.");
    days = vec![day(
        date!(2026 - 12 - 02),
        "0.00",
        Some("20.00"),
        DayPhase::Past,
    )];
    assert_eq!(
        over_limit_text(&days),
        "Passou do limite em 0 de 1 dia com limite registrado."
    );
}

#[test]
fn the_account_goes_from_the_first_balance_with_a_sign_on_each_line() {
    let mut a = AccountFlowView {
        start: "-20.00".into(),
        income: "3050.00".into(),
        everyday: "360.00".into(),
        committed: "830.00".into(),
        card_bills: "300.00".into(),
        invested: "2000.00".into(),
        redeemed: "700.00".into(),
        withdrawn: "0.00".into(),
        own_transfers: "-250.00".into(),
        end: "-10.00".into(),
    };
    let lines = account_lines(&a);
    let expected = [
        ("Tinha no começo do mês", "− R$ 20,00"),
        ("+ Entrou", "R$ 3.050,00"),
        ("+ Resgatado de investimentos", "R$ 700,00"),
        ("− Débito e Pix", "R$ 360,00"),
        ("− Contas fixas e aportes", "R$ 830,00"),
        ("− Fatura do cartão paga", "R$ 300,00"),
        ("− Investido", "R$ 2.000,00"),
        ("− Para outras contas suas", "R$ 250,00"),
    ]
    .map(|(label, value)| (label, value.to_owned()));
    assert_eq!(lines, expected, "sem saque, a linha some");
    let classes: Vec<_> = lines.iter().map(|(label, _)| flow_class(label)).collect();
    assert_eq!(
        classes,
        [
            "v", "v in", "v in", "v out", "v out", "v out", "v out", "v out"
        ]
    );
    a.own_transfers = "250.00".into();
    assert!(account_lines(&a).contains(&("+ De outras contas suas", "R$ 250,00".to_owned())));
}

#[test]
fn what_is_left_in_debit_and_credit_is_apart_and_warns() {
    let mut s = SpendableView {
        account: "100.00".into(),
        cards: vec![CardLeftView {
            card_name: "Nu".into(),
            closing: date!(2027 - 01 - 04),
            left: "-35.50".into(),
        }],
    };
    assert_eq!(
        spendable_lines(&s),
        [
            (
                "Na conta, até o fim do mês".to_owned(),
                "R$ 100,00".to_owned(),
                false
            ),
            (
                "No cartão (Nu), até 3 de janeiro".to_owned(),
                "passou R$ 35,50".to_owned(),
                true
            ),
        ]
    );
    s.account = "-5.00".into();
    assert_eq!(spendable_lines(&s)[0].1, "faltam R$ 5,00");
    assert!(spendable_note(&s).contains("não se somam"));
    s.cards.clear();
    let note = spendable_note(&s);
    assert!(note.contains("limite do dia") && !note.contains("não se somam"));
}

#[test]
fn the_daily_average_keeps_debit_and_credit_apart() {
    let mut p = PerDayView {
        account: "10.00".into(),
        card: "0.00".into(),
        wallet: "0.00".into(),
    };
    assert_eq!(
        per_day_lines(&p),
        [
            ("No débito e no Pix", "R$ 10,00".to_owned()),
            ("No cartão", "R$ 0,00".to_owned())
        ]
    );
    p.wallet = "2.00".into();
    assert_eq!(per_day_lines(&p)[2], ("Em dinheiro", "R$ 2,00".to_owned()));
}

#[test]
fn the_card_line_says_when_the_purchases_were_made() {
    let label = |first, last, due| {
        purchases_label(&CardPurchasesView {
            card_name: "Nu".into(),
            period: Some(PurchasePeriodView { first, last, due }),
            amount: "1.00".into(),
        })
    };
    let (first, due) = (date!(2026 - 12 - 01), date!(2026 - 12 - 10));
    assert_eq!(
        label(first, Some(date!(2026 - 12 - 03)), due),
        "Nu, compras de 1º a 3 de dezembro (fatura que vence em 10 de dezembro)"
    );
    assert_eq!(
        label(first, Some(first), due),
        "Nu, compras de 1º de dezembro (fatura que vence em 10 de dezembro)"
    );
    assert_eq!(
        label(date!(2026 - 12 - 04), None, date!(2027 - 01 - 10)),
        "Nu, compras desde 4 de dezembro (fatura que vence em 10 de janeiro)"
    );
    let without_dates = CardPurchasesView {
        card_name: "Nu".into(),
        period: None,
        amount: "1.00".into(),
    };
    assert_eq!(purchases_label(&without_dates), "Nu");
}

#[test]
fn the_summary_says_until_today_only_in_the_current_month() {
    assert_eq!(summary_title("2026-11", false), "Resumo de novembro");
    assert_eq!(
        summary_title("2026-12", true),
        "Resumo de dezembro até hoje"
    );
}

#[test]
fn the_forecast_has_its_own_summary_box_and_day_events() {
    let mut next = day(date!(2027 - 01 - 05), "0.00", Some("42.85"), DayPhase::Next);
    next.events = vec![CalendarEventView {
        description: "Salário".into(),
        amount: "5000.00".into(),
        kind: CalendarEventKind::Income,
    }];
    assert!(day_label(&next).ends_with("limite previsto R$ 42,85, Salário R$ 5.000,00"));
    let forecast = MonthForecastView {
        starting_cash: "828.60".into(),
        income: "5000.00".into(),
        card_bills: "3000.00".into(),
        fixed_bills: "1500.00".into(),
        goal_contributions: "0.00".into(),
        available: "1328.60".into(),
        periods: vec![
            LimitPeriodView {
                first_day: 1,
                last_day: 4,
                limit: "0.00".into(),
            },
            LimitPeriodView {
                first_day: 5,
                last_day: 31,
                limit: "42.85".into(),
            },
        ],
        is_held_back: false,
    };
    assert_eq!(
        period_text(&forecast.periods[0], 31),
        "por dia, do dia 1 ao 4"
    );
    let mut only = forecast.periods[1].clone();
    only.first_day = 31;
    assert_eq!(period_text(&only, 31), "no dia 31");
    only.first_day = 1;
    assert_eq!(period_text(&only, 31), "por dia");
    let lines = forecast_lines(&forecast);
    assert_eq!(lines[1], ("+ Receita esperada", "R$ 5.000,00".to_owned()));
    assert_eq!(lines[2], ("− Fatura do cartão", "R$ 3.000,00".to_owned()));
    assert!(forecast_note("2027-01").starts_with("Previsão de janeiro"));
}

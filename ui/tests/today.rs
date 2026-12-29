//! A tela "Quanto posso gastar hoje?" (UI12, UI13).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use app::{App, Clock, ConnectionId, OpenFinanceConnector, TodayLimitView};
use credentials::CredentialSecret;
use ingestion::{AccountKind, OpenFinanceSource, SourceAccount, SourceError, SourceSnapshot};
use rust_decimal::Decimal;
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};
use ui::sync::{SyncGate, SyncOutcome, Trigger, run_sync};
use ui::today::{
    TodayState, brl, long_date, month_name, month_short, today_state, until_midnight, usage,
};

fn view(limit: &str, spent: &str, remaining: &str, available: &str) -> TodayLimitView {
    TodayLimitView {
        date: "2026-12-20".into(),
        limit: limit.into(),
        spent: spent.into(),
        remaining: remaining.into(),
        available_to_spend: available.into(),
    }
}

#[test]
fn amounts_are_shown_in_brazilian_reais() {
    assert_eq!(brl("0.00").unwrap(), "R$ 0,00");
    assert_eq!(brl("5.5").unwrap(), "R$ 5,50");
    assert_eq!(brl("85.40").unwrap(), "R$ 85,40");
    assert_eq!(brl("999.99").unwrap(), "R$ 999,99");
    assert_eq!(brl("1234.50").unwrap(), "R$ 1.234,50");
    assert_eq!(brl("1234567.89").unwrap(), "R$ 1.234.567,89");
    assert_eq!(brl("100").unwrap(), "R$ 100,00");
    assert_eq!(brl("-12.30").unwrap(), "-R$ 12,30");
    assert_eq!(brl("-1000.00").unwrap(), "-R$ 1.000,00");
}

#[test]
fn text_that_is_not_an_amount_is_refused() {
    for bad in [
        "", "abc", "1,50", "1.2.3", "--1.00", "1.234", "R$ 1,00", ".50", "-",
    ] {
        assert!(brl(bad).is_none(), "{bad}");
    }
}

#[test]
fn a_normal_day_shows_what_is_left() {
    assert_eq!(
        today_state(&view("120.00", "34.60", "85.40", "85.40"), false),
        TodayState::Normal {
            available: "R$ 85,40".into(),
            limit: "R$ 120,00".into(),
            spent: "R$ 34,60".into(),
        }
    );
}

#[test]
fn going_over_the_limit_shows_zero_and_how_much_over() {
    assert_eq!(
        today_state(&view("120.00", "132.30", "-12.30", "0.00"), true),
        TodayState::NothingLeft {
            limit: "R$ 120,00".into(),
            spent: "R$ 132,30".into(),
            deficit: None,
            over: Some("R$ 12,30".into()),
        }
    );
}

#[test]
fn a_negative_limit_without_spending_is_a_deficit_not_an_overrun() {
    assert_eq!(
        today_state(&view("-9.10", "0.00", "-9.10", "0.00"), true),
        TodayState::NothingLeft {
            limit: "-R$ 9,10".into(),
            spent: "R$ 0,00".into(),
            deficit: Some("R$ 9,10".into()),
            over: None,
        }
    );
}

#[test]
fn spending_on_a_negative_limit_counts_from_zero() {
    assert_eq!(
        today_state(&view("-9.10", "1.00", "-10.10", "0.00"), true),
        TodayState::NothingLeft {
            limit: "-R$ 9,10".into(),
            spent: "R$ 1,00".into(),
            deficit: Some("R$ 9,10".into()),
            over: Some("R$ 1,00".into()),
        }
    );
}

#[test]
fn spending_exactly_the_limit_is_not_over() {
    assert!(matches!(
        today_state(&view("50.00", "50.00", "0.00", "0.00"), true),
        TodayState::Normal { .. }
    ));
}

#[test]
fn no_data_before_any_sync_asks_to_configure() {
    assert_eq!(
        today_state(&view("0.00", "0.00", "0.00", "0.00"), false),
        TodayState::NoData
    );
    // Depois de sincronizar, zero é zero.
    assert!(matches!(
        today_state(&view("0.00", "0.00", "0.00", "0.00"), true),
        TodayState::Normal { .. }
    ));
    // Um gasto em dinheiro já é dado.
    assert!(matches!(
        today_state(&view("0.00", "10.00", "-10.00", "0.00"), false),
        TodayState::NothingLeft { .. }
    ));
}

#[test]
fn an_unreadable_view_is_reported() {
    assert_eq!(
        today_state(&view("x", "0.00", "0.00", "0.00"), true),
        TodayState::Unreadable
    );
}

#[test]
fn the_date_is_written_out_in_portuguese() {
    assert_eq!(long_date(date!(2026 - 12 - 20)), "domingo, 20/12/2026");
    assert_eq!(
        long_date(date!(2026 - 12 - 21)),
        "segunda-feira, 21/12/2026"
    );
    assert_eq!(long_date(date!(2027 - 01 - 02)), "sábado, 02/01/2027");
}

#[test]
fn the_wait_ends_just_after_midnight() {
    assert_eq!(
        until_midnight(datetime!(2026-12-20 23:59:59)),
        Duration::from_secs(2)
    );
    assert_eq!(
        until_midnight(datetime!(2026-12-20 00:00:00)),
        Duration::from_secs(86_401)
    );
    assert_eq!(
        until_midnight(datetime!(2026-12-20 12:00:00)),
        Duration::from_secs(43_201)
    );
}

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        date!(2026 - 12 - 20)
    }
    fn now(&self) -> OffsetDateTime {
        datetime!(2026-12-20 15:00 UTC)
    }
}

struct Fixed(SourceSnapshot);

impl OpenFinanceSource for Fixed {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(self.0.clone())
    }
}

struct Connector(SourceSnapshot);

impl OpenFinanceConnector for Connector {
    fn source<'a>(
        &'a self,
        _: &'a CredentialSecret,
        _: &'a [ConnectionId],
        _: Date,
    ) -> Box<dyn OpenFinanceSource + 'a> {
        Box::new(Fixed(self.0.clone()))
    }
}

#[test]
fn after_a_sync_the_screen_shows_the_limit_of_the_day() {
    let app = App::in_memory(FixedClock);
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    app.set_open_finance_connections(&["0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10"])
        .unwrap();
    let snapshot = SourceSnapshot {
        accounts: vec![SourceAccount {
            id: "conta".into(),
            name: "Conta corrente".into(),
            kind: AccountKind::Checking,
            balance: Decimal::new(120_000, 2),
            currency: "BRL".into(),
        }],
        ..SourceSnapshot::default()
    };
    let gate = Arc::new(SyncGate::default());
    assert!(matches!(
        run_sync(&app, &gate, &Connector(snapshot), Trigger::Manual),
        SyncOutcome::Done(_)
    ));
    // R$ 1.200,00 em 12 dias (20 a 31 de dezembro, D3).
    let state = today_state(&app.today_limit().unwrap(), true);
    assert_eq!(
        state,
        TodayState::Normal {
            available: "R$ 100,00".into(),
            limit: "R$ 100,00".into(),
            spent: "R$ 0,00".into(),
        }
    );
}

#[test]
fn negative_zero_is_zero_and_not_over_the_limit() {
    assert_eq!(brl("-0.00").unwrap(), "R$ 0,00");
    assert!(matches!(
        today_state(&view("50.00", "50.00", "-0.00", "0.00"), true),
        TodayState::Normal { .. }
    ));
}

// ---------- a barra do gasto (VS7) ----------

#[test]
fn the_bar_fills_with_the_spending_and_turns_red_only_past_the_limit() {
    let bar = |limit: &str, spent: &str| {
        let u = usage(&view(limit, spent, "0.00", "0.00"));
        (u.percent.to_string(), u.over)
    };
    assert_eq!(bar("200.00", "50.00"), ("25".into(), false));
    assert_eq!(bar("200.00", "200.00"), ("100".into(), false));
    assert_eq!(bar("148.00", "171.60"), ("100".into(), true));
    assert_eq!(bar("-38.50", "0.00"), ("0".into(), true));
    assert_eq!(bar("-38.50", "10.00"), ("100".into(), true));
    assert_eq!(bar("0.00", "0.00"), ("0".into(), false));
}

#[test]
fn months_are_named_in_portuguese() {
    assert_eq!(month_name("2026-12"), "dezembro");
    assert_eq!(month_name("2027-03"), "março");
    assert_eq!(month_short("2026-09"), "Set");
    assert_eq!(month_short("2027-03"), "Mar");
    assert_eq!(month_name("2026-13"), "2026-13");
    assert_eq!(month_name("x"), "x");
}

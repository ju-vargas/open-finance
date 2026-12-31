//! Ponta a ponta: sincronizar e perguntar "quanto posso gastar hoje?".
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use app::{App, AppError};
use common::*;
use ingestion::{OpenFinanceSource, SourceError, SourceSnapshot};
use rust_decimal_macros::dec;
use time::macros::date;

#[test]
fn gasto_de_hoje_reduz_o_limite_de_hoje() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(2900))],
        vec![src_tx("p", "a", TODAY, dec!(-100), "PADARIA")],
    ));
    let summary = app.sync_open_finance(&source).unwrap();
    assert_eq!(summary.imported, 1);

    let view = app.today_limit().unwrap();
    // Saldo-base do dia: 2900 + 100 gastos hoje = 3000; 15 dias restantes.
    assert_eq!(view.date, "2026-12-17");
    assert_eq!(view.limit, "200.00");
    assert_eq!(view.spent, "100.00");
    assert_eq!(view.remaining, "100.00");
    assert_eq!(view.available_to_spend, "100.00");
}

#[test]
fn transferencia_pareada_numa_sincronizacao_seguinte_deixa_de_ser_gasto() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(2500)), src_account("b", dec!(500))],
        vec![src_tx("out", "a", TODAY, dec!(-500), "TED")],
    ));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(app.today_limit().unwrap().spent, "500.00");

    source.set(snapshot(
        vec![src_account("a", dec!(2500)), src_account("b", dec!(1000))],
        vec![src_tx("in", "b", TODAY, dec!(500), "TED")],
    ));
    let summary = app.sync_open_finance(&source).unwrap();
    assert_eq!(summary.reclassified, 1);
    let view = app.today_limit().unwrap();
    assert_eq!(view.spent, "0.00");
    // 3500 / 15
    assert_eq!(view.limit, "233.33");
}

#[test]
fn na_virada_do_dia_o_gasto_zera_e_o_limite_e_recalculado() {
    let clock = ManualClock::at(TODAY);
    let app = App::in_memory(clock);
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(2900))],
        vec![src_tx("p", "a", TODAY, dec!(-100), "PADARIA")],
    ));
    app.sync_open_finance(&source).unwrap();

    app.clock().set(date!(2026 - 12 - 18));
    let view = app.today_limit().unwrap();
    assert_eq!(view.date, "2026-12-18");
    assert_eq!(view.spent, "0.00");
    // 2900 / 14 dias restantes, arredondado para baixo.
    assert_eq!(view.limit, "207.14");
}

#[test]
fn limite_estourado_aparece_como_zero_para_gastar_d8() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(100))],
        vec![src_tx("tv", "a", TODAY, dec!(-500), "LOJA")],
    ));
    app.sync_open_finance(&source).unwrap();
    let view = app.today_limit().unwrap();
    assert_eq!(view.remaining, "-460.00");
    assert_eq!(view.available_to_spend, "0.00");
}

#[test]
fn a_resposta_e_serializavel_para_a_interface() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let json = serde_json::to_value(app.today_limit().unwrap()).unwrap();
    for key in ["date", "limit", "spent", "remaining", "available_to_spend"] {
        assert!(
            json.get(key).is_some_and(serde_json::Value::is_string),
            "{key}"
        );
    }
}

struct Unauthorized;

impl OpenFinanceSource for Unauthorized {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Err(SourceError::Unauthorized)
    }
}

#[test]
fn erro_da_fonte_chega_sem_detalhes() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert_eq!(
        app.sync_open_finance(&Unauthorized).unwrap_err(),
        AppError::SourceUnauthorized
    );
}

// ---------- compra pendente do cartão (PP1) ----------

fn card_purchase(
    id: &str,
    date: time::Date,
    amount: rust_decimal::Decimal,
) -> ingestion::SourceTransaction {
    ingestion::SourceTransaction {
        account_id: None,
        card_id: Some("card".into()),
        ..src_tx(id, "card", date, amount, "LOJA")
    }
}

fn with_card(
    open_bill: rust_decimal::Decimal,
    transactions: Vec<ingestion::SourceTransaction>,
) -> SourceSnapshot {
    SourceSnapshot {
        cards: vec![ingestion::SourceCard {
            id: "card".into(),
            name: "Cartão".into(),
            open_bill,
            currency: "BRL".into(),
            future_installments: vec![],
        }],
        ..snapshot(vec![src_account("a", dec!(3000))], transactions)
    }
}

#[test]
fn compra_de_hoje_no_cartao_conta_uma_vez_no_limite_pp1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    // A fatura já inclui a compra de 100; a compra chega na mesma sincronização.
    let source = FakeSource::new(with_card(
        dec!(100),
        vec![card_purchase("c", TODAY, dec!(-100))],
    ));
    app.sync_open_finance(&source).unwrap();
    let view = app.today_limit().unwrap();
    // Saldo-base: 3000 − 100 de fatura + 100 gastos hoje = 3000; 15 dias.
    assert_eq!(view.limit, "200.00");
    assert_eq!(view.spent, "100.00");
    assert_eq!(view.remaining, "100.00");
}

#[test]
fn compra_de_hoje_que_chega_antes_da_fatura_conta_uma_vez_pp1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_card(
        dec!(0),
        vec![card_purchase("c", TODAY, dec!(-100))],
    ));
    app.sync_open_finance(&source).unwrap();
    source.set(with_card(
        dec!(100),
        vec![card_purchase("c", TODAY, dec!(-100))],
    ));
    app.sync_open_finance(&source).unwrap();
    let view = app.today_limit().unwrap();
    assert_eq!(view.limit, "200.00");
    assert_eq!(view.spent, "100.00");
    assert_eq!(view.remaining, "100.00");
}

#[test]
fn compra_pendente_de_ontem_so_conta_pela_fatura_pp1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_card(
        dec!(100),
        vec![card_purchase("c", date!(2026 - 12 - 16), dec!(-100))],
    ));
    let summary = app.sync_open_finance(&source).unwrap();
    assert_eq!(summary.imported, 1);
    let view = app.today_limit().unwrap();
    // 2900 / 15
    assert_eq!(view.limit, "193.33");
    assert_eq!(view.spent, "0.00");
}

// ---------- a compra feita à noite (HR4) ----------

#[test]
fn a_compra_da_noite_volta_para_o_dia_dela_no_extrato_e_no_limite_hr4() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_card(
        dec!(100),
        vec![card_purchase("c", TODAY, dec!(-100))],
    ));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(app.today_limit().unwrap().spent, "100.00");

    let night = date!(2026 - 12 - 16);
    source.set(SourceSnapshot {
        former_dates: [("c".to_owned(), TODAY)].into(),
        ..with_card(dec!(100), vec![card_purchase("c", night, dec!(-100))])
    });
    assert_eq!(app.sync_open_finance(&source).unwrap().imported, 0);
    let view = app.today_limit().unwrap();
    // 2900 / 15, como uma compra de ontem que sempre teve o dia certo.
    assert_eq!(
        (view.limit.as_str(), view.spent.as_str()),
        ("193.33", "0.00")
    );
    let spent_on = |day| {
        let calendar = app.calendar(None).unwrap();
        let found = calendar.days.iter().find(|d| d.date == day).unwrap();
        found.spent.clone()
    };
    assert_eq!(spent_on(night), "100.00");
    assert_eq!(spent_on(TODAY), "0.00");
}

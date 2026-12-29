//! A receita reconhecida pelo nome de quem pagou, de ponta a ponta (CP1–CP4).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod common;

use app::{AnalysisType, App, AppError, FixedBillInput, SavingsBoxInput};
use common::*;
use ingestion::SourceTransaction;
use rust_decimal_macros::dec;
use time::macros::date;

/// Como chegou a TED de verdade: descrição genérica, nome só no pagador.
fn ted(name: Option<&str>) -> SourceTransaction {
    let mut t = src_tx(
        "ted",
        "c",
        date!(2026 - 12 - 02),
        dec!(5000),
        "TED RECEBIDA",
    );
    t.category = Some("Renda".into());
    t.counterparty_name = name.map(str::to_owned);
    t
}

fn received(app: &App<ManualClock>) -> bool {
    app.expected_incomes()
        .unwrap()
        .into_iter()
        .find(|i| i.id == "salario")
        .unwrap()
        .received
}

/// Valor e dia longe da TED: só a palavra-chave pode casar.
fn register_salary(app: &App<ManualClock>) {
    app.register_expected_income("salario", "Salário", dec!(9000), 20, Some("Acme"))
        .unwrap();
}

#[test]
fn ted_ja_importada_sem_nome_e_reconhecida_quando_o_nome_chega_cp2() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(None)],
    ));
    app.sync_open_finance(&source).unwrap();
    register_salary(&app);
    assert!(!received(&app), "sem o nome, a TED genérica não casa");

    source.set(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(Some("ACME LTDA"))],
    ));
    let summary = app.sync_open_finance(&source).unwrap();
    assert_eq!(summary.imported, 0, "não duplica");
    assert!(received(&app));
    let pending = app.limit_breakdown().unwrap();

    app.sync_open_finance(&source).unwrap();
    assert!(received(&app));
    assert!(
        app.limit_breakdown().unwrap() == pending,
        "a terceira sincronização não muda nada"
    );
}

#[test]
fn ted_nova_com_nome_e_reconhecida_na_importacao_cp3() {
    let app = App::in_memory(ManualClock::at(TODAY));
    register_salary(&app);
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(Some("Acme Ltda"))],
    ));
    app.sync_open_finance(&source).unwrap();
    assert!(received(&app));
}

#[test]
fn o_cadastro_acha_a_ted_ja_importada_pelo_nome_cp3() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(Some("ACME LTDA"))],
    ));
    app.sync_open_finance(&source).unwrap();
    register_salary(&app);
    assert!(received(&app));
}

#[test]
fn a_busca_do_salario_acha_a_ted_pelo_nome_cp3() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(Some("ACME LTDA"))],
    ));
    app.sync_open_finance(&source).unwrap();
    let found = app.find_salary_deposits("acme").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].date, "2026-12-02");
}

#[test]
fn o_nome_nao_entra_no_texto_para_a_ia_cp1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    register_salary(&app);
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![ted(Some("ACME LTDA"))],
    ));
    app.sync_open_finance(&source).unwrap();
    app.create_savings_box(
        "viagem",
        SavingsBoxInput {
            name: "Viagem",
            goal: dec!(3000),
            deadline: date!(2027 - 06 - 30),
            contribution_day: None,
            match_keyword: None,
        },
        dec!(0),
    )
    .unwrap();
    app.register_fixed_bill(
        "aluguel",
        FixedBillInput {
            description: "Aluguel",
            amount: dec!(1500),
            due_day: 10,
            match_keyword: None,
        },
    )
    .unwrap();

    let mut checked = 0;
    for (n, t) in [
        AnalysisType::LongTermPlans,
        AnalysisType::SavingsBoxBudget,
        AnalysisType::StockResearch,
    ]
    .into_iter()
    .enumerate()
    {
        match app.request_analysis(&format!("r{n}"), t) {
            Ok(view) => {
                assert!(!view.text.to_uppercase().contains("ACME"), "{}", view.text);
                checked += 1;
            }
            Err(AppError::NothingToAnalyze) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
    assert!(checked >= 2, "caixinhas e contas fixas montam texto");
}

//! Os serviços dos pedidos à IA (AI9–AI11): o texto com dados reais,
//! anonimizado, a legenda local, a resposta e o histórico.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{
    AnalysisRequestView, AnalysisType, App, AppError, FixedBillInput, RetirementQuestionnaireInput,
    SavingsBoxInput,
};
use common::*;
use ingestion::SourcePosition;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const ACCOUNT_ID: &str = "3f2504e0-4f89-41d3-9a0c-0305e82c3301";
const CONNECTION_ID: &str = "8c1c6a4e-2d2b-4f61-9d0e-6f1f0c9a7b55";

fn position(id: &str, name: &str, ticker: Option<&str>, value: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: name.into(),
        ticker: ticker.map(str::to_owned),
        quantity: dec!(1),
        value,
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    }
}

/// Uma sincronização com dados "isca": id de conta, descrição com nome e
/// CPF, nomes de ativos que revelam o banco.
fn synced_app() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.set_open_finance_connections(&[CONNECTION_ID]).unwrap();
    let mut s = snapshot(
        vec![src_account(ACCOUNT_ID, dec!(5000))],
        vec![src_tx(
            "t1",
            ACCOUNT_ID,
            TODAY,
            dec!(-142.86),
            "PIX FULANO DE TAL 123.456.789-09",
        )],
    );
    s.positions = Some(vec![
        position("p1", "CDB Banco Secreto", None, dec!(7500)),
        position("p2", "Petrobras PN", Some("PETR4"), dec!(2500)),
    ]);
    app.sync_open_finance(&FakeSource::new(s)).unwrap();
    app
}

fn add_box(app: &App<ManualClock>, id: &str, name: &str, goal: Decimal) {
    app.create_savings_box(
        id,
        SavingsBoxInput {
            name,
            goal,
            deadline: date!(2027 - 06 - 30),
            contribution_day: None,
            match_keyword: None,
        },
        dec!(0),
    )
    .unwrap();
}

fn add_bill(app: &App<ManualClock>, id: &str, description: &str, amount: Decimal, day: u8) {
    app.register_fixed_bill(
        id,
        FixedBillInput {
            description,
            amount,
            due_day: day,
            match_keyword: None,
        },
    )
    .unwrap();
}

fn answer_retirement(app: &App<ManualClock>) {
    app.answer_retirement_questionnaire(RetirementQuestionnaireInput {
        current_age: 30,
        retirement_age: 65,
        desired_monthly_income: dec!(5000),
        monthly_contribution: dec!(1000),
        annual_real_return: dec!(4),
        withdrawal_rate: dec!(4),
    })
    .unwrap();
}

fn legend(view: &AnalysisRequestView) -> Vec<(String, String)> {
    view.legend
        .iter()
        .map(|e| (e.label.clone(), e.name.clone()))
        .collect()
}

// ---------- AI6: só por clique ----------

#[test]
fn syncing_and_delivering_every_event_creates_no_request() {
    let app = synced_app();
    add_box(&app, "b1", "Viagem", dec!(1000));
    add_bill(&app, "c1", "LUZ ENEL", dec!(142.86), 20);
    app.today_limit().unwrap();
    app.wealth().unwrap();
    assert!(app.analysis_requests().unwrap().is_empty());
}

// ---------- AI1, AI9: nada de identificador no texto ----------

#[test]
fn no_bait_reaches_the_text_of_any_type() {
    let app = synced_app();
    add_box(
        &app,
        "b1",
        "Viagem da Anabela CPF 987.654.321-00",
        dec!(1000),
    );
    add_bill(&app, "c1", "LUZ ENEL", dec!(142.86), 20);
    answer_retirement(&app);
    let baits = [
        ACCOUNT_ID,
        CONNECTION_ID,
        "FULANO",
        "123.456.789-09",
        "987.654.321-00",
        "Viagem",
        "Anabela",
        "ENEL",
        "Secreto",
        "Banco",
        "Petrobras",
        "Conta c",
    ];
    for (n, t) in [
        AnalysisType::LongTermPlans,
        AnalysisType::SavingsBoxBudget,
        AnalysisType::StockResearch,
    ]
    .into_iter()
    .enumerate()
    {
        let view = app.request_analysis(&format!("r{n}"), t).unwrap();
        for bait in baits {
            assert!(!view.text.contains(bait), "{t:?}: {bait}\n{}", view.text);
        }
    }
}

// ---------- AI10, AI11: os três tipos com dados reais ----------

#[test]
fn long_term_plans_use_wealth_retirement_and_boxes_with_a_local_legend() {
    let app = synced_app();
    add_box(&app, "b1", "Viagem", dec!(10000));
    answer_retirement(&app);
    let view = app
        .request_analysis("r1", AnalysisType::LongTermPlans)
        .unwrap();
    assert_eq!(view.id, "r1");
    assert_eq!(view.analysis_type, AnalysisType::LongTermPlans);
    assert_eq!(view.requested_at, "2026-12-17 13:00");
    assert!(
        view.text.contains("Mês de referência: 12/2026\n"),
        "{}",
        view.text
    );
    assert!(
        view.text.contains("Patrimônio investido: R$ 10.000\n"),
        "{}",
        view.text
    );
    assert!(
        view.text.contains("- Idade atual: 30 anos\n"),
        "{}",
        view.text
    );
    assert!(
        view.text
            .contains("- Caixinha 1: meta R$ 10.000, já guardado R$ 0, prazo 06/2027"),
        "{}",
        view.text
    );
    assert_eq!(legend(&view), vec![("Caixinha 1".into(), "Viagem".into())]);
    assert_eq!(view.response, None);
}

#[test]
fn budget_labels_follow_the_tabs_order_and_skip_closed_and_removed() {
    let app = synced_app();
    add_box(&app, "b1", "Reforma", dec!(3000));
    add_box(&app, "b2", "Carro", dec!(20000));
    add_box(&app, "b3", "Antiga", dec!(100));
    app.close_savings_box("b3").unwrap();
    add_bill(&app, "c1", "Internet", dec!(99.90), 5);
    add_bill(&app, "c2", "Aluguel", dec!(1500), 25);
    add_bill(&app, "c3", "Academia", dec!(120), 1);
    app.remove_fixed_bill("c3").unwrap();
    let view = app
        .request_analysis("r1", AnalysisType::SavingsBoxBudget)
        .unwrap();
    assert_eq!(
        legend(&view),
        vec![
            ("Caixinha 1".into(), "Carro".into()),
            ("Caixinha 2".into(), "Reforma".into()),
            ("Conta fixa 1".into(), "Internet".into()),
            ("Conta fixa 2".into(), "Aluguel".into()),
        ]
    );
    assert!(
        view.text.contains("- Caixinha 1: meta R$ 20.000,"),
        "{}",
        view.text
    );
    assert!(
        view.text.contains("- Caixinha 2: meta R$ 3.000,"),
        "{}",
        view.text
    );
    assert!(
        view.text
            .contains("- Conta fixa 1: R$ 100, por volta do dia 5\n"),
        "{}",
        view.text
    );
    assert!(
        view.text
            .contains("- Conta fixa 2: R$ 1.500, por volta do dia 25\n"),
        "{}",
        view.text
    );
    assert!(!view.text.contains("Caixinha 3"));
    assert!(!view.text.contains("Conta fixa 3"));
}

#[test]
fn stock_research_uses_the_wealth_positions() {
    let app = synced_app();
    let view = app
        .request_analysis("r1", AnalysisType::StockResearch)
        .unwrap();
    assert!(view.text.contains("- PETR4: 25,0%\n"), "{}", view.text);
    assert!(
        view.text.contains("Renda fixa e outros ativos: 75,0%\n"),
        "{}",
        view.text
    );
    assert!(view.legend.is_empty());
}

// ---------- AI4, AI11: recusas ----------

#[test]
fn nothing_to_analyze_is_refused_and_nothing_is_stored() {
    let app = App::in_memory(ManualClock::at(TODAY));
    for t in [
        AnalysisType::LongTermPlans,
        AnalysisType::SavingsBoxBudget,
        AnalysisType::StockResearch,
    ] {
        assert!(matches!(
            app.request_analysis("r1", t),
            Err(AppError::NothingToAnalyze)
        ));
    }
    assert!(app.analysis_requests().unwrap().is_empty());
}

#[test]
fn a_double_click_with_the_same_id_returns_the_stored_request() {
    let app = synced_app();
    let first = app
        .request_analysis("r1", AnalysisType::StockResearch)
        .unwrap();
    // Sem caixinha nem plano, um pedido novo de planos seria recusado.
    let again = app
        .request_analysis("r1", AnalysisType::LongTermPlans)
        .unwrap();
    assert!(again == first);
    assert_eq!(app.analysis_requests().unwrap().len(), 1);
}

// ---------- AI5, AI11: a resposta ----------

#[test]
fn the_pasted_answer_is_stored_and_shown_in_the_history() {
    let app = synced_app();
    app.request_analysis("r1", AnalysisType::StockResearch)
        .unwrap();
    let view = app
        .record_analysis_answer("r1", "A carteira está concentrada.\nDiversifique.")
        .unwrap();
    assert_eq!(
        view.response.as_deref(),
        Some("A carteira está concentrada.\nDiversifique.")
    );
    let history = app.analysis_requests().unwrap();
    assert!(history[0] == view);
}

#[test]
fn a_bad_answer_or_unknown_request_is_refused() {
    let app = synced_app();
    app.request_analysis("r1", AnalysisType::StockResearch)
        .unwrap();
    assert!(matches!(
        app.record_analysis_answer("r1", "  "),
        Err(AppError::InvalidAnalysisAnswer)
    ));
    assert!(matches!(
        app.record_analysis_answer("nope", "ok"),
        Err(AppError::UnknownAnalysisRequest)
    ));
    assert_eq!(app.analysis_requests().unwrap()[0].response, None);
}

// ---------- AI7, AI11: o histórico ----------

#[test]
fn the_history_is_newest_first_and_keeps_20() {
    let app = synced_app();
    for n in 1..=22 {
        app.clock().advance(time::Duration::minutes(1));
        app.request_analysis(&format!("r{n:02}"), AnalysisType::StockResearch)
            .unwrap();
    }
    let history = app.analysis_requests().unwrap();
    assert_eq!(history.len(), 20);
    assert_eq!(history[0].id, "r22");
    assert_eq!(history[19].id, "r03");
    assert!(matches!(
        app.record_analysis_answer("r01", "ok"),
        Err(AppError::UnknownAnalysisRequest)
    ));
}

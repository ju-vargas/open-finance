//! A conversa com o Claude (CC1–CC3): o que sai, o que é guardado e o que
//! acontece quando ele não responde.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use app::{
    App, AppError, Assistant, AssistantError, FixedBillInput, PreparedQuestion, SavingsBoxInput,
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

/// Guarda o que recebeu e responde o combinado, em dois trechos.
struct FakeAssistant {
    answer: Result<&'static str, AssistantError>,
    sent: Mutex<Vec<String>>,
}

fn answering(answer: Result<&'static str, AssistantError>) -> FakeAssistant {
    FakeAssistant {
        answer,
        sent: Mutex::default(),
    }
}

impl Assistant for FakeAssistant {
    fn check(&self) -> Result<(), AssistantError> {
        self.answer.map(|_| ())
    }
    fn ask(
        &self,
        question: &PreparedQuestion,
        on_text: &mut dyn FnMut(&str),
        _: &AtomicBool,
    ) -> Result<String, AssistantError> {
        self.sent.lock().unwrap().push(format!(
            "{}\n\n{}",
            question.instructions(),
            question.text()
        ));
        on_text("A Caixinha 1");
        self.answer.map(str::to_owned)
    }
}

fn ask(
    app: &App<ManualClock>,
    id: &str,
    question: &str,
    assistant: &dyn Assistant,
) -> Result<app::ConversationView, AppError> {
    app.ask_assistant(
        id,
        question,
        assistant,
        &mut |_| {},
        &AtomicBool::new(false),
    )
}

fn full_app() -> App<ManualClock> {
    let app = synced_app();
    add_box(&app, "b1", "Viagem", dec!(8000));
    add_bill(&app, "f1", "Aluguel Fulano", dec!(1500), 10);
    app
}

#[test]
fn only_aggregates_and_labels_leave() {
    let app = full_app();
    let claude = answering(Ok("Sim."));
    ask(&app, "c1", "A viagem cabe?", &claude).unwrap();
    let sent = claude.sent.lock().unwrap()[0].clone();
    for secret in [
        "FULANO",
        "Fulano",
        "123.456",
        "Banco Secreto",
        "Petrobras",
        "iagem",
        ACCOUNT_ID,
        CONNECTION_ID,
        "142,86",
        "142.86",
    ] {
        assert!(!sent.contains(secret), "{secret:?} saiu em:\n{sent}");
    }
    for expected in [
        "A Caixinha 1 cabe?",
        "Conta fixa 1: R$ 1.500",
        "PETR4: 25,0%",
        "R$ 143",
        "Limite de gasto de hoje: R$",
        "Patrimônio investido: R$ 10.000",
    ] {
        assert!(sent.contains(expected), "falta {expected:?} em:\n{sent}");
    }
}

#[test]
fn the_preview_is_exactly_what_is_sent() {
    let app = full_app();
    let claude = answering(Ok("Sim."));
    for q in ["A viagem cabe?", "E depois?"] {
        let preview = app.preview_question("c1", q).unwrap();
        ask(&app, "c1", q, &claude).unwrap();
        assert_eq!(claude.sent.lock().unwrap().last(), Some(&preview));
    }
}

#[test]
fn the_preview_stores_nothing() {
    let app = full_app();
    app.preview_question("c1", "Oi?").unwrap();
    assert!(app.conversations().unwrap().is_empty());
}

#[test]
fn the_screen_sees_names() {
    let app = full_app();
    let mut shown = Vec::new();
    let view = app
        .ask_assistant(
            "c1",
            "A viagem cabe?",
            &answering(Ok("A Caixinha 1 cabe.")),
            &mut |t| shown.push(t.to_owned()),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(shown, ["A "]);
    assert_eq!(view.turns[0].question, "A Viagem cabe?");
    assert_eq!(view.turns[0].answer, "A Viagem cabe.");
    assert!(app.conversations().unwrap() == [view]);
}

#[test]
fn a_failed_question_is_not_stored() {
    let app = full_app();
    for e in [AssistantError::Stopped, AssistantError::LimitReached] {
        assert_eq!(
            ask(&app, "c1", "Oi?", &answering(Err(e))).err(),
            Some(AppError::Assistant(e))
        );
    }
    assert_eq!(
        ask(&app, "c1", "Oi?", &answering(Ok("  "))).err(),
        Some(AppError::Assistant(AssistantError::Failed))
    );
    assert!(app.conversations().unwrap().is_empty());
}

#[test]
fn a_refused_question_never_reaches_the_assistant() {
    let app = full_app();
    let claude = answering(Ok("Sim."));
    assert_eq!(
        ask(&app, "c1", "CPF 123.456.789-09", &claude).err(),
        Some(AppError::IdentifierInQuestion)
    );
    assert_eq!(
        ask(&app, "c1", " ", &claude).err(),
        Some(AppError::InvalidQuestion)
    );
    assert!(claude.sent.lock().unwrap().is_empty());
}

/// Outra resposta é guardada na mesma conversa enquanto o Claude escreve.
struct Racing<'a>(&'a App<ManualClock>);

impl Assistant for Racing<'_> {
    fn check(&self) -> Result<(), AssistantError> {
        Ok(())
    }
    fn ask(
        &self,
        _: &PreparedQuestion,
        _: &mut dyn FnMut(&str),
        _: &AtomicBool,
    ) -> Result<String, AssistantError> {
        ask(self.0, "c1", "A outra?", &answering(Ok("Primeiro."))).unwrap();
        Ok("Depois.".into())
    }
}

#[test]
fn an_answer_that_arrives_after_another_keeps_both() {
    let app = full_app();
    for turns in [2, 4] {
        let view = ask(&app, "c1", "Oi?", &Racing(&app)).unwrap();
        assert_eq!(view.turns.len(), turns);
        assert_eq!(view.turns[turns - 1].answer, "Depois.");
    }
}

#[test]
fn two_simultaneous_answers_never_pass_the_limit() {
    let app = full_app();
    for _ in 0..19 {
        ask(&app, "c1", "Oi?", &answering(Ok("Olá."))).unwrap();
    }
    assert_eq!(
        ask(&app, "c1", "Oi?", &Racing(&app)).err(),
        Some(AppError::ConversationFull)
    );
    let stored = app.conversations().unwrap();
    assert_eq!(stored[0].turns.len(), 20);
    assert!(stored[0].is_full);
}

#[test]
fn events_never_start_a_conversation() {
    let app = full_app();
    app.dispatch();
    assert!(app.conversations().unwrap().is_empty());
}

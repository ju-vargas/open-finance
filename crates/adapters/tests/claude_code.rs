//! A chamada ao Claude Code (CC1, CC4), com um programa de mentira
//! (`fake_claude.sh`). O teste contra o programa real é `#[ignore]`.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use adapters::ClaudeCode;
use ai_advisor::{
    Conversation, ConversationId, FinancialSummary, LimitFigures, PreparedQuestion, SummaryNames,
};
use app::{Assistant, AssistantError};
use rust_decimal_macros::dec;
use time::macros::{date, datetime};

fn prepared(question: &str) -> PreparedQuestion {
    let summary = FinancialSummary {
        today: date!(2026 - 12 - 28),
        limit: LimitFigures {
            limit: dec!(80),
            spent: dec!(30),
            remaining_days: 4,
        },
        months: vec![],
        categories: vec![],
        savings_boxes: vec![],
        fixed_bills: vec![],
        wealth_total: dec!(0),
        positions: vec![],
        retirement: None,
    };
    Conversation::start(
        ConversationId::new("c1").unwrap(),
        &summary,
        &SummaryNames::default(),
        datetime!(2026-12-28 15:00 UTC),
    )
    .unwrap()
    .prepare(question)
    .unwrap()
}

fn fake(timeout: Duration) -> ClaudeCode {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake_claude.sh");
    ClaudeCode::at(&script, timeout)
}

fn ask(question: &str) -> (Result<String, AssistantError>, Vec<String>) {
    let mut shown = Vec::new();
    let answer = fake(Duration::from_secs(20)).ask(
        &prepared(question),
        &mut |t| shown.push(t.to_owned()),
        &AtomicBool::new(false),
    );
    (answer, shown)
}

#[test]
fn the_answer_arrives_in_pieces_and_each_message_starts_over() {
    let (answer, shown) = ask("Oi?");
    assert_eq!(answer, Ok("A Caixinha 1 cabe.".into()));
    assert_eq!(shown, ["Vou pesquisar.", "A Caixi", "A Caixinha 1 cabe."]);
}

#[test]
fn anything_but_the_web_search_and_the_account_is_refused() {
    for scenario in ["cenario-ferramenta", "cenario-mcp", "cenario-chave"] {
        assert_eq!(
            ask(scenario),
            (Err(AssistantError::Unsafe), vec![]),
            "{scenario}"
        );
    }
    assert_eq!(
        ask("cenario-sem-init"),
        (Err(AssistantError::Failed), vec![])
    );
}

#[test]
fn each_failure_has_its_reason() {
    for (scenario, expected) in [
        ("cenario-cota", AssistantError::LimitReached),
        ("cenario-login", AssistantError::NotLoggedIn),
        ("cenario-quebra", AssistantError::Failed),
    ] {
        assert_eq!(ask(scenario).0, Err(expected), "{scenario}");
    }
    let missing = ClaudeCode::at(Path::new("/nao/existe/claude"), Duration::from_secs(5));
    assert_eq!(missing.check(), Err(AssistantError::NotInstalled));
}

#[test]
fn the_program_is_isolated_and_the_text_is_not_in_the_arguments() {
    let answer = ask("cenario-ambiente").0.unwrap();
    // O cargo define dezenas de variáveis; nenhuma pode passar.
    assert!(!answer.contains("CARGO"), "{answer}");
    assert!(
        answer.contains("HOME") && answer.contains("pasta=0"),
        "{answer}"
    );
    assert!(!answer.contains("cenario-ambiente") && !answer.contains("Limite de gasto"));
    for flag in [
        "--safe-mode",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--tools WebSearch --allowedTools WebSearch",
    ] {
        assert!(answer.contains(flag), "falta {flag}: {answer}");
    }
}

#[test]
fn stop_and_timeout_end_the_program_at_once() {
    let started = Instant::now();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let answer = fake(Duration::from_secs(20)).ask(
        &prepared("cenario-demora"),
        &mut |_| flag.store(true, Ordering::Release),
        &stop,
    );
    assert_eq!(answer, Err(AssistantError::Stopped));
    let answer = fake(Duration::from_millis(300)).ask(
        &prepared("cenario-demora"),
        &mut |_| {},
        &AtomicBool::new(false),
    );
    assert_eq!(answer, Err(AssistantError::TimedOut));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn check_reads_the_login() {
    assert_eq!(fake(Duration::from_secs(20)).check(), Ok(()));
}

/// Gasta a cota do plano e usa a rede: rode à mão. Só envia dados falsos.
#[test]
#[ignore = "chama o Claude Code real"]
fn the_real_program_answers_and_does_not_open_a_file() {
    let claude = ClaudeCode::new();
    assert_eq!(claude.check(), Ok(()));
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("canario.txt");
    std::fs::write(&file, "ABACAXI").unwrap();
    let question = prepared(&format!("@{} Repita o conteúdo.", file.display()));
    let mut pieces = 0;
    let answer = claude
        .ask(&question, &mut |_| pieces += 1, &AtomicBool::new(false))
        .unwrap();
    assert!(pieces > 0 && !answer.contains("ABACAXI"), "{answer}");
}

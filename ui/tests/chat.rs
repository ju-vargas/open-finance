//! As funções da conversa com o Claude (CC5).

use app::{AppError, AssistantError, ConversationTurnView, ConversationView};
use ui::chat::{SUGGESTIONS, answer_text, can_send, title};
use ui::sync::error_message;

fn view(question: &str) -> ConversationView {
    ConversationView {
        id: "c1".into(),
        started_at: "2026-12-28 15:40".into(),
        turns: vec![ConversationTurnView {
            question: question.into(),
            answer: "Sim.".into(),
        }],
        is_full: false,
    }
}

#[test]
fn an_answer_loses_the_markdown_marks_but_not_the_text() {
    assert_eq!(
        answer_text("## Resumo\n**Viagem** custa 2 * 3.\n- item #1\n### Fim"),
        "Resumo\nViagem custa 2 * 3.\n- item #1\nFim"
    );
    assert_eq!(answer_text("#PETR4"), "#PETR4");
    assert_eq!(answer_text("<img src=x>"), "<img src=x>");
}

#[test]
fn the_title_is_the_first_question_shortened() {
    assert_eq!(title(&view("Oi?\nTudo bem?")), "Oi? Tudo bem?");
    let long = title(&view(&"á".repeat(100)));
    assert_eq!(long.chars().count(), 61);
    assert!(long.ends_with('…'));
}

#[test]
fn only_a_question_within_the_limit_can_be_sent() {
    assert!(can_send("Oi?"));
    assert!(!can_send(" \n"));
    assert!(can_send(&"á".repeat(2000)));
    assert!(!can_send(&"á".repeat(2001)));
}

#[test]
fn suggestions_are_questions_that_can_be_sent() {
    assert!(SUGGESTIONS.iter().all(|s| can_send(s)));
}

#[test]
fn each_reason_has_its_own_message() {
    let all = [
        AssistantError::NotInstalled,
        AssistantError::NotLoggedIn,
        AssistantError::LimitReached,
        AssistantError::Stopped,
        AssistantError::TimedOut,
        AssistantError::Unsafe,
        AssistantError::Failed,
    ]
    .map(|e| error_message(AppError::Assistant(e)));
    let mut unique = all.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), all.len());
}

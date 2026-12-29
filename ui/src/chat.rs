//! A conversa com o Claude na aba IA (CC5). O estado fica no `Home`: trocar
//! de aba não interrompe a resposta.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use adapters::ClaudeCode;
use app::{AppError, Assistant, AssistantError, ConversationView, MAX_QUESTION_CHARS};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;

use crate::analysis::{ManualRequests, datetime_text};
use crate::entries::new_entry_id;
use crate::home::Services;
use crate::startup::{Problem, problem_message};
use crate::sync::error_message;

/// Clicar só preenche o campo; quem envia é o usuário (CC1).
pub const SUGGESTIONS: [&str; 6] = [
    "Onde gastei mais que o normal este mês?",
    "Minhas caixinhas cabem no meu orçamento?",
    "Quanto dá para economizar por mês, e em que categorias?",
    "Chego na aposentadoria com o aporte de hoje?",
    "Minha carteira está concentrada demais?",
    "O que saiu de notícia recente sobre as minhas ações?",
];

const TITLE_CHARS: usize = 60;
/// Um id que nenhuma conversa tem: mostra o resumo de agora.
const NEW_CONVERSATION: &str = "nova";

/// A resposta sem as marcas de negrito e de título do Markdown. Continua
/// sendo texto: nada vira HTML, link ou imagem.
pub fn answer_text(text: &str) -> String {
    text.lines()
        .map(|line| {
            let line = line.replace("**", "");
            let title = line.trim_start_matches('#');
            match title.strip_prefix(' ') {
                Some(rest) if title.len() < line.len() => rest.to_owned(),
                _ => line,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A primeira pergunta, numa linha.
pub fn title(view: &ConversationView) -> String {
    let question = view.turns.first().map_or("", |t| t.question.as_str());
    let line = question.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    let start: String = line.chars().take(TITLE_CHARS).collect();
    format!("{start}…")
}

pub fn can_send(draft: &str) -> bool {
    !draft.trim().is_empty() && draft.trim().chars().count() <= MAX_QUESTION_CHARS
}

/// A pergunta que está sendo respondida.
#[derive(Clone, PartialEq)]
struct Live {
    question: String,
    text: String,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ChatState {
    open: Signal<Option<ConversationView>>,
    list: Signal<Vec<ConversationView>>,
    draft: Signal<String>,
    live: Signal<Option<Live>>,
    stop: Signal<Arc<AtomicBool>>,
    message: Signal<Option<&'static str>>,
    preview: Signal<Option<String>>,
    /// `None` enquanto confere se o Claude Code está instalado e logado.
    ready: Signal<Option<Result<(), AssistantError>>>,
}

pub(crate) fn use_chat() -> ChatState {
    ChatState {
        open: use_signal(|| None),
        list: use_signal(Vec::new),
        draft: use_signal(String::new),
        live: use_signal(|| None),
        stop: use_signal(Arc::default),
        message: use_signal(|| None),
        preview: use_signal(|| None),
        ready: use_signal(|| None),
    }
}

async fn reload(services: Services, mut state: ChatState) {
    let app = services.app.clone();
    match tokio::task::spawn_blocking(move || app.conversations())
        .await
        .unwrap_or(Err(AppError::StorageUnavailable))
    {
        Ok(list) => state.list.set(list),
        Err(e) => state.message.set(Some(error_message(e))),
    }
}

/// Envia o que está no campo. Uma pergunta por vez.
fn send(services: Services, mut state: ChatState) {
    let question = state.draft.peek().trim().to_owned();
    if state.live.peek().is_some() || !can_send(&question) {
        return;
    }
    let current = state.open.peek().as_ref().map(|c| c.id.clone());
    let Some(id) = current.or_else(|| new_entry_id().ok()) else {
        state
            .message
            .set(Some(problem_message(Problem::RandomUnavailable)));
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    state.stop.set(stop.clone());
    state.message.set(None);
    state.preview.set(None);
    state.draft.set(String::new());
    state.live.set(Some(Live {
        question: question.clone(),
        text: String::new(),
    }));
    spawn_forever(async move {
        let (written, mut pieces) = tokio::sync::mpsc::unbounded_channel::<String>();
        let app = services.app.clone();
        let asked = question.clone();
        let job = tokio::task::spawn_blocking(move || {
            app.ask_assistant(
                &id,
                &asked,
                &ClaudeCode::new(),
                &mut |text| {
                    let _ = written.send(text.to_owned());
                },
                &stop,
            )
        });
        while let Some(mut text) = pieces.recv().await {
            while let Ok(newer) = pieces.try_recv() {
                text = newer;
            }
            if let Some(live) = state.live.write().as_mut() {
                live.text = text;
            }
        }
        match job
            .await
            .unwrap_or(Err(AppError::Assistant(AssistantError::Failed)))
        {
            Ok(view) => state.open.set(Some(view)),
            Err(e) => {
                state.message.set(Some(error_message(e)));
                state.draft.set(question);
            }
        }
        state.live.set(None);
        reload(services, state).await;
    });
}

async fn show_preview(services: Services, mut state: ChatState) {
    let id = state
        .open
        .peek()
        .as_ref()
        .map_or_else(|| NEW_CONVERSATION.to_owned(), |c| c.id.clone());
    let draft = state.draft.peek().trim().to_owned();
    let question = if draft.is_empty() {
        "(a sua pergunta entra aqui)".to_owned()
    } else {
        draft
    };
    let app = services.app.clone();
    let text = tokio::task::spawn_blocking(move || app.preview_question(&id, &question))
        .await
        .unwrap_or(Err(AppError::StorageUnavailable));
    match text {
        Ok(text) => {
            state.message.set(None);
            state.preview.set(Some(text));
        }
        Err(e) => state.message.set(Some(error_message(e))),
    }
}

#[component]
fn TurnBlock(question: String, answer: String, #[props(default)] writing: bool) -> Element {
    let answer = answer_text(&answer);
    rsx! {
        div { class: "turn",
            p { class: "question", {question} }
            if writing && answer.is_empty() {
                p { class: "mut", role: "status", "Pensando…" }
            } else {
                p { class: "answer", {answer} }
            }
        }
    }
}

/// As perguntas prontas: clicar só preenche o campo (CC1).
#[component]
fn Suggestions(chat: ChatState) -> Element {
    let mut state = chat;
    rsx! {
        h2 { "O que você quer saber?" }
        div { class: "suggestions",
            for s in SUGGESTIONS {
                button {
                    key: "{s}",
                    r#type: "button",
                    onclick: move |_| {
                        state.preview.set(None);
                        state.draft.set(s.to_owned());
                    },
                    {s}
                }
            }
        }
    }
}

#[component]
fn QuestionForm(services: Services, chat: ChatState, is_live: bool, is_full: bool) -> Element {
    let mut state = chat;
    let draft = state.draft.read().clone();
    let cannot_send = is_live || is_full || !can_send(&draft);
    let submit = {
        let services = services.clone();
        move |event: FormEvent| {
            event.prevent_default();
            send(services.clone(), state);
        }
    };
    let on_key = {
        let services = services.clone();
        move |event: KeyboardEvent| {
            if event.key() == Key::Enter && !event.modifiers().shift() {
                event.prevent_default();
                send(services.clone(), state);
            }
        }
    };
    let see = move |_| {
        let services = services.clone();
        async move { show_preview(services, state).await }
    };
    rsx! {
        form { class: "ask", onsubmit: submit,
            textarea {
                aria_label: "Sua pergunta",
                placeholder: if is_full { "Esta conversa chegou a 20 perguntas. Comece uma nova." } else { "Escreva a sua pergunta" },
                rows: "3",
                maxlength: "{MAX_QUESTION_CHARS}",
                disabled: is_live || is_full,
                value: "{draft}",
                oninput: move |event| {
                    // O texto mostrado deixaria de ser o que sai.
                    state.preview.set(None);
                    state.draft.set(event.value());
                },
                onkeydown: on_key,
            }
            div { class: "actions",
                if is_live {
                    button {
                        r#type: "button",
                        onclick: move |_| state.stop.peek().store(true, Ordering::Release),
                        "Parar"
                    }
                } else {
                    button { class: "pri", r#type: "submit", disabled: cannot_send, "Enviar" }
                    button { class: "link", r#type: "button", disabled: is_full, onclick: see, "Ver o texto que vai sair" }
                }
            }
        }
    }
}

#[component]
fn Preview(chat: ChatState) -> Element {
    let mut state = chat;
    let Some(text) = state.preview.read().clone() else {
        return rsx! {};
    };
    rsx! {
        div { class: "top-row gap-top",
            h2 { "O texto que vai sair" }
            button { r#type: "button", onclick: move |_| state.preview.set(None), "Fechar" }
        }
        textarea {
            aria_label: "O texto que vai sair",
            readonly: true,
            rows: "18",
            spellcheck: "false",
            value: "{text}",
        }
    }
}

#[component]
fn ConversationList(chat: ChatState, is_live: bool) -> Element {
    let mut state = chat;
    let open_id = state.open.read().as_ref().map(|c| c.id.clone());
    rsx! {
        section { class: "card c4 fit",
            h2 { "Conversas" }
            small { "As últimas 20, só neste computador" }
            if state.list.read().is_empty() {
                p { class: "mut gap-top", "Nenhuma ainda." }
            }
            ul { class: "rows",
                for c in state.list.read().iter().cloned() {
                    li { key: "{c.id}",
                        span { class: "m",
                            {title(&c)}
                            p { {datetime_text(&c.started_at)} }
                        }
                        button {
                            disabled: is_live || open_id.as_ref() == Some(&c.id),
                            onclick: move |_| {
                                state.preview.set(None);
                                state.message.set(None);
                                state.open.set(Some(c.clone()));
                            },
                            "Abrir"
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub(crate) fn AiTab(services: Services, chat: ChatState) -> Element {
    let mut state = chat;
    {
        let services = services.clone();
        use_future(move || {
            let services = services.clone();
            async move {
                reload(services, state).await;
                let checked = tokio::task::spawn_blocking(|| ClaudeCode::new().check())
                    .await
                    .unwrap_or(Err(AssistantError::Failed));
                state.ready.set(Some(checked));
            }
        });
    }
    let live = state.live.read().clone();
    let open = state.open.read().clone();
    let is_live = live.is_some();
    let is_full = open.as_ref().is_some_and(|c| c.is_full);
    let is_new = open.is_none() && !is_live;
    let problem = (*state.ready.read()).and_then(Result::err);
    rsx! {
        div { class: "head",
            div {
                h1 { "IA" }
                p { "Converse com o Claude pela conta logada no Claude Code deste computador. Cada pergunta usa a cota do seu plano." }
            }
            if !is_new {
                button {
                    disabled: is_live,
                    onclick: move |_| {
                        state.open.set(None);
                        state.preview.set(None);
                        state.message.set(None);
                    },
                    "Nova conversa"
                }
            }
        }
        div { class: "grid",
            section { class: "card c8 fit",
                if let Some(e) = problem {
                    p { class: "warning gap", role: "status", {error_message(AppError::Assistant(e))} }
                }
                if let Some(c) = open.as_ref() {
                    p { class: "note gap", "Com os dados de {datetime_text(&c.started_at)}. Para usar os de agora, comece uma nova conversa." }
                    for (i, t) in c.turns.iter().enumerate() {
                        TurnBlock { key: "{c.id}-{i}", question: t.question.clone(), answer: t.answer.clone() }
                    }
                }
                if let Some(l) = live {
                    TurnBlock { question: l.question, answer: l.text, writing: true }
                }
                if is_new {
                    Suggestions { chat }
                }
                QuestionForm { services: services.clone(), chat, is_live, is_full }
                if let Some(text) = *state.message.read() {
                    p { class: "message", role: "status", {text} }
                }
                p { class: "note",
                    "A pergunta e um resumo com valores arredondados vão para a Anthropic, sem nenhuma compra. Os nomes de caixinhas, contas fixas e categorias suas viram rótulos. O app não reconhece outros nomes: não escreva nomes de pessoas nem documentos."
                }
                Preview { chat }
            }
            ConversationList { chat, is_live }
            details { class: "card c12", open: problem.is_some(),
                summary { "Levar um pedido ao claude.ai à mão" }
                ManualRequests { services }
            }
        }
    }
}

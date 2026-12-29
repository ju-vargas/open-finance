//! O caminho de reserva da aba IA (AU1–AU4, CC1): o app monta o pedido, o
//! usuário confere, copia e cola no claude.ai, e pode guardar a resposta.

use app::{AnalysisRequestView, AnalysisType, AppError};
use dioxus::prelude::*;

use crate::entries::new_entry_id;
use crate::form_state::text_of;
use crate::home::Services;
use crate::startup::{Problem, problem_message};
use crate::sync::error_message;

/// Na ordem dos botões.
pub const ANALYSIS_TYPES: [AnalysisType; 3] = [
    AnalysisType::LongTermPlans,
    AnalysisType::SavingsBoxBudget,
    AnalysisType::StockResearch,
];

pub fn button_label(t: AnalysisType) -> &'static str {
    match t {
        AnalysisType::LongTermPlans => "Analisar planos de longo prazo",
        AnalysisType::SavingsBoxBudget => "Sugerir orçamento das caixinhas",
        AnalysisType::StockResearch => "Pesquisar minhas ações",
    }
}

pub fn type_label(t: AnalysisType) -> &'static str {
    match t {
        AnalysisType::LongTermPlans => "Planos de longo prazo",
        AnalysisType::SavingsBoxBudget => "Orçamento das caixinhas",
        AnalysisType::StockResearch => "Pesquisa sobre ações",
    }
}

/// "2026-12-22 15:40" → "22/12/2026 15:40".
pub fn datetime_text(text: &str) -> String {
    match (
        text.get(0..4),
        text.get(5..7),
        text.get(8..10),
        text.get(11..16),
    ) {
        (Some(year), Some(month), Some(day), Some(time)) if text.len() == 16 => {
            format!("{day}/{month}/{year} {time}")
        }
        _ => text.to_owned(),
    }
}

/// Se a resposta já foi guardada (AU4).
pub fn answer_label(view: &AnalysisRequestView) -> &'static str {
    if view.response.is_some() {
        "com resposta"
    } else {
        "sem resposta"
    }
}

pub const TEXT_ELEMENT_ID: &str = "analysis-text";

/// Seleciona a caixa do texto e pede a cópia. Lê a caixa pelo id: o texto
/// do pedido nunca entra no código (AU2).
pub const COPY_SCRIPT: &str = r#"
const box = document.getElementById("analysis-text");
if (!box) { return false; }
box.focus();
box.select();
let ok = false;
try { ok = document.execCommand("copy"); } catch (e) { ok = false; }
return ok;
"#;

const COPIED: &str = "Copiado. Cole no claude.ai.";
const NOT_COPIED: &str = "Não foi possível copiar. Selecione o texto da caixa e copie com Ctrl+C.";
const MAX_RESPONSE_CHARS: &str = "100000";

type HistorySignal = Signal<Option<Result<Vec<AnalysisRequestView>, AppError>>>;

#[derive(Clone, Copy, PartialEq)]
struct AnalysisState {
    history: HistorySignal,
    open: Signal<Option<AnalysisRequestView>>,
    busy: Signal<bool>,
    message: Signal<Option<&'static str>>,
}

async fn reload(services: Services, mut history: HistorySignal) {
    let app = services.app.clone();
    let read = tokio::task::spawn_blocking(move || app.analysis_requests())
        .await
        .unwrap_or(Err(AppError::StorageUnavailable));
    history.set(Some(read));
}

/// Um pedido novo ou uma resposta, numa thread de trabalho (AU1, AU3).
async fn write(
    services: Services,
    mut state: AnalysisState,
    ok: Option<&'static str>,
    job: impl FnOnce(&app::App<adapters::SystemClock>) -> Result<AnalysisRequestView, AppError>
    + Send
    + 'static,
) {
    state.busy.set(true);
    state.message.set(None);
    let app = services.app.clone();
    let result = tokio::task::spawn_blocking(move || job(&app))
        .await
        .unwrap_or(Err(AppError::StorageUnavailable));
    match result {
        Ok(view) => {
            state.open.set(Some(view));
            state.message.set(ok);
        }
        Err(e) => state.message.set(Some(error_message(e))),
    }
    state.busy.set(false);
    reload(services, state.history).await;
}

#[component]
pub(crate) fn ManualRequests(services: Services) -> Element {
    let mut state = AnalysisState {
        history: use_signal(|| None),
        open: use_signal(|| None),
        busy: use_signal(|| false),
        message: use_signal(|| None),
    };
    {
        let services = services.clone();
        use_future(move || reload(services.clone(), state.history));
    }
    let busy = *state.busy.read();
    let ask = {
        let services = services.clone();
        move |t: AnalysisType| {
            let services = services.clone();
            move |_| {
                let Ok(id) = new_entry_id() else {
                    state
                        .message
                        .set(Some(problem_message(Problem::RandomUnavailable)));
                    return;
                };
                spawn(write(services.clone(), state, None, move |app| {
                    app.request_analysis(&id, t)
                }));
            }
        }
    };
    let history = match &*state.history.read() {
        None => rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(list)) if list.is_empty() => rsx! {
            p { class: "mut", "Nenhum pedido ainda." }
        },
        Some(Ok(list)) => {
            let items = list.clone();
            rsx! {
                ul { class: "rows",
                    for item in items {
                        li { key: "{item.id}",
                            span { class: "m",
                                {type_label(item.analysis_type)}
                                p { {datetime_text(&item.requested_at)} }
                            }
                            span { class: "plain", {answer_label(&item)} }
                            button {
                                onclick: {
                                    let item = item.clone();
                                    move |_| {
                                        state.message.set(None);
                                        state.open.set(Some(item.clone()));
                                    }
                                },
                                "Abrir"
                            }
                        }
                    }
                }
            }
        }
    };
    let open = state.open.read().clone();
    let open_type = open.as_ref().map(|v| v.analysis_type);
    rsx! {
        p { class: "note gap", "Escolha um pedido, copie o texto e cole no claude.ai. Ele leva só números arredondados e rótulos como \"Caixinha 1\". Os nomes ficam neste computador." }
        div { class: "grid eq",
            div { class: "c12",
                // Cada clique monta um pedido novo; o do pedido aberto fica marcado (VS11).
                div { class: "seg", role: "group", aria_label: "Novo pedido",
                    for t in ANALYSIS_TYPES {
                        button {
                            key: "{t.as_str()}",
                            aria_pressed: open_type == Some(t),
                            disabled: busy,
                            onclick: ask(t),
                            {button_label(t)}
                        }
                    }
                }
                if busy {
                    p { class: "message", role: "status", "Aguarde…" }
                }
                if let Some(text) = *state.message.read() {
                    p { class: "message", role: "status", {text} }
                }
            }
            if let Some(view) = open {
                OpenRequest { key: "{view.id}", services: services.clone(), state, view }
            }
            section { class: "card c12",
                h2 { "Histórico" }
                small { "Os últimos 20 pedidos" }
                {history}
            }
        }
    }
}

#[component]
fn OpenRequest(services: Services, state: AnalysisState, view: AnalysisRequestView) -> Element {
    let mut copy_status = use_signal(|| None::<&'static str>);
    let busy = *state.busy.read();
    let copy = move |_| {
        spawn(async move {
            let copied = document::eval(COPY_SCRIPT)
                .join::<bool>()
                .await
                .unwrap_or(false);
            copy_status.set(Some(if copied { COPIED } else { NOT_COPIED }));
        });
    };
    let save = {
        let id = view.id.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let id = id.clone();
            let response = text_of(&event, "response");
            spawn(write(
                services.clone(),
                state,
                Some("Resposta guardada."),
                move |app| app.record_analysis_answer(&id, &response),
            ));
        }
    };
    let response = view.response.clone().unwrap_or_default();
    rsx! {
        section { class: "card c7",
            div { class: "top-row",
                h2 { "{type_label(view.analysis_type)} · {datetime_text(&view.requested_at)}" }
                button { class: "pri", r#type: "button", onclick: copy, "Copiar" }
            }
            if let Some(status) = *copy_status.read() {
                p { class: "message", role: "status", {status} }
            }
            textarea {
                id: TEXT_ELEMENT_ID,
                aria_label: "Texto do pedido",
                readonly: true,
                rows: "20",
                spellcheck: "false",
                value: "{view.text}",
            }
        }
        div { class: "c5 stack",
            if !view.legend.is_empty() {
                section { class: "card",
                    h2 { "Legenda" }
                    small { "Só neste computador, não vai no texto copiado" }
                    ul { class: "rows legend-rows",
                        for entry in view.legend.iter() {
                            li { key: "{entry.label}",
                                span { class: "mut", {entry.label.clone()} }
                                span { class: "m", {entry.name.clone()} }
                            }
                        }
                    }
                }
            }
            section { class: "card",
                {rsx! { form { key: "answer-{view.id}", onsubmit: save,
                    label { "Resposta do Claude"
                        textarea {
                            name: "response",
                            rows: "6",
                            maxlength: MAX_RESPONSE_CHARS,
                            initial_value: "{response}",
                        }
                    }
                    div {
                        button { r#type: "submit", disabled: busy, "Guardar resposta" }
                    }
                } }}
            }
        }
    }
}

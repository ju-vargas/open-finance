//! A nota na linha de um gasto (NG1).

use app::{AppError, ExpenseKey};
use dioxus::prelude::*;

use crate::form_state::text_of;
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::sync::error_message;

pub fn titled(description: Option<&str>, note: Option<&str>) -> String {
    let name = description
        .filter(|d| !d.is_empty())
        .unwrap_or("Sem descrição");
    match note {
        Some(note) => format!("{name} · {note}"),
        None => name.to_owned(),
    }
}

#[component]
pub(crate) fn NoteEditor(
    services: Services,
    limit: LimitSignal,
    expense: ExpenseKey,
    current: Option<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let mut error = use_signal(|| None::<&'static str>);
    let mut saving = use_signal(|| false);
    let label = if current.is_some() {
        "Editar nota"
    } else {
        "Adicionar nota"
    };
    if !open() {
        return rsx! {
            button {
                class: "link change",
                r#type: "button",
                onclick: move |_| {
                    error.set(None);
                    open.set(true);
                },
                {label}
            }
        };
    }
    let save = move |note: String| {
        let (services, expense) = (services.clone(), expense.clone());
        saving.set(true);
        spawn(async move {
            let app = services.app.clone();
            let result = tokio::task::spawn_blocking(move || app.annotate_expense(&expense, &note))
                .await
                .unwrap_or(Err(AppError::StorageUnavailable));
            saving.set(false);
            match result {
                Ok(()) => open.set(false),
                Err(e) => error.set(Some(error_message(e))),
            }
            refresh_limit(services, limit).await;
        });
    };
    let mut erase = save.clone();
    let mut save = save;
    rsx! {
        form {
            class: "change",
            onsubmit: move |event: FormEvent| {
                event.prevent_default();
                save(text_of(&event, "note"));
            },
            input {
                name: "note",
                aria_label: "Nota",
                placeholder: "Ex.: fone",
                autocomplete: "off",
                maxlength: "100",
                initial_value: current.clone().unwrap_or_default(),
            }
            button { class: "pri", r#type: "submit", disabled: saving(), "Salvar" }
            if current.is_some() {
                button {
                    r#type: "button",
                    disabled: saving(),
                    onclick: move |_| erase(String::new()),
                    "Apagar"
                }
            }
            button { r#type: "button", onclick: move |_| open.set(false), "Cancelar" }
            if let Some(text) = error() {
                p { class: "bad-t", role: "status", {text} }
            }
        }
    }
}

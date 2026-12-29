//! O que as abas de lista e formulário compartilham: a mensagem, a remoção à
//! espera do segundo clique e o id de cada envio (UI15, UI16).

use app::AppError;
use dioxus::prelude::*;

use crate::entries::new_entry_id;
use crate::recovery::RandomUnavailable;
use crate::startup::{Problem, problem_message};
use crate::sync::error_message;

pub(crate) const INVALID_AMOUNT: &str = "Valor inválido. Use, por exemplo, 12,50 ou 1.234,56.";

pub(crate) fn text_of(form: &FormEvent, name: &str) -> String {
    match form.get_first(name) {
        Some(FormValue::Text(value)) => value,
        _ => String::new(),
    }
}

/// Palavra-chave opcional: vazia vira `None`.
pub(crate) fn keyword_of(form: &FormEvent) -> Option<String> {
    let typed = text_of(form, "keyword");
    let typed = typed.trim();
    (!typed.is_empty()).then(|| typed.to_owned())
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct FormState {
    message: Signal<Option<&'static str>>,
    confirm: Signal<Option<String>>,
    entry_id: Signal<Result<String, RandomUnavailable>>,
    generation: Signal<u32>,
}

impl FormState {
    pub(crate) fn use_new() -> Self {
        Self {
            message: use_signal(|| None),
            confirm: use_signal(|| None),
            entry_id: use_signal(new_entry_id),
            generation: use_signal(|| 0),
        }
    }

    pub(crate) fn message(&self) -> Option<&'static str> {
        *self.message.read()
    }

    pub(crate) fn say(mut self, text: &'static str) {
        self.message.set(Some(text));
    }

    pub(crate) fn show(self, result: Result<(), AppError>, ok: &'static str) {
        self.say(match result {
            Ok(()) => ok,
            Err(e) => error_message(e),
        });
    }

    /// Mostra o resultado de uma mudança e esquece a remoção pedida.
    pub(crate) fn report(mut self, result: Result<(), AppError>, ok: &'static str) {
        self.show(result, ok);
        self.confirm.set(None);
    }

    /// Antes de outra ação: some a mensagem e a remoção pedida.
    pub(crate) fn clear(mut self) {
        self.message.set(None);
        self.confirm.set(None);
    }

    pub(crate) fn asked(&self, id: &str) -> bool {
        self.confirm.read().as_deref() == Some(id)
    }

    pub(crate) fn ask(mut self, id: String) {
        self.message.set(None);
        self.confirm.set(Some(id));
    }

    /// O id deste envio; sem gerador aleatório, avisa e devolve `None`.
    pub(crate) fn entry_id(self) -> Option<String> {
        let id = self.entry_id.read().clone();
        match id {
            Ok(id) => Some(id),
            Err(_) => {
                self.say(problem_message(Problem::RandomUnavailable));
                None
            }
        }
    }

    /// Muda a chave dos formulários, que voltam vazios.
    pub(crate) fn reset(mut self) {
        self.generation.set((self.generation)().wrapping_add(1));
    }

    /// Depois de um envio aceito: um id novo e os formulários vazios.
    pub(crate) fn saved(mut self) {
        self.entry_id.set(new_entry_id());
        self.reset();
    }

    pub(crate) fn generation(&self) -> u32 {
        *self.generation.read()
    }
}

#[component]
pub(crate) fn FormMessage(form: FormState) -> Element {
    rsx! {
        if let Some(text) = form.message() {
            p { class: "message", role: "status", {text} }
        }
    }
}

/// O primeiro clique pede a confirmação; o segundo chama `on_confirm`.
#[component]
pub(crate) fn ConfirmButton(
    form: FormState,
    id: String,
    label: &'static str,
    confirm_label: &'static str,
    on_confirm: EventHandler<()>,
) -> Element {
    let asked = form.asked(&id);
    rsx! {
        button {
            r#type: "button",
            // Dentro de um menu, o primeiro clique não o fecha (VS10).
            "data-keep": if !asked { "true" },
            onclick: move |_| {
                if asked {
                    on_confirm.call(());
                } else {
                    form.ask(id.clone());
                }
            },
            if asked { {confirm_label} } else { {label} }
        }
    }
}

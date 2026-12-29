//! A tela Configurações: as credenciais e as conexões do Meu Pluggy (UI7,
//! UI8, VS8). A lógica fica em `settings`.

use app::{CredentialProvider, MAX_CONNECTIONS};
use dioxus::prelude::*;
use zeroize::Zeroizing;

use crate::home::Services;
use crate::settings::{configured_label, connection_lines};
use crate::sync::error_message;

fn text(form: &FormEvent, name: &str) -> Zeroizing<String> {
    match form.get_first(name) {
        Some(FormValue::Text(value)) => Zeroizing::new(value),
        _ => Zeroizing::new(String::new()),
    }
}

#[component]
pub(crate) fn SettingsTab(services: Services) -> Element {
    // Cresce quando a lista de conexões muda por fora do formulário dela.
    let connections = use_signal(|| 0u32);
    rsx! {
        div { class: "head", h1 { "Configurações" } }
        div { class: "grid eq",
            Credentials { services: services.clone(), connections }
            Connections { services, connections }
        }
    }
}

#[component]
fn Credentials(services: Services, connections: Signal<u32>) -> Element {
    // Trocar a geração recria os formulários, o que limpa os campos.
    let mut generation = use_signal(|| 0u32);
    let mut connections = connections;
    let mut message = use_signal(|| None::<&'static str>);
    let mut confirm = use_signal(|| None::<CredentialProvider>);
    let app = services.app.clone();
    let clock = app.clock();
    let pluggy_label = match app.credential_status(CredentialProvider::OpenFinance) {
        Ok(status) => configured_label(&status, clock),
        Err(e) => error_message(e).to_owned(),
    };
    let key = *generation.read();

    let mut done = move |result: Result<(), app::AppError>, ok: &'static str| {
        message.set(Some(match result {
            Ok(()) => ok,
            Err(e) => error_message(e),
        }));
        confirm.set(None);
        generation.set(generation().wrapping_add(1));
    };

    let save_pluggy = {
        let app = services.app.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let id = text(&event, "client_id");
            let secret = text(&event, "client_secret");
            done(
                app.configure_open_finance(&id, &secret),
                "Credencial do Meu Pluggy salva.",
            );
        }
    };
    let mut remove_pluggy = {
        let app = services.app.clone();
        move |provider: CredentialProvider| {
            if *confirm.read() == Some(provider) {
                done(app.remove_credential(provider), "Credencial removida.");
                // Removida ou não, a caixa das conexões mostra o que ficou (VS8).
                connections.with_mut(|n| *n = n.wrapping_add(1));
            } else {
                message.set(None);
                confirm.set(Some(provider));
            }
        }
    };
    let pending = *confirm.read();

    rsx! {
        section { class: "card c6",
            div { class: "top-row",
                h2 { "Credenciais do Meu Pluggy" }
                span { class: "plain", {pluggy_label} }
            }
            p { class: "mut gap", "Os segredos ficam só no cofre do sistema. Aqui aparece apenas desde quando cada um está configurado." }
            {rsx! { form { key: "pluggy-{key}", onsubmit: save_pluggy,
                label { "Client ID"
                    input { name: "client_id", r#type: "password", autocomplete: "off", spellcheck: "false" }
                }
                label { "Client Secret"
                    input { name: "client_secret", r#type: "password", autocomplete: "off", spellcheck: "false" }
                }
                div { class: "acts",
                    button { class: "pri", r#type: "submit", "Salvar" }
                    button {
                        r#type: "button",
                        onclick: move |_| remove_pluggy(CredentialProvider::OpenFinance),
                        if pending == Some(CredentialProvider::OpenFinance) { "Confirmar remoção" } else { "Remover" }
                    }
                }
            } }}
            p { class: if pending.is_some() { "note bad-t" } else { "note" },
                "Remover a credencial do Meu Pluggy apaga também a lista de conexões."
            }
            if let Some(text) = *message.read() {
                p { class: "message", role: "status", {text} }
            }
        }
    }
}

#[component]
fn Connections(services: Services, connections: Signal<u32>) -> Element {
    let mut connections = connections;
    let mut message = use_signal(|| None::<&'static str>);
    // Ler o sinal relê a lista quando a credencial é removida (VS8).
    let key = *connections.read();
    let (ids, problem) = match services.app.open_finance_connections() {
        Ok(ids) => (ids, None),
        Err(e) => (Vec::new(), Some(error_message(e))),
    };
    let current = ids.join("\n");
    let app = services.app.clone();
    let save = move |event: FormEvent| {
        event.prevent_default();
        let typed = text(&event, "connections");
        let ids = connection_lines(&typed);
        match app.set_open_finance_connections(&ids) {
            // Recria a caixa com a lista salva, já normalizada.
            Ok(()) => {
                message.set(Some("Conexões salvas."));
                connections.with_mut(|n| *n = n.wrapping_add(1));
            }
            // Com erro, o texto digitado fica para ser corrigido.
            Err(e) => message.set(Some(error_message(e))),
        }
    };
    let shown = message.read().or(problem);
    rsx! {
        section { class: "card c6",
            div { class: "top-row",
                h2 { "Conexões do Meu Pluggy" }
                span { class: "plain", "{ids.len()} de {MAX_CONNECTIONS}" }
            }
            p { class: "mut gap", "Um id de conexão por linha, como aparece no Meu Pluggy (formato UUID). No máximo {MAX_CONNECTIONS}." }
            {rsx! { form { key: "connections-{key}", onsubmit: save,
                textarea {
                    name: "connections",
                    aria_label: "Conexões",
                    rows: "7",
                    spellcheck: "false",
                    autocomplete: "off",
                    initial_value: "{current}",
                }
                div {
                    button { class: "pri", r#type: "submit", "Salvar" }
                }
            } }}
            if let Some(text) = shown {
                p { class: "message", role: "status", {text} }
            }
        }
    }
}

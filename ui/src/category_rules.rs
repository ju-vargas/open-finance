//! "Regras", no fim da aba Categorias (RN4).

use app::{AppError, CategoryRuleView};
use dioxus::prelude::*;

use crate::category_picker::{CategorySelect, category_of, use_category_names};
use crate::form_state::{ConfirmButton, FormMessage, FormState, text_of};
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::sync::error_message;

/// Roda uma mudança fora da tela e relê tudo o que depende das categorias.
fn change(
    services: Services,
    limit: LimitSignal,
    form: FormState,
    ok: &'static str,
    command: impl FnOnce(&Services) -> Result<(), AppError> + Send + 'static,
    done: impl FnOnce() + 'static,
) {
    spawn(async move {
        let inner = services.clone();
        let result = tokio::task::spawn_blocking(move || command(&inner))
            .await
            .unwrap_or(Err(AppError::StorageUnavailable));
        if result.is_ok() {
            done();
        }
        form.report(result, ok);
        refresh_limit(services, limit).await;
    });
}

#[component]
pub(crate) fn CategoryRules(services: Services, limit: LimitSignal) -> Element {
    let form = FormState::use_new();
    let names = use_category_names(services.clone(), limit);
    let rules = {
        let app = services.app.clone();
        use_resource(move || {
            // Ler o sinal inscreve o recurso: uma troca também cria regra.
            let _ = limit.read();
            let app = app.clone();
            async move {
                tokio::task::spawn_blocking(move || app.category_rules())
                    .await
                    .unwrap_or(Err(AppError::StorageUnavailable))
            }
        })
    };
    let create = {
        let services = services.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let (name, category) = (text_of(&event, "name"), category_of(&event));
            change(
                services.clone(),
                limit,
                form,
                "Regra salva.",
                move |s| s.app.set_category_rule(&name, &category),
                move || form.reset(),
            );
        }
    };
    let list = match &*rules.read() {
        None => rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(list)) if list.is_empty() => rsx! {
            p { class: "mut", "Nenhuma regra ainda. Trocar a categoria de um gasto cria uma." }
        },
        Some(Ok(list)) => rsx! {
            ul { class: "rows",
                for rule in list.clone() {
                    RuleRow { key: "{rule.name}", services: services.clone(), limit, form, rule, names: names() }
                }
            }
        },
    };
    rsx! {
        section { class: "card gap-top",
            h2 { "Regras" }
            p { class: "mut", "Compras com o nome vão para a categoria escolhida, menos as que você mudou sozinhas. Apagar uma regra não muda os gastos que já estão na categoria." }
            FormMessage { form }
            {list}
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "rule-{form.generation()}", class: "new-rule", onsubmit: create,
                    div { class: "fields",
                        label { "Nome da loja, como aparece no extrato"
                            input { name: "name", autocomplete: "off", maxlength: "128", required: true }
                        }
                        label { "Categoria"
                            CategorySelect { names: names(), current: "" }
                        }
                    }
                    div {
                        button { class: "pri", r#type: "submit", "Nova regra" }
                    }
                }
            }}
        }
    }
}

#[component]
fn RuleRow(
    services: Services,
    limit: LimitSignal,
    form: FormState,
    rule: CategoryRuleView,
    names: Vec<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let submit = {
        let (services, name) = (services.clone(), rule.name.clone());
        move |event: FormEvent| {
            event.prevent_default();
            let (name, category) = (name.clone(), category_of(&event));
            change(
                services.clone(),
                limit,
                form,
                "Regra atualizada.",
                move |s| s.app.set_category_rule(&name, &category),
                move || open.set(false),
            );
        }
    };
    let remove = {
        let name = rule.name.clone();
        move |()| {
            let name = name.clone();
            change(
                services.clone(),
                limit,
                form,
                "Regra apagada.",
                move |s| s.app.remove_category_rule(&name),
                || (),
            );
        }
    };
    rsx! {
        li {
            div { class: "m",
                b { {rule.name.clone()} }
                if open() {
                    form { class: "change", onsubmit: submit,
                        CategorySelect { names, current: rule.category.clone() }
                        button { class: "pri", r#type: "submit", "Salvar" }
                        button { r#type: "button", onclick: move |_| open.set(false), "Cancelar" }
                    }
                } else {
                    p { {rule.category.clone()} }
                }
            }
            if !open() {
                button {
                    r#type: "button",
                    onclick: move |_| {
                        form.clear();
                        open.set(true);
                    },
                    "Mudar"
                }
                ConfirmButton {
                    form,
                    id: rule.name.clone(),
                    label: "Apagar",
                    confirm_label: "Confirmar",
                    on_confirm: remove,
                }
            }
        }
    }
}

//! "Trocar categoria" na linha de um gasto (TC3).

use app::{AppError, ExpenseKey};
use dioxus::prelude::*;

use crate::entries::cash_category;
use crate::form_state::text_of;
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::sync::error_message;

/// A chave de uma linha: segue o gasto quando a lista muda, para a troca
/// aberta não passar a outra linha.
pub fn row_key(expense: Option<&ExpenseKey>, position: usize) -> String {
    match expense {
        Some(ExpenseKey::Transaction(id)) => format!("t:{id}"),
        Some(ExpenseKey::CashExpense(id)) => format!("c:{id}"),
        None => format!("n:{position}"),
    }
}

/// As mesmas categorias, sem diferenciar maiúsculas.
pub fn is_same_category(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// As categorias da lista, relidas quando algo muda. Vazia enquanto
/// carrega ou com erro.
pub(crate) fn use_category_names(services: Services, limit: LimitSignal) -> Memo<Vec<String>> {
    let names = use_resource(move || {
        // Ler o sinal inscreve o recurso: ele roda de novo quando o limite muda.
        let _ = limit.read();
        let app = services.app.clone();
        async move {
            tokio::task::spawn_blocking(move || app.category_names())
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default()
        }
    });
    use_memo(move || names.read().clone().unwrap_or_default())
}

/// Até onde a troca vale, dito antes de salvar (RN4, NG2).
pub fn reach(rule_name: Option<&str>, only_this: bool) -> String {
    match rule_name {
        Some(_) if only_this => {
            "Vale só para esta compra. Nenhuma regra muda a categoria dela.".to_owned()
        }
        Some(name) => format!(
            "Vale para todas as compras de {name}, as de antes e as próximas, menos as que você mudou sozinhas."
        ),
        None => "Vale só para este gasto.".to_owned(),
    }
}

/// O valor de "Nova categoria…" na lista: nenhuma categoria tem nome vazio.
const NEW: &str = "";

pub(crate) fn category_of(event: &FormEvent) -> String {
    cash_category(&text_of(event, "category"), &text_of(event, "new-category"))
}

/// São dois campos do formulário: leia o valor com [`category_of`].
#[component]
pub(crate) fn CategorySelect(names: Vec<String>, current: String) -> Element {
    // A escolha fica guardada: redesenhar a lista não pode desfazê-la.
    let mut choice = use_signal(|| None::<String>);
    let creating = choice().as_deref() == Some(NEW);
    let chosen = choice().unwrap_or(current);
    let typing = creating || names.is_empty();
    rsx! {
        if !names.is_empty() {
            select {
                name: "category",
                aria_label: "Categoria",
                onchange: move |e| choice.set(Some(e.value())),
                for name in names {
                    option {
                        key: "{name}",
                        value: "{name}",
                        selected: is_same_category(&name, &chosen),
                        {name.clone()}
                    }
                }
                option { value: NEW, selected: creating, "Nova categoria…" }
            }
        }
        if typing {
            input {
                name: "new-category",
                aria_label: "Nome da categoria nova",
                placeholder: "Nome da categoria",
                autocomplete: "off",
                maxlength: "40",
                required: true,
            }
        }
    }
}

#[component]
pub(crate) fn CategoryPicker(
    services: Services,
    limit: LimitSignal,
    expense: ExpenseKey,
    rule_name: Option<String>,
    has_own_category: bool,
    current: String,
    names: Vec<String>,
) -> Element {
    // Sem nome de loja, a troca já vale só para o gasto (NG3).
    let has_choice = rule_name.is_some();
    let mut only_this = use_signal(|| has_own_category);
    let mut open = use_signal(|| false);
    let mut error = use_signal(|| None::<&'static str>);
    let mut saving = use_signal(|| false);
    if !open() {
        return rsx! {
            button {
                class: "link change",
                r#type: "button",
                onclick: move |_| {
                    error.set(None);
                    only_this.set(has_own_category);
                    open.set(true);
                },
                "Trocar categoria"
            }
        };
    }
    let submit = move |event: FormEvent| {
        event.prevent_default();
        let category = category_of(&event);
        let (services, expense) = (services.clone(), expense.clone());
        let alone = has_choice && only_this();
        saving.set(true);
        spawn(async move {
            let app = services.app.clone();
            let result = tokio::task::spawn_blocking(move || {
                if alone {
                    app.change_only_this_expense(&expense, &category)
                } else {
                    app.change_expense_category(&expense, &category)
                }
            })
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
    rsx! {
        form { class: "change", onsubmit: submit,
            CategorySelect { names, current }
            button { class: "pri", r#type: "submit", disabled: saving(), "Salvar" }
            button { r#type: "button", onclick: move |_| open.set(false), "Cancelar" }
            if has_choice {
                fieldset { class: "scope", aria_label: "Quais compras mudam",
                    for (label, alone) in [("Todas as compras deste nome", false), ("Só esta compra", true)] {
                        label { key: "{alone}",
                            input {
                                r#type: "radio",
                                name: "scope",
                                value: "{alone}",
                                initial_checked: only_this() == alone,
                                onchange: move |_| only_this.set(alone),
                            }
                            {label}
                        }
                    }
                }
            }
            p { class: "mut", {reach(rule_name.as_deref(), only_this())} }
            if let Some(text) = error() {
                p { class: "bad-t", role: "status", {text} }
            }
        }
    }
}

//! A tela Extrato (EX1–EX3): o que o banco mandou, das contas e dos cartões.

use app::{AppError, StatementEntryView, StatementMark, StatementView};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::PrimitiveDateTime;

use crate::category_picker::{CategoryPicker, row_key, use_category_names};
use crate::chart::number;
use crate::home::{LimitSignal, Services};
use crate::note::{NoteEditor, titled};
use crate::sync::error_message;
use crate::today::{brl, month_name, month_short};

/// O rótulo do que não é gasto (EX1).
pub fn mark_label(mark: StatementMark) -> Option<&'static str> {
    match mark {
        StatementMark::Expense => None,
        StatementMark::Inflow => Some("Entrada"),
        StatementMark::Internal => Some("Não conta como gasto"),
        StatementMark::Withdrawal => Some("Saque · não conta como gasto"),
    }
}

/// "R$ 89,90" numa saída e "+R$ 5.000,00" numa entrada.
pub fn signed_amount(text: &str) -> String {
    let value = brl(text).unwrap_or_else(|| text.to_owned());
    match value.strip_prefix('-') {
        Some(outflow) => outflow.to_owned(),
        None => format!("+{value}"),
    }
}

/// As transações de uma conta ou de um cartão; sem escolha, todas.
pub fn entries_of(view: &StatementView, source: Option<&str>) -> Vec<StatementEntryView> {
    view.entries
        .iter()
        .filter(|e| source.is_none_or(|s| e.source == s))
        .cloned()
        .collect()
}

/// "3 lançamentos em dezembro, R$ 120,00 em gastos".
pub fn statement_summary(entries: &[StatementEntryView], month: &str) -> String {
    let spent = entries
        .iter()
        .filter(|e| e.mark == StatementMark::Expense)
        .fold(Decimal::ZERO, |sum, e| {
            sum.saturating_sub(number(&e.amount))
        });
    let spent = format!("{spent:.2}");
    let count = entries.len();
    let what = if count == 1 {
        "lançamento"
    } else {
        "lançamentos"
    };
    format!(
        "{count} {what} em {}, {} em gastos",
        month_name(month),
        brl(&spent).unwrap_or(spent)
    )
}

pub fn bank_date_text(at: PrimitiveDateTime) -> String {
    format!(
        "Dados do banco de {:02}/{:02} às {:02}:{:02}. O Meu Pluggy lê o banco uma vez por dia: uma compra mais nova que isso ainda não aparece.",
        at.day(),
        u8::from(at.month()),
        at.hour(),
        at.minute()
    )
}

#[component]
pub(crate) fn StatementTab(services: Services, limit: LimitSignal) -> Element {
    let mut month = use_signal(|| None::<String>);
    let mut source = use_signal(|| None::<String>);
    let names = use_category_names(services.clone(), limit);
    let app = services.app.clone();
    let statement = use_resource(move || {
        // Ler os sinais inscreve o recurso: outro mês ou uma sincronização
        // nova releem o extrato.
        let _ = limit.read();
        let (app, month) = (app.clone(), month());
        async move {
            tokio::task::spawn_blocking(move || app.statement(month.as_deref()))
                .await
                .unwrap_or(Err(AppError::StorageUnavailable))
        }
    });
    let view = match &*statement.read() {
        None => return rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => return rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(view)) => view.clone(),
    };
    let chosen = source();
    let entries = entries_of(&view, chosen.as_deref());
    let summary = statement_summary(&entries, &view.month);
    rsx! {
        div { class: "head",
            div {
                h1 { "Extrato" }
                p { "Tudo o que o banco mandou das contas e dos cartões. Gastos em dinheiro ficam em Categorias." }
            }
            div { class: "seg", role: "group", aria_label: "Mês",
                for m in view.months.clone() {
                    button {
                        key: "{m}",
                        aria_pressed: m == view.month,
                        title: month_name(&m),
                        onclick: {
                            let m = m.clone();
                            move |_| month.set(Some(m.clone()))
                        },
                        {month_short(&m)}
                    }
                }
            }
        }
        section { class: "card",
            if view.sources.len() > 1 {
                div { class: "seg", role: "group", aria_label: "Conta ou cartão",
                    button {
                        aria_pressed: chosen.is_none(),
                        onclick: move |_| source.set(None),
                        "Tudo"
                    }
                    for s in view.sources.clone() {
                        button {
                            key: "{s.id}",
                            aria_pressed: chosen.as_ref() == Some(&s.id),
                            onclick: move |_| source.set(Some(s.id.clone())),
                            {s.name.clone()}
                            small { if s.is_card { "cartão" } else { "conta" } }
                        }
                    }
                }
            }
            p { class: "note", {summary} }
            if let Some(at) = view.bank_updated_at {
                p { class: "note", {bank_date_text(at)} }
            }
            ul { class: "rows",
                for (i, e) in entries.into_iter().enumerate() {
                    li { key: "{row_key(e.expense.as_ref(), i)}",
                        span { class: "day", "{e.day}" }
                        div { class: "m",
                            b { {titled(Some(&e.description), e.note.as_deref())} }
                            p {
                                {e.category.clone()}
                                if chosen.is_none() && view.sources.len() > 1 {
                                    {view.sources.iter().find(|s| s.id == e.source).map(|s| format!(" · {}", s.name))}
                                }
                            }
                            if let Some(expense) = e.expense.clone() {
                                NoteEditor {
                                    services: services.clone(),
                                    limit,
                                    expense: expense.clone(),
                                    current: e.note.clone(),
                                }
                                CategoryPicker {
                                    services: services.clone(),
                                    limit,
                                    expense,
                                    rule_name: e.rule_name.clone(),
                                    has_own_category: e.has_own_category,
                                    current: e.category.clone(),
                                    names: names(),
                                }
                            }
                        }
                        if let Some(label) = mark_label(e.mark) {
                            span { class: if e.mark == StatementMark::Inflow { "tag ok" } else { "tag" }, {label} }
                        }
                        span { class: "v", {signed_amount(&e.amount)} }
                    }
                }
            }
        }
    }
}

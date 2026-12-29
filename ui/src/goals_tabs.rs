//! A tela Contas fixas, as sugestões de conta fixa e os empates do Início
//! (UI19–UI24, VS6). A lógica fica em `goals` e `upcoming`.

use app::{AppError, Clock, FixedBillInput, FixedBillView, GoalTieView, SuggestedFixedBillView};
use dioxus::prelude::*;

use crate::entries::{amount_field, parse_amount};
use crate::form_state::{
    ConfirmButton, FormMessage, FormState, INVALID_AMOUNT, keyword_of, text_of,
};
use crate::goals::{candidate_label, day_text, parse_day, suggestion_detail};
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::sync::error_message;
use crate::today::{money, month_name};
use crate::upcoming::{BillState, bill_summary, month_days, sorted_bills};
use crate::widgets::{Amount, Menu, reveal};

// ---------- Contas fixas ----------

#[derive(Clone, PartialEq)]
struct Bills {
    services: Services,
    limit: LimitSignal,
    form: FormState,
    list: Signal<Result<Vec<FixedBillView>, AppError>>,
    editing: Signal<Option<FixedBillView>>,
    suggestions: Signal<Result<Vec<SuggestedFixedBillView>, AppError>>,
    /// A sugestão que preenche o formulário de nova conta (UI24).
    prefill: Signal<Option<SuggestedFixedBillView>>,
    /// O formulário está à vista, para uma conta nova ou para a editada.
    open: Signal<bool>,
    /// Cresce a cada abertura: o formulário nasce de novo e rola até a vista.
    openings: Signal<u32>,
}

impl Bills {
    /// Abre o formulário: uma conta nova, a de uma sugestão ou a editada.
    fn show_form(&self, bill: Option<FixedBillView>, suggestion: Option<SuggestedFixedBillView>) {
        let (mut editing, mut prefill, mut open) = (self.editing, self.prefill, self.open);
        let mut openings = self.openings;
        openings.with_mut(|n| *n = n.wrapping_add(1));
        self.form.clear();
        editing.set(bill);
        prefill.set(suggestion);
        open.set(true);
    }

    fn close_form(&self) {
        let (mut editing, mut prefill, mut open) = (self.editing, self.prefill, self.open);
        editing.set(None);
        prefill.set(None);
        open.set(false);
    }

    /// Mostra o resultado e recarrega as listas e o valor do Início.
    fn changed(&self, result: Result<(), AppError>, ok: &'static str) {
        self.form.report(result, ok);
        let (mut list, mut suggestions) = (self.list, self.suggestions);
        list.set(self.services.app.fixed_bills());
        suggestions.set(self.services.app.fixed_bill_suggestions());
        spawn(refresh_limit(self.services.clone(), self.limit));
    }
}

#[component]
pub(crate) fn FixedBillsTab(services: Services, limit: LimitSignal) -> Element {
    let list = use_signal(|| services.app.fixed_bills());
    let suggestions = use_signal(|| services.app.fixed_bill_suggestions());
    let bills = Bills {
        services,
        limit,
        form: FormState::use_new(),
        list,
        editing: use_signal(|| None),
        suggestions,
        prefill: use_signal(|| None),
        open: use_signal(|| false),
        openings: use_signal(|| 0),
    };
    let items = match &*list.read() {
        Ok(items) => items.clone(),
        Err(e) => {
            return rsx! {
                div { class: "head", h1 { "Contas fixas" } }
                p { class: "bad-t", {error_message(*e)} }
            };
        }
    };
    let open = *bills.open.read();
    let start = {
        let bills = bills.clone();
        move |_| bills.show_form(None, None)
    };
    rsx! {
        div { class: "head",
            div {
                h1 { "Contas fixas" }
                p { "Contas que se repetem todo mês. Elas saem do limite até o pagamento aparecer no extrato." }
            }
            button { class: "pri", onclick: start, "Nova conta fixa" }
        }
        div { class: "grid eq",
            MonthStrip { today: bills.services.app.clock().today(), items: items.clone() }
            if open {
                {rsx! { FixedBillForm { key: "{bills.openings}", bills: bills.clone() } }}
            }
            section { class: "card c7 fit",
                h2 { "Cadastradas" }
                if !open {
                    FormMessage { form: bills.form }
                }
                if items.is_empty() {
                    p { class: "mut", "Nenhuma conta fixa cadastrada." }
                }
                ul { class: "rows",
                    for item in sorted_bills(items) {
                        FixedBillItem { key: "{item.id}", bills: bills.clone(), item }
                    }
                }
            }
            SuggestionsSection { bills: bills.clone() }
        }
    }
}

/// O que falta pagar e o mês em dias (VS6).
#[component]
fn MonthStrip(today: time::Date, items: Vec<FixedBillView>) -> Element {
    let summary = bill_summary(&items);
    let days = month_days(&items, today.month().length(today.year()));
    let month = month_name(&format!(
        "{:04}-{:02}",
        today.year(),
        u8::from(today.month())
    ));
    rsx! {
        section { class: "card c12 lead",
            div {
                p { class: "mut", "Ainda a pagar em {month}" }
                p { class: "num", Amount { text: summary.pending.clone() } }
                p { class: "mut", "de {summary.total} no mês" }
            }
            div {
                // A lista abaixo diz o mesmo em texto.
                div { class: "month", "aria-hidden": "true",
                    for d in days {
                        div {
                            key: "{d.day}",
                            class: "{d.state.map(BillState::class).unwrap_or_default()}",
                            class: if d.day == today.day() { "today" },
                            title: if !d.label.is_empty() { "{d.label}" },
                            i {}
                            {d.day.to_string()}
                        }
                    }
                }
                div { class: "legend",
                    for state in [BillState::Paid, BillState::Late, BillState::Due] {
                        span { key: "{state.label()}",
                            i { class: "sw {state.class()}" }
                            {state.label()}
                        }
                    }
                    span { "Hoje é dia {today.day()}" }
                }
            }
        }
    }
}

#[component]
fn FixedBillItem(bills: Bills, item: FixedBillView) -> Element {
    let state = BillState::of(&item);
    let form = bills.form;
    rsx! {
        li {
            span { class: "day", {item.due_day.to_string()} }
            span { class: "m", {item.description.clone()} }
            // Só a exceção ganha cor.
            span { class: if state == BillState::Late { "tag bad" } else { "plain" }, {state.label()} }
            span { class: "v", {money(&item.amount)} }
            Menu { name: item.description.clone(),
                button {
                    onclick: {
                        let bills = bills.clone();
                        let item = item.clone();
                        move |_| bills.show_form(Some(item.clone()), None)
                    },
                    "Editar"
                }
                ConfirmButton {
                    form,
                    id: item.id.clone(),
                    label: "Remover",
                    confirm_label: "Confirmar remoção",
                    on_confirm: {
                        let bills = bills.clone();
                        let id = item.id.clone();
                        move |_| {
                            // A conta removida não pode ser salva pelo formulário.
                            if bills.editing.peek().as_ref().is_some_and(|e| e.id == id) {
                                bills.close_form();
                            }
                            bills.changed(bills.services.app.remove_fixed_bill(&id), "Conta fixa removida.")
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn FixedBillForm(bills: Bills) -> Element {
    let form = bills.form;
    let (editing, prefill) = (bills.editing, bills.prefill);
    let save = {
        let bills = bills.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let Some(amount) = parse_amount(&text_of(&event, "amount")) else {
                form.say(INVALID_AMOUNT);
                return;
            };
            let Ok(Some(due_day)) = parse_day(&text_of(&event, "day")) else {
                form.say(error_message(AppError::InvalidFixedBill));
                return;
            };
            let description = text_of(&event, "description");
            let keyword = keyword_of(&event);
            let input = FixedBillInput {
                description: &description,
                amount,
                due_day,
                match_keyword: keyword.as_deref(),
            };
            let app = &bills.services.app;
            let current = editing.read().clone();
            let result = match current {
                Some(b) => app.update_fixed_bill(&b.id, input),
                None => {
                    let Some(id) = form.entry_id() else {
                        return;
                    };
                    app.register_fixed_bill(&id, input)
                }
            };
            if result.is_ok() {
                bills.close_form();
                form.saved();
            }
            bills.changed(result, "Conta fixa salva.");
        }
    };

    let current = editing.read().clone();
    let suggested = prefill.read().clone();
    let form_key = format!(
        "bill-{}-{}-{}",
        form.generation(),
        current.as_ref().map_or("new", |b| b.id.as_str()),
        suggested.as_ref().map_or("", |s| s.key.as_str())
    );
    let (description, amount, day, keyword) = match (&current, &suggested) {
        (Some(b), _) => (
            b.description.clone(),
            amount_field(&b.amount),
            b.due_day.to_string(),
            b.match_keyword.clone().unwrap_or_default(),
        ),
        (None, Some(s)) => (
            s.description.clone(),
            amount_field(&s.amount),
            s.day.to_string(),
            s.match_keyword.clone().unwrap_or_default(),
        ),
        (None, None) => Default::default(),
    };
    let cancel = {
        let bills = bills.clone();
        move |_| {
            form.clear();
            bills.close_form();
        }
    };
    rsx! {
        section { class: "card c12", onmounted: reveal,
            h2 { if current.is_some() { "Editar conta fixa" } else { "Nova conta fixa" } }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "{form_key}", onsubmit: save,
                    div { class: "two",
                        label { "Descrição"
                            input { name: "description", autocomplete: "off", maxlength: "200", initial_value: "{description}" }
                        }
                        label { "Valor"
                            input { name: "amount", inputmode: "decimal", autocomplete: "off", placeholder: "1.200,00", initial_value: "{amount}" }
                        }
                        label { "Dia de vencimento (1 a 31)"
                            input { name: "day", r#type: "number", min: "1", max: "31", initial_value: "{day}" }
                        }
                        label { "Palavra-chave na descrição do extrato (opcional)"
                            input { name: "keyword", autocomplete: "off", maxlength: "64", initial_value: "{keyword}" }
                        }
                    }
                    FormMessage { form }
                    div { class: "acts",
                        button { class: "pri", r#type: "submit", if current.is_some() { "Salvar alterações" } else { "Adicionar conta" } }
                        button { r#type: "button", onclick: cancel, "Cancelar" }
                    }
                }
            }}
        }
    }
}

// ---------- Sugestões (UI24) ----------

/// Só aparece quando há sugestões. "Cadastrar" só preenche o formulário: a
/// conta nasce no "Adicionar conta" (G6).
#[component]
fn SuggestionsSection(bills: Bills) -> Element {
    let items = match &*bills.suggestions.read() {
        Ok(items) if !items.is_empty() => items.clone(),
        Ok(_) => return rsx! {},
        Err(e) => {
            return rsx! {
                section { class: "card c5 fit", p { class: "bad-t", {error_message(*e)} } }
            };
        }
    };
    rsx! {
        section { class: "card c5 fit",
            h2 { "Sugestões" }
            p { class: "mut", "Saídas que se repetiram nos últimos meses. Confira antes de cadastrar." }
            ul { class: "rows",
                for s in items {
                    li { key: "{s.key}", class: "tall",
                        b { {s.description.clone()} }
                        p { class: "mut", {suggestion_detail(&s)} }
                        div { class: "acts",
                            button {
                                onclick: {
                                    let bills = bills.clone();
                                    let s = s.clone();
                                    move |_| bills.show_form(None, Some(s.clone()))
                                },
                                "Cadastrar"
                            }
                            button {
                                onclick: {
                                    let bills = bills.clone();
                                    let key = s.key.clone();
                                    move |_| {
                                        if bills.prefill.peek().as_ref().is_some_and(|p| p.key == key) {
                                            bills.close_form();
                                        }
                                        bills.changed(
                                            bills.services.app.dismiss_fixed_bill_suggestion(&key),
                                            "Sugestão descartada.",
                                        );
                                    }
                                },
                                "Não é conta fixa"
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------- Empates ----------

/// Um empate à espera da escolha, no Início (UI22).
#[component]
pub(crate) fn TieItem(
    services: Services,
    limit: LimitSignal,
    message: Signal<Option<&'static str>>,
    tie: GoalTieView,
) -> Element {
    let mut decided = move |services: &Services, result: Result<(), AppError>, ok: &'static str| {
        message.set(Some(match result {
            Ok(()) => ok,
            Err(e) => error_message(e),
        }));
        spawn(refresh_limit(services.clone(), limit));
    };
    rsx! {
        li { class: "tall",
            b { "{tie.description}, {money(&tie.amount)}" }
            p { class: "mut", "{day_text(&tie.date)}. Bateu com mais de uma conta ou caixinha." }
            div { class: "acts",
                for c in tie.candidates.clone() {
                    button {
                        key: "{c.id}",
                        onclick: {
                            let services = services.clone();
                            let tx = tie.transaction_id.clone();
                            let c = c.clone();
                            move |_| {
                                let result = services.app.resolve_goal_tie(&tx, c.kind, &c.id);
                                decided(&services, result, "Escolha registrada.");
                            }
                        },
                        {candidate_label(&c)}
                    }
                }
                button {
                    onclick: {
                        let services = services.clone();
                        let tx = tie.transaction_id.clone();
                        move |_| {
                            let result = services.app.dismiss_goal_tie(&tx);
                            decided(&services, result, "Transação deixada sem ligação.");
                        }
                    },
                    "Nenhuma destas"
                }
            }
        }
    }
}

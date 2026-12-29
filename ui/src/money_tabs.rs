//! As abas Dinheiro e Receitas (UI16). A lógica fica em `entries`.

use app::{AppError, CashExpenseOutcome, Clock, ExpectedIncomeView, SalaryDepositView};
use dioxus::prelude::*;

use crate::entries::{
    CASH_CATEGORIES, amount_field, cash_category, parse_amount, parse_date, salary_parts,
};
use crate::form_state::{
    ConfirmButton, FormMessage, FormState, INVALID_AMOUNT, keyword_of, text_of,
};
use crate::goals::day_text;
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::sync::error_message;
use crate::today::brl;
use crate::upcoming::{income_state, income_summary};
use crate::widgets::{Amount, Menu, Meter, reveal};

fn iso(date: time::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

// ---------- Dinheiro ----------

type WalletSignal = Signal<Result<String, AppError>>;

#[component]
pub(crate) fn CashTab(services: Services, limit: LimitSignal) -> Element {
    let wallet = use_signal(|| services.app.wallet());
    rsx! {
        div { class: "head", h1 { "Dinheiro" } }
        div { class: "grid eq",
            WalletForm { services: services.clone(), limit, wallet }
            CashExpenseForm { services, limit, wallet }
        }
    }
}

#[component]
fn CashExpenseForm(services: Services, limit: LimitSignal, wallet: WalletSignal) -> Element {
    let form = FormState::use_new();
    // O campo "Outra…" tem texto, e quantas vezes um botão já o limpou (VS9).
    let mut typed = use_signal(|| false);
    let mut cleared = use_signal(|| 0u32);
    let record = {
        let services = services.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let Some(id) = form.entry_id() else {
                return;
            };
            let Some(amount) = parse_amount(&text_of(&event, "amount")) else {
                form.say(INVALID_AMOUNT);
                return;
            };
            let Some(date) = parse_date(&text_of(&event, "date")) else {
                form.say("Data inválida.");
                return;
            };
            let description = text_of(&event, "description");
            let category = cash_category(&text_of(&event, "category"), &text_of(&event, "other"));
            let app = &services.app;
            match app.record_cash_expense(&id, date, amount, &description, &category) {
                Ok(outcome) => {
                    form.say(match outcome {
                        CashExpenseOutcome::Recorded => "Gasto registrado.",
                        CashExpenseOutcome::AlreadyRecorded => {
                            "Esse gasto já tinha sido registrado."
                        }
                    });
                    form.saved();
                    typed.set(false);
                    wallet.set(app.wallet());
                    spawn(refresh_limit(services.clone(), limit));
                }
                // Com erro, o formulário fica como está para ser corrigido.
                Err(e) => form.say(error_message(e)),
            }
        }
    };
    let today = iso(services.app.clock().today());
    let other_key = format!("{}-{}", form.generation(), cleared.read());
    rsx! {
        section { class: "card c7",
            h2 { "Gasto em dinheiro" }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "cash-{form.generation()}", onsubmit: record,
                    label { "Valor"
                        input { class: "large", name: "amount", inputmode: "decimal", autocomplete: "off", placeholder: "12,50" }
                    }
                    fieldset {
                        legend { "Categoria" }
                        div { class: if *typed.read() { "pick typed" } else { "pick" },
                            for (i, c) in CASH_CATEGORIES.into_iter().enumerate() {
                                label { key: "{c}",
                                    input {
                                        r#type: "radio",
                                        name: "category",
                                        value: "{c}",
                                        initial_checked: i == 0,
                                        // O clique vale também no botão já marcado.
                                        onclick: move |_| {
                                            if *typed.peek() {
                                                typed.set(false);
                                                cleared.with_mut(|n| *n = n.wrapping_add(1));
                                            }
                                        },
                                    }
                                    {c}
                                }
                            }
                            {rsx! {
                                input {
                                    key: "other-{other_key}",
                                    class: "other",
                                    name: "other",
                                    aria_label: "Outra categoria",
                                    placeholder: "Outra…",
                                    autocomplete: "off",
                                    maxlength: "200",
                                    oninput: move |e| typed.set(!e.value().trim().is_empty()),
                                }
                            }}
                        }
                    }
                    div { class: "two",
                        label { "Descrição"
                            input { name: "description", autocomplete: "off", maxlength: "200" }
                        }
                        label { "Data"
                            input { name: "date", r#type: "date", max: "{today}", initial_value: "{today}" }
                        }
                    }
                    FormMessage { form }
                    div {
                        button { class: "pri", r#type: "submit", "Registrar gasto" }
                    }
                }
            }}
        }
    }
}

#[component]
fn WalletForm(services: Services, limit: LimitSignal, mut wallet: WalletSignal) -> Element {
    let form = FormState::use_new();
    let set_wallet = {
        let services = services.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let Some(amount) = parse_amount(&text_of(&event, "wallet")) else {
                form.say(INVALID_AMOUNT);
                return;
            };
            let app = &services.app;
            match app.set_wallet(amount) {
                Ok(()) => {
                    form.say("Carteira atualizada.");
                    form.reset();
                    wallet.set(app.wallet());
                    spawn(refresh_limit(services.clone(), limit));
                }
                Err(e) => form.say(error_message(e)),
            }
        }
    };
    let shown = match &*wallet.read() {
        Ok(value) => rsx! {
            p { class: "num wallet", Amount { text: brl(value).unwrap_or_default() } }
        },
        Err(e) => rsx! { p { class: "bad-t", {error_message(*e)} } },
    };
    rsx! {
        section { class: "card c5 spread",
            div {
                p { class: "mut", "Na carteira agora" }
                {shown}
            }
            p { class: "mut", "Saques entram e gastos em dinheiro saem. Para acertar, conte as notas e informe quanto tem." }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "wallet-{form.generation()}", onsubmit: set_wallet,
                    label { "Tenho agora"
                        input { name: "wallet", inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
                    }
                    FormMessage { form }
                    div {
                        button { class: "pri", r#type: "submit", "Atualizar carteira" }
                    }
                }
            }}
        }
    }
}

// ---------- Receitas ----------

#[derive(Clone, PartialEq)]
struct Incomes {
    services: Services,
    limit: LimitSignal,
    form: FormState,
    list: Signal<Result<Vec<ExpectedIncomeView>, AppError>>,
    editing: Signal<Option<ExpectedIncomeView>>,
    /// O formulário está à vista, para uma receita nova ou para a editada.
    open: Signal<bool>,
    /// Cresce a cada abertura: o formulário nasce de novo e rola até a vista.
    openings: Signal<u32>,
}

impl Incomes {
    /// Abre o formulário: uma receita nova ou a editada.
    fn show_form(&self, income: Option<ExpectedIncomeView>) {
        let (mut editing, mut open, mut openings) = (self.editing, self.open, self.openings);
        self.form.clear();
        editing.set(income);
        open.set(true);
        openings.with_mut(|n| *n = n.wrapping_add(1));
    }

    /// Mostra o resultado e recarrega a lista e o valor do Início.
    fn changed(&self, result: Result<(), AppError>, ok: &'static str) {
        self.form.report(result, ok);
        self.reload();
    }

    fn reload(&self) {
        let mut list = self.list;
        list.set(self.services.app.expected_incomes());
        spawn(refresh_limit(self.services.clone(), self.limit));
    }
}

#[component]
pub(crate) fn IncomeTab(services: Services, limit: LimitSignal) -> Element {
    let list = use_signal(|| services.app.expected_incomes());
    let incomes = Incomes {
        services,
        limit,
        form: FormState::use_new(),
        list,
        editing: use_signal(|| None),
        open: use_signal(|| false),
        openings: use_signal(|| 0),
    };
    let items = match &*list.read() {
        Ok(items) => items.clone(),
        Err(e) => {
            return rsx! {
                div { class: "head", h1 { "Receitas esperadas" } }
                p { class: "bad-t", {error_message(*e)} }
            };
        }
    };
    let summary = income_summary(&items);
    let open = *incomes.open.read();
    let start = {
        let incomes = incomes.clone();
        move |_| incomes.show_form(None)
    };
    rsx! {
        div { class: "head",
            div {
                h1 { "Receitas esperadas" }
                p { "Cada uma conta no limite a partir do dia dela. Se atrasar, sai da conta até cair. Valem para todo mês até você removê-las." }
            }
            button { class: "pri", onclick: start, "Outra receita" }
        }
        div { class: "grid eq",
            section { class: "card c12 lead",
                div {
                    p { class: "mut", "A receber este mês" }
                    p { class: "num", Amount { text: summary.pending.clone() } }
                }
                div {
                    Meter { percent: summary.done_percent }
                    p { class: "after-meter",
                        "Já recebido "
                        b { {summary.done.clone()} }
                        span { class: "mut", " de {summary.total}" }
                    }
                }
            }
            if open {
                {rsx! { IncomeForm { key: "{incomes.openings}", incomes: incomes.clone() } }}
            }
            section { class: "card c7 fit",
                h2 { "Todo mês" }
                if !open {
                    FormMessage { form: incomes.form }
                }
                if items.is_empty() {
                    p { class: "mut", "Nenhuma receita cadastrada." }
                }
                ul { class: "rows",
                    for item in items {
                        IncomeItem { key: "{item.id}", incomes: incomes.clone(), item }
                    }
                }
            }
            SalaryForm { incomes: incomes.clone() }
        }
    }
}

/// O que a busca pelo nome achou, e quais partes ficam (SL1).
#[derive(Clone, PartialEq)]
struct SalarySearch {
    name: String,
    found: Vec<SalaryDepositView>,
    keep: Vec<bool>,
}

const SALARY_NOT_FOUND: &str = "Nenhum PIX com esse nome nos últimos 90 dias. Confira o nome como aparece no extrato, ou use \"Outra receita\".";

#[component]
fn SalaryForm(incomes: Incomes) -> Element {
    let form = FormState::use_new();
    let mut search = use_signal(|| None::<SalarySearch>);
    let find = {
        let app = incomes.services.app.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let name = text_of(&event, "company");
            match app.find_salary_deposits(&name) {
                Ok(found) if found.is_empty() => {
                    search.set(None);
                    form.say(SALARY_NOT_FOUND);
                }
                Ok(found) => {
                    form.clear();
                    let keep = vec![true; found.len()];
                    search.set(Some(SalarySearch { name, found, keep }));
                }
                Err(e) => {
                    search.set(None);
                    form.say(error_message(e));
                }
            }
        }
    };
    let confirm = {
        let incomes = incomes.clone();
        move |_| {
            let Some(current) = search.read().clone() else {
                return;
            };
            let Some(parts) = salary_parts(&current.found, &current.keep) else {
                form.say(error_message(AppError::InvalidIncome));
                return;
            };
            if parts.is_empty() {
                form.say("Marque pelo menos uma parte.");
                return;
            }
            let Some(id) = form.entry_id() else {
                return;
            };
            let result = incomes
                .services
                .app
                .register_salary(&id, &current.name, &parts);
            if result.is_ok() {
                search.set(None);
                form.saved();
            }
            form.report(result, "Salário cadastrado.");
            incomes.reload();
        }
    };
    let current = search.read().clone();
    let form_key = format!("salary-{}", form.generation());
    rsx! {
        section { class: "card c5 fit",
            h2 { "Salário" }
            p { class: "mut gap", "Digite o nome da empresa como aparece no PIX ou na TED. O app acha os depósitos e deduz o valor e o dia de cada parte." }
            {rsx! {
                form { key: "{form_key}", onsubmit: find,
                    label { "Nome da empresa"
                        input { name: "company", autocomplete: "off", maxlength: "64" }
                    }
                    div {
                        button { r#type: "submit", "Procurar" }
                    }
                }
            }}
            FormMessage { form }
            if let Some(current) = current {
                p { class: "found", "Encontrei estes depósitos. Desmarque o que não for salário, como um 13º ou um bônus." }
                for (i, deposit) in current.found.iter().enumerate() {
                    label { key: "{deposit.date}-{i}", class: "check",
                        input {
                            r#type: "checkbox",
                            checked: current.keep.get(i).copied().unwrap_or(false),
                            onchange: move |event: FormEvent| {
                                if let Some(s) = search.write().as_mut()
                                    && let Some(keep) = s.keep.get_mut(i)
                                {
                                    *keep = event.checked();
                                }
                            },
                        }
                        "{brl(&deposit.amount).unwrap_or_default()} · dia {deposit.day} ({day_text(&deposit.date)})"
                    }
                }
                div { class: "acts",
                    button { class: "pri", onclick: confirm, "Cadastrar salário" }
                    button { onclick: move |_| search.set(None), "Cancelar" }
                }
            }
        }
    }
}

#[component]
fn IncomeItem(incomes: Incomes, item: ExpectedIncomeView) -> Element {
    let form = incomes.form;
    let (mut editing, mut open) = (incomes.editing, incomes.open);
    rsx! {
        li {
            span { class: "day", {item.day.to_string()} }
            span { class: "m",
                {item.description.clone()}
                p { class: if item.overdue { "bad-t" } else { "" }, {income_state(&item)} }
            }
            if !item.received {
                button {
                    onclick: {
                        let incomes = incomes.clone();
                        let id = item.id.clone();
                        move |_| incomes.changed(incomes.services.app.mark_expected_income_received(&id), "Receita marcada como recebida.")
                    },
                    "Marcar como recebida"
                }
            }
            span { class: "v", {brl(&item.amount).unwrap_or_default()} }
            Menu { name: item.description.clone(),
                button {
                    onclick: {
                        let incomes = incomes.clone();
                        let item = item.clone();
                        move |_| incomes.show_form(Some(item.clone()))
                    },
                    "Editar"
                }
                ConfirmButton {
                    form,
                    id: item.id.clone(),
                    label: "Remover",
                    confirm_label: "Confirmar remoção",
                    on_confirm: {
                        let incomes = incomes.clone();
                        let id = item.id.clone();
                        move |_| {
                            // A receita removida não pode voltar pelo formulário.
                            if editing.peek().as_ref().is_some_and(|e| e.id == id) {
                                editing.set(None);
                                open.set(false);
                            }
                            incomes.changed(incomes.services.app.remove_expected_income(&id), "Receita removida.")
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn IncomeForm(incomes: Incomes) -> Element {
    let form = incomes.form;
    let (mut editing, mut open) = (incomes.editing, incomes.open);
    let save = {
        let incomes = incomes.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let current = editing.read().clone();
            let id = match current {
                Some(income) => income.id,
                None => {
                    let Some(id) = form.entry_id() else {
                        return;
                    };
                    id
                }
            };
            let Some(amount) = parse_amount(&text_of(&event, "amount")) else {
                form.say(INVALID_AMOUNT);
                return;
            };
            let Ok(day) = text_of(&event, "day").trim().parse::<u8>() else {
                form.say(error_message(AppError::InvalidIncome));
                return;
            };
            let description = text_of(&event, "description");
            let keyword = keyword_of(&event);
            let result = incomes.services.app.register_expected_income(
                &id,
                &description,
                amount,
                day,
                keyword.as_deref(),
            );
            if result.is_ok() {
                editing.set(None);
                open.set(false);
                form.saved();
            }
            incomes.changed(result, "Receita salva.");
        }
    };

    let current = editing.read().clone();
    let form_key = format!(
        "income-{}-{}",
        form.generation(),
        current.as_ref().map_or("new", |i| i.id.as_str())
    );
    rsx! {
        section { class: "card c12", onmounted: reveal,
            h2 { if current.is_some() { "Editar receita" } else { "Nova receita" } }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "{form_key}", onsubmit: save,
                    div { class: "two",
                        label { "Descrição"
                            input { name: "description", autocomplete: "off", maxlength: "200", initial_value: "{current.as_ref().map(|i| i.description.clone()).unwrap_or_default()}" }
                        }
                        label { "Valor"
                            input { name: "amount", inputmode: "decimal", autocomplete: "off", placeholder: "5.000,00", initial_value: "{current.as_ref().map(|i| amount_field(&i.amount)).unwrap_or_default()}" }
                        }
                        label { "Dia previsto (1 a 31)"
                            input { name: "day", r#type: "number", min: "1", max: "31", initial_value: "{current.as_ref().map(|i| i.day.to_string()).unwrap_or_default()}" }
                        }
                        label { "Palavra-chave na descrição ou no nome de quem pagou (opcional)"
                            input { name: "keyword", autocomplete: "off", maxlength: "64", initial_value: "{current.as_ref().and_then(|i| i.match_keyword.clone()).unwrap_or_default()}" }
                        }
                    }
                    FormMessage { form }
                    div { class: "acts",
                        button { class: "pri", r#type: "submit", if current.is_some() { "Salvar alterações" } else { "Adicionar receita" } }
                        button {
                            r#type: "button",
                            onclick: move |_| {
                                form.clear();
                                editing.set(None);
                                open.set(false);
                            },
                            "Cancelar"
                        }
                    }
                }
            }}
        }
    }
}

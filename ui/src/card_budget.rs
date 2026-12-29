//! Quanto gastar no cartão por mês e o simulador de compra (OC5).

use app::{
    AppError, BudgetCardView, CardBudgetView, MAX_PURCHASE_INSTALLMENTS, OffCardExpenseView,
    SimulatedInstallmentView,
};
use dioxus::prelude::*;
use rust_decimal::Decimal;

use crate::cards::day_month;
use crate::chart::number;
use crate::entries::parse_amount;
use crate::form_state::text_of;
use crate::home::{LimitSignal, Services, refresh_limit};
use crate::note::titled;
use crate::sync::error_message;
use crate::today::{capitalized, money, month_name};

/// "Janeiro de 2027".
pub(crate) fn month_and_year(month: &str) -> String {
    let year = month.get(..4).unwrap_or_default();
    format!("{} de {year}", capitalized(&month_name(month)))
}

fn signed(amount: &str) -> String {
    match amount.strip_prefix('-') {
        Some(value) => format!("− {}", money(value)),
        None => money(amount),
    }
}

/// "cabem R$ 10,00", com o verbo dado, e se a fatura passou do orçamento.
pub fn room_text(verb: &str, room: &str) -> (String, bool) {
    let room = number(room);
    if room < Decimal::ZERO {
        (
            format!("passa {}", money(&format!("{:.2}", room.abs()))),
            true,
        )
    } else {
        (format!("{verb} {}", money(&format!("{room:.2}"))), false)
    }
}

/// De onde saiu a média do que é gasto fora do cartão (OC2).
pub fn off_card_note(days: u32) -> String {
    match days {
        0 => "Ainda não há gastos de meses anteriores: o que você gasta fora do cartão não foi descontado, e o valor está alto.".to_owned(),
        1 => "O gasto fora do cartão é uma média de 1 dia, sem as contas fixas.".to_owned(),
        _ => format!("O gasto fora do cartão é a média de {days} dias dos meses anteriores, sem as contas fixas."),
    }
}

/// O dia do gasto e o peso dele na média (OF2).
pub fn expense_note(e: &OffCardExpenseView) -> String {
    let day = day_month(e.date);
    if e.is_one_off {
        format!("{day}, fora da média")
    } else {
        format!("{day}, pesa {} por mês", money(&e.per_month))
    }
}

/// De 1 a 48. Vazio é à vista.
pub fn parse_installments(text: &str) -> Option<u8> {
    let text = text.trim();
    if text.is_empty() {
        return Some(1);
    }
    text.parse()
        .ok()
        .filter(|n| (1..=MAX_PURCHASE_INSTALLMENTS).contains(n))
}

/// Se a compra cabe, numa frase, e se ela é um alerta.
pub fn simulation_message(bills: &[SimulatedInstallmentView]) -> (String, bool) {
    let over: Vec<&SimulatedInstallmentView> = bills
        .iter()
        .filter(|b| number(&b.room) < Decimal::ZERO)
        .collect();
    match over.as_slice() {
        [] => ("Cabe em todas as faturas.".to_owned(), false),
        [one] => (
            format!("Passa do que cabe na fatura de {}.", month_name(&one.month)),
            true,
        ),
        [first, ..] => (
            format!(
                "Passa do que cabe em {} faturas. A primeira é a de {}.",
                over.len(),
                month_name(&first.month)
            ),
            true,
        ),
    }
}

/// A conta do que cabe por fatura, recolhida (CD3).
#[component]
pub(crate) fn BudgetDetails(
    services: Services,
    limit: LimitSignal,
    view: CardBudgetView,
) -> Element {
    let is_short = number(&view.per_bill) <= Decimal::ZERO;
    rsx! {
        details { class: "kind", open: is_short,
            summary { "Como o valor por fatura é calculado" }
            div {
            ul { class: "rows",
                li {
                    span { class: "m", "Receitas do mês" }
                    span { class: "v", {money(&view.income)} }
                }
                li {
                    span { class: "m", "Contas fixas" }
                    span { class: "v", "− {money(&view.fixed_bills)}" }
                }
                li {
                    span { class: "m", "Aportes nas caixinhas" }
                    span { class: "v", "− {money(&view.goal_contributions)}" }
                }
                li {
                    span { class: "m", "Gasto médio fora do cartão" }
                    span { class: "v", "− {money(&view.off_card)}" }
                }
                li {
                    b { class: "m", "Cabe em cada fatura" }
                    b { class: if is_short { "v bad-t" } else { "v" }, {signed(&view.per_bill)} }
                }
            }
            p { class: "note", {off_card_note(view.off_card_days)} }
            if view.has_card_without_dates {
                p { class: "note", "Um cartão sem as datas da fatura ficou de fora." }
            }
            if !view.off_card_expenses.is_empty() {
                h2 { class: "gap-top", "Maiores gastos fora do cartão" }
                p { class: "mut", "Marque os que não vão se repetir, para saírem da média. Eles continuam no extrato, nas categorias e no limite do dia." }
                ul { class: "rows",
                    for expense in view.off_card_expenses {
                        ExpenseRow { key: "{expense.transaction_id}", services: services.clone(), limit, expense }
                    }
                }
            }
        }
        }
    }
}

#[component]
fn ExpenseRow(services: Services, limit: LimitSignal, expense: OffCardExpenseView) -> Element {
    let mut error = use_signal(|| None::<&'static str>);
    let mut is_saving = use_signal(|| false);
    let (id, is_one_off) = (expense.transaction_id.clone(), expense.is_one_off);
    let toggle = move |_| {
        let (services, id) = (services.clone(), id.clone());
        is_saving.set(true);
        spawn(async move {
            let app = services.app.clone();
            let result =
                tokio::task::spawn_blocking(move || app.mark_one_off_expense(&id, !is_one_off))
                    .await
                    .unwrap_or(Err(AppError::StorageUnavailable));
            is_saving.set(false);
            error.set(result.err().map(error_message));
            refresh_limit(services, limit).await;
        });
    };
    rsx! {
        li {
            span { class: "m",
                {titled(Some(&expense.description), expense.note.as_deref())}
                p { {expense_note(&expense)} }
                button { class: "link change", r#type: "button", disabled: is_saving(), onclick: toggle,
                    if is_one_off { "Voltar para a média" } else { "Não se repete" }
                }
                if let Some(error) = error() {
                    p { class: "bad-t", role: "status", {error} }
                }
            }
            span { class: "v", {money(&expense.amount)} }
        }
    }
}

#[component]
fn BillRow(month: String, note: String, verb: &'static str, room: String) -> Element {
    let (text, is_over) = room_text(verb, &room);
    rsx! {
        li {
            span { class: "m",
                {month_and_year(&month)}
                p { {note} }
            }
            span { class: if is_over { "v bad-t" } else { "v" }, {text} }
        }
    }
}

#[component]
pub(crate) fn Simulator(
    services: Services,
    limit: LimitSignal,
    cards: Vec<BudgetCardView>,
) -> Element {
    // O que foi pedido, e não o resultado: uma sincronização refaz a conta.
    let mut asked = use_signal(|| None::<(String, Decimal, u8)>);
    let mut is_invalid = use_signal(|| false);
    let app = services.app.clone();
    let result = use_memo(move || {
        let _ = limit.read();
        asked
            .read()
            .as_ref()
            .map(|(card, amount, n)| app.simulate_card_purchase(card, *amount, *n))
    });
    let only_card = match cards.as_slice() {
        [one] => Some(one.id.clone()),
        _ => None,
    };
    let simulate = move |event: FormEvent| {
        event.prevent_default();
        let amount = parse_amount(&text_of(&event, "amount"));
        let installments = parse_installments(&text_of(&event, "installments"));
        let card = only_card.clone().unwrap_or_else(|| text_of(&event, "card"));
        let request = amount.zip(installments).map(|(a, n)| (card, a, n));
        is_invalid.set(request.is_none());
        asked.set(request);
    };
    rsx! {
        p { class: "mut gap", "Se você comprar hoje, sem juros. Nada é gravado." }
        form { onsubmit: simulate,
            if cards.len() > 1 {
                label { "Cartão"
                    select { name: "card",
                        for c in cards {
                            option { key: "{c.id}", value: "{c.id}", {c.name.clone()} }
                        }
                    }
                }
            }
            div { class: "two",
                label { "Valor total"
                    input { name: "amount", inputmode: "decimal", autocomplete: "off", maxlength: "20", placeholder: "1.200,00" }
                }
                label { "Parcelas"
                    input { name: "installments", inputmode: "numeric", autocomplete: "off", maxlength: "2", placeholder: "1" }
                }
            }
            div { button { class: "pri", r#type: "submit", "Simular" } }
        }
        if is_invalid() {
            p { class: "bad-t", role: "status", {error_message(AppError::InvalidPurchase)} }
        }
        match &*result.read() {
            Some(Ok(bills)) => rsx! { Simulation { bills: bills.clone() } },
            Some(Err(e)) => rsx! { p { class: "bad-t", role: "status", {error_message(*e)} } },
            None => rsx! {},
        }
    }
}

#[component]
fn Simulation(bills: Vec<SimulatedInstallmentView>) -> Element {
    let (text, is_over) = simulation_message(&bills);
    rsx! {
        p { class: if is_over { "bad-t gap-top" } else { "gap-top" }, role: "status", {text} }
        ul { class: "rows",
            for bill in bills {
                BillRow { key: "{bill.month}", month: bill.month.clone(), note: format!("Parcela de {}", money(&bill.amount)), verb: "sobram", room: bill.room.clone() }
            }
        }
    }
}

//! A aba Cartão (BC6): as datas da fatura e quanto há em cada uma.

use app::{AppError, CardView, Clock, InstallmentView, OpenBillView};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::Date;

use crate::bill_ceiling::{CeilingBar, CeilingForm, use_ceilings};
use crate::card_budget::{BudgetDetails, Simulator};
use crate::chart::number;
use crate::form_state::{FormMessage, FormState, text_of};
use crate::goals::parse_day;
use crate::home::{LimitSignal, Services, Tab, TabSignal, refresh_limit};
use crate::installment_chart::InstallmentChart;
use crate::later_bills::LaterBills;
use crate::sync::error_message;
use crate::today::{money, month_name};
use crate::widgets::Amount;

/// Os dois dias digitados, ou `None` se falta algum ou não é de 1 a 31.
pub fn billing_days(closing: &str, due: &str) -> Option<(u8, u8)> {
    Some((parse_day(closing).ok()??, parse_day(due).ok()??))
}

/// "4 de janeiro": "04/01" pode ser lido como 1º de abril (CD4).
pub fn day_month(date: Date) -> String {
    format!(
        "{} de {}",
        day_of_month(date),
        month_name(&date.to_string())
    )
}

pub(crate) fn day_of_month(date: Date) -> String {
    match date.day() {
        1 => "1º".to_owned(),
        n => n.to_string(),
    }
}

/// Quanto falta para a fatura fechar. As compras do dia do fechamento já são
/// da seguinte (BC3).
pub fn days_left(today: Date, closing: Date) -> String {
    match closing
        .to_julian_day()
        .saturating_sub(today.to_julian_day())
    {
        ..=1 => "Hoje é o último dia".to_owned(),
        days => format!("Faltam {days} dias, com hoje"),
    }
}

/// Quando a parcela entrou ou entra na fatura (BC12).
pub fn installment_note(date: Date, charged: bool) -> String {
    let day = day_month(date);
    if charged {
        format!("Lançada em {day}")
    } else {
        format!("Entra em {day}")
    }
}

fn is_zero(text: &str) -> bool {
    number(text) == Decimal::ZERO
}

type CardsSignal = Signal<Result<Vec<CardView>, AppError>>;

#[component]
pub(crate) fn CardTab(services: Services, limit: LimitSignal, tab: TabSignal) -> Element {
    let mut cards: CardsSignal = use_signal(|| services.app.cards());
    let app = services.app.clone();
    // Uma sincronização muda o limite e também as faturas.
    use_effect(move || {
        let _ = limit.read();
        cards.set(app.cards());
    });
    let app = services.app.clone();
    let budget = use_memo(move || {
        // As datas de um cartão também mudam o orçamento.
        let _ = (limit.read(), cards.read());
        app.card_budget()
    });
    let list = match &*cards.read() {
        Ok(list) => list.clone(),
        Err(e) => {
            return rsx! {
                div { class: "head", h1 { "Cartão" } }
                p { class: "bad-t", {error_message(*e)} }
            };
        }
    };
    let budget = match &*budget.read() {
        Ok(view) => view.clone(),
        Err(e) => return rsx! { p { class: "bad-t", {error_message(*e)} } },
    };
    let has_dates = list.iter().any(|c| c.bills.is_some());
    rsx! {
        div { class: "head",
            div {
                h1 { "Cartão" }
                p { "A fatura aberta, quanto ainda dá para comprar e o que já está nas próximas." }
            }
        }
        if list.is_empty() {
            section { class: "card c12",
                p { class: "mut", "Nenhum cartão importado ainda. Configure o acesso ao Meu Pluggy e atualize." }
                div { class: "acts",
                    button { class: "pri", onclick: move |_| tab.set(Tab::Settings), "Abrir configurações" }
                }
            }
        }
        div { class: "grid",
            for card in list.clone() {
                OpenBill { key: "{card.id}", services: services.clone(), limit, cards, card }
            }
            if has_dates {
                LaterBills { cards: list.clone(), budget: budget.clone() }
            }
            if has_dates {
                section { class: "card c12",
                    if let Some(view) = budget {
                        BudgetDetails { services: services.clone(), limit, view: view.clone() }
                        details { class: "kind",
                            summary { "Simular uma compra" }
                            div { Simulator { services: services.clone(), limit, cards: view.cards } }
                        }
                    }
                    for card in list {
                        if let Some(schedule) = card.schedule {
                            details { key: "{card.id}", class: "kind",
                                summary { "Gráfico das parcelas, {card.name}" }
                                InstallmentChart { schedule }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A fatura aberta de um cartão, com o que ela tem e os ajustes recolhidos.
#[component]
fn OpenBill(services: Services, limit: LimitSignal, cards: CardsSignal, card: CardView) -> Element {
    let changed = use_signal(|| 0u32);
    let ceilings = use_ceilings(&services, limit, changed);
    let ceiling = match &*ceilings.read() {
        Ok(list) => list.iter().find(|c| c.card_id == card.id).cloned(),
        Err(e) => return rsx! { p { class: "c12 bad-t", {error_message(*e)} } },
    };
    let Some(bills) = card.bills.clone() else {
        return rsx! {
            section { class: "card c12",
                h2 { {card.name.clone()} }
                p { class: "mut", "Falta pagar" }
                p { class: "num", Amount { text: money(&card.owed) } }
                p { class: "mut gap", "Informe o fechamento e o vencimento para ver cada fatura separada." }
                DatesForm { services, limit, cards, card }
            }
        };
    };
    let open = bills.open;
    let left = days_left(services.app.clock().today(), open.closing);
    rsx! {
        section { class: "card c12",
            h2 { "{card.name}, fatura de {month_name(&open.due.to_string())}" }
            p { class: "mut gap", "Fecha em {day_month(open.closing)} e vence em {day_month(open.due)}. {left}." }
            div { class: "lead",
                div {
                    p { class: "mut", "Falta pagar" }
                    p { class: "num", Amount { text: money(&open.owed) } }
                }
                if let Some(ceiling) = ceiling.clone() {
                    CeilingBar { ceiling }
                }
            }
            if let Some(closed) = bills.closed {
                p { class: "gap", "A fatura de {month_name(&closed.due.to_string())} já fechou: faltam pagar " b { {money(&closed.owed)} } ", até {day_month(closed.due)}." }
            }
            details { class: "kind",
                summary { "O que há nesta fatura" }
                div { OpenBillContents { open } }
            }
            details { class: "kind",
                summary { "Datas e teto" }
                div { class: "settings",
                    DatesForm { services: services.clone(), limit, cards, card }
                    if let Some(ceiling) = ceiling {
                        CeilingForm { services, ceiling, changed }
                    }
                }
            }
        }
    }
}

#[component]
fn OpenBillContents(open: OpenBillView) -> Element {
    rsx! {
        ul { class: "rows",
            li {
                span { class: "m", "Compras desde o último fechamento" }
                span { class: "v", {money(&open.purchases)} }
            }
            if !is_zero(&open.paid_ahead) {
                li {
                    span { class: "m", "Já pago antes de fechar, ou estornado" }
                    span { class: "v", "− {money(&open.paid_ahead)}" }
                }
            }
            if !is_zero(&open.carried_over) {
                li {
                    span { class: "m", "De antes do último fechamento" }
                    span { class: "v", {money(&open.carried_over)} }
                }
            }
            if !is_zero(&open.coming) {
                li {
                    span { class: "m", "Parcelas que ainda entram nesta fatura" }
                    span { class: "v", {money(&open.coming)} }
                }
            }
        }
        if !open.installments.is_empty() {
            p { class: "mut", "Parcelas nesta fatura" }
            Installments { items: open.installments }
        }
    }
}

#[component]
fn Installments(items: Vec<InstallmentView>) -> Element {
    rsx! {
        ul { class: "rows",
            for (i, item) in items.into_iter().enumerate() {
                li { key: "{i}",
                    span { class: "m",
                        {item.description.clone()}
                        p { {installment_note(item.date, item.charged)} }
                    }
                    span { class: "v", {money(&item.amount)} }
                }
            }
        }
    }
}

#[component]
fn DatesForm(
    services: Services,
    limit: LimitSignal,
    cards: CardsSignal,
    card: CardView,
) -> Element {
    let form = FormState::use_new();
    let mut cards = cards;
    let id = card.id.clone();
    let save = move |event: FormEvent| {
        event.prevent_default();
        let days = billing_days(&text_of(&event, "closing"), &text_of(&event, "due"));
        let result = match days {
            Some((closing, due)) => services.app.set_billing_cycle(&id, closing, due),
            None => Err(AppError::InvalidBillingCycle),
        };
        if result.is_ok() {
            cards.set(services.app.cards());
            form.reset();
            spawn(refresh_limit(services.clone(), limit));
        }
        form.show(result, "Datas salvas.");
    };
    let (closing, due) = card.days.map_or_else(Default::default, |(closing, due)| {
        (closing.to_string(), due.to_string())
    });
    rsx! {
        section {
            h2 { "Datas da fatura" }
            p { class: "mut gap", "O banco não informa o fechamento ao app. Ele está na fatura ou no app do banco." }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "dates-{form.generation()}", onsubmit: save,
                    div { class: "two",
                        label { "Fecha no dia"
                            input { name: "closing", inputmode: "numeric", autocomplete: "off", maxlength: "2", initial_value: "{closing}" }
                        }
                        label { "Vence no dia"
                            input { name: "due", inputmode: "numeric", autocomplete: "off", maxlength: "2", initial_value: "{due}" }
                        }
                    }
                    p { class: "mut", "Uma compra feita no dia do fechamento já entra na fatura seguinte." }
                    FormMessage { form }
                    div {
                        button { class: "pri", r#type: "submit", "Salvar datas" }
                    }
                }
            }}
        }
    }
}

//! Os investimentos ligados às caixinhas (NB5) e as perguntas de aplicação e
//! resgate no Início (CX11). A lógica fica em `bank_boxes`.

use app::{AppError, GroupMovementPart, GroupMovementView, SavingsBoxView, SavingsGroupView};
use dioxus::prelude::*;

use crate::bank_boxes::{check_parts, movement_label, parse_part};
use crate::form_state::{ConfirmButton, FormState, text_of};
use crate::goals::day_text;
use crate::home::{LimitSignal, Services, Tab, TabSignal, refresh_limit};
use crate::sync::error_message;
use crate::today::money;

const OUTSIDE: &str = "outside";

/// As caixinhas abertas que podem receber o dinheiro do grupo: as que já o
/// seguem e as que não seguem nenhum.
pub(crate) fn assignable(boxes: &[SavingsBoxView], group_id: &str) -> Vec<(String, String)> {
    boxes
        .iter()
        .filter(|b| b.bank_group.as_deref().is_none_or(|g| g == group_id))
        .map(|b| (b.id.clone(), b.name.clone()))
        .collect()
}

// ---------- Caixinhas: os investimentos ligados ----------

/// Um investimento ligado, para conferir com o app do banco, e o "Desligar
/// do banco" (UG5, NB5).
#[component]
pub(crate) fn LinkedInvestment(
    services: Services,
    form: FormState,
    group: SavingsGroupView,
    tab: TabSignal,
    on_change: EventHandler<()>,
) -> Element {
    let mut tab = tab;
    rsx! {
        li {
            span { class: "m",
                "{group.name}, ligado às caixinhas"
                p { "Total no banco {money(&group.total)}, com {money(&group.outside)} fora das caixinhas." }
                if !group.pending.is_empty() {
                    p {
                        "{group.pending.len()} movimento(s) esperando a caixinha no "
                        button { class: "link", onclick: move |_| tab.set(Tab::Start), "Início" }
                        "."
                    }
                }
                if form.asked(&group.id) {
                    p { class: "bad-t", "As caixinhas voltam a ser manuais, com o valor de hoje, e os movimentos sem caixinha deste investimento se perdem." }
                }
            }
            ConfirmButton {
                form,
                id: group.id.clone(),
                label: "Desligar do banco",
                confirm_label: "Confirmar: desligar do banco",
                on_confirm: {
                    let id = group.id.clone();
                    move |_| {
                        let result = services.app.remove_savings_group(&id);
                        form.report(result, "Desligado do banco. As caixinhas voltaram a ser manuais.");
                        on_change.call(());
                    }
                },
            }
        }
    }
}

// ---------- Início: de qual caixinha? ----------

/// Um movimento do banco sem caixinha, no Início (CX11).
#[component]
pub(crate) fn MovementItem(
    services: Services,
    limit: LimitSignal,
    message: Signal<Option<&'static str>>,
    group_id: String,
    movement: GroupMovementView,
    choices: Vec<(String, String)>,
) -> Element {
    let mut splitting = use_signal(|| false);
    let mut decided = move |services: &Services, result: Result<(), AppError>, ok: &'static str| {
        message.set(Some(match result {
            Ok(()) => ok,
            Err(e) => error_message(e),
        }));
        spawn(refresh_limit(services.clone(), limit));
    };
    let number = movement.number;
    let split = {
        let services = services.clone();
        let group_id = group_id.clone();
        let choices = choices.clone();
        let amount = movement.amount.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let mut targets: Vec<Option<String>> = Vec::new();
            let mut values = Vec::new();
            let fields = choices
                .iter()
                .map(|(id, _)| (Some(id.clone()), format!("part-{id}")))
                .chain(std::iter::once((None, OUTSIDE.to_owned())));
            for (target, field) in fields {
                match parse_part(&text_of(&event, &field)) {
                    Ok(Some(v)) => {
                        targets.push(target);
                        values.push(v);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        message.set(Some(e.message()));
                        return;
                    }
                }
            }
            if let Err(e) = check_parts(&amount, &values) {
                message.set(Some(e.message()));
                return;
            }
            let parts: Vec<GroupMovementPart<'_>> = targets
                .iter()
                .zip(&values)
                .map(|(t, v)| GroupMovementPart {
                    savings_box_id: t.as_deref(),
                    amount: *v,
                })
                .collect();
            let result = services.app.split_group_movement(&group_id, number, &parts);
            if result.is_ok() {
                splitting.set(false);
            }
            decided(&services, result, "Movimento dividido.");
        }
    };
    rsx! {
        li { class: "tall",
            b { {movement_label(&movement)} }
            p { class: "mut", "{day_text(&movement.date)}. O banco não diz de qual caixinha é." }
            div { class: "acts",
                for (id, name) in choices.clone() {
                    button {
                        key: "{id}",
                        onclick: {
                            let services = services.clone();
                            let group_id = group_id.clone();
                            move |_| {
                                let result = services.app.assign_group_movement(&group_id, number, Some(&id));
                                decided(&services, result, "Caixinha escolhida.");
                            }
                        },
                        {name}
                    }
                }
                button {
                    onclick: {
                        let services = services.clone();
                        let group_id = group_id.clone();
                        move |_| {
                            let result = services.app.assign_group_movement(&group_id, number, None);
                            decided(&services, result, "Deixado fora das caixinhas.");
                        }
                    },
                    "Fora das caixinhas"
                }
                button { onclick: move |_| splitting.toggle(), "Dividir" }
            }
            if *splitting.read() {
                form { class: "panel", onsubmit: split,
                    div { class: "two",
                        for (id, name) in choices.clone() {
                            label { key: "{id}", "{name}"
                                input { name: "part-{id}", inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
                            }
                        }
                        label { "Fora das caixinhas"
                            input { name: OUTSIDE, inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
                        }
                    }
                    div { class: "acts",
                        button { class: "pri", r#type: "submit", "Dividir {money(&movement.amount)}" }
                        button { r#type: "button", onclick: move |_| splitting.set(false), "Cancelar" }
                    }
                }
            }
        }
    }
}

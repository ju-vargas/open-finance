//! O teto da fatura (BC16): o resumo no Início e o bloco da aba Cartão.

use app::{AppError, BillCeilingView, CeilingStatus, Clock};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::Date;

use crate::cards::day_month;
use crate::chart::{number, share};
use crate::entries::parse_amount;
use crate::form_state::{FormMessage, FormState, text_of};
use crate::home::{LimitSignal, Services, Tab, TabSignal};
use crate::sync::error_message;
use crate::today::money;
use crate::widgets::Meter;

/// O que fazer com o teto, numa frase, e se ela é um alerta.
pub fn ceiling_message(c: &BillCeilingView) -> (String, bool) {
    let left = number(&c.left);
    let last = c.closing.previous_day().map(day_month).unwrap_or_default();
    if left == Decimal::ZERO {
        let closing = day_month(c.closing);
        return (
            format!("O teto já foi todo usado. A fatura fecha em {closing}."),
            true,
        );
    }
    match c.status {
        CeilingStatus::Exceeded => (
            format!(
                "Você passou {} do teto.",
                money(&format!("{:.2}", left.abs()))
            ),
            true,
        ),
        CeilingStatus::AheadOfPace => (
            format!(
                "Acima do ritmo: até hoje, o teto previa {}. Para não passar dele, gaste até {} por dia no cartão até {last}.",
                money(&c.expected),
                money(&c.left_per_day)
            ),
            true,
        ),
        CeilingStatus::Within => (
            format!(
                "No ritmo: ainda cabem {}, ou {} por dia até {last}.",
                money(&c.left),
                money(&c.left_per_day)
            ),
            false,
        ),
    }
}

pub(crate) type CeilingsSignal = Memo<Result<Vec<BillCeilingView>, AppError>>;

/// Relidos sempre que o valor do dia é recalculado.
pub(crate) fn use_ceilings(
    services: &Services,
    limit: LimitSignal,
    changed: Signal<u32>,
) -> CeilingsSignal {
    let app = services.app.clone();
    use_memo(move || {
        let _ = (limit.read(), changed());
        app.bill_ceilings()
    })
}

#[component]
pub(crate) fn CeilingBar(ceiling: BillCeilingView) -> Element {
    let (text, warns) = ceiling_message(&ceiling);
    let percent = if number(&ceiling.amount) == Decimal::ZERO {
        Decimal::ONE_HUNDRED
    } else {
        share(number(&ceiling.committed), number(&ceiling.amount))
    };
    rsx! {
        div { class: "ceiling",
            div { class: "top-row",
                span { "Na fatura " b { {money(&ceiling.committed)} } }
                span { "Teto " b { {money(&ceiling.amount)} } }
            }
            Meter { percent, bad: warns }
            p { class: if warns { "bad-t" } else { "mut" }, {text} }
        }
    }
}

/// O resumo no Início. Sem cartão com datas, não aparece.
#[component]
pub(crate) fn CeilingSummary(services: Services, limit: LimitSignal, tab: TabSignal) -> Element {
    let changed = use_signal(|| 0);
    let ceilings = use_ceilings(&services, limit, changed);
    let list = match &*ceilings.read() {
        Ok(list) => list.clone(),
        Err(e) => return rsx! { p { class: "c12 bad-t", {error_message(*e)} } },
    };
    if list.is_empty() {
        return rsx! {};
    }
    rsx! {
        section { class: "card c12",
            div { class: "top-row",
                h2 { "Teto da fatura" }
                button { class: "link", onclick: move |_| tab.set(Tab::Card), "Ver o cartão" }
            }
            for c in list {
                div { key: "{c.card_id}",
                    p { class: "mut", "{c.card_name}, fecha em {day_month(c.closing)}" }
                    CeilingBar { ceiling: c }
                }
            }
        }
    }
}

/// O formulário que baixa o teto da fatura aberta.
#[component]
pub(crate) fn CeilingForm(
    services: Services,
    ceiling: BillCeilingView,
    changed: Signal<u32>,
) -> Element {
    let form = FormState::use_new();
    let mut changed = changed;
    let today: Date = services.app.clock().today();
    let card_id = ceiling.card_id.clone();
    let save = move |event: FormEvent| {
        event.prevent_default();
        let result = parse_amount(&text_of(&event, "ceiling"))
            .ok_or(AppError::InvalidBillCeiling)
            .and_then(|amount| services.app.set_bill_ceiling(&card_id, amount));
        if result.is_ok() {
            form.reset();
            changed.with_mut(|n| *n = n.wrapping_add(1));
        }
        form.show(result, "Teto salvo.");
    };
    rsx! {
        section {
            h2 { "Teto da fatura aberta" }
            p { class: "mut gap", "Só avisa: não muda o limite do dia." }
            {rsx! {
                form { key: "ceiling-{today}-{form.generation()}", onsubmit: save,
                    label { "Baixar o teto para"
                        input { name: "ceiling", inputmode: "decimal", autocomplete: "off", maxlength: "20", placeholder: money(&ceiling.amount) }
                    }
                    p { class: "mut", "O automático é {money(&ceiling.automatic)}: o que já estava na fatura mais o menor entre o que o limite do dia deixa gastar até ela fechar e o que cabe no valor do cartão por mês. Você pode baixar, e voltar até ele." }
                    FormMessage { form }
                    div { button { class: "pri", r#type: "submit", "Salvar teto" } }
                }
            }}
        }
    }
}

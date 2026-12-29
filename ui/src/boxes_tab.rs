//! A tela Patrimônio e caixinhas (WD1, NB1–NB5, VS10): um bloco por caixinha, com
//! as ações dela ali mesmo. A lógica fica em `goals` e `bank_boxes`.

use app::{
    AppError, BankPlaceView, BoxPlacement, Clock, SavingsBoxInput, SavingsBoxView, SavingsGroupView,
};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::Date;

use crate::bank_boxes::{TO_BOX, TO_OUTSIDE, check_place, parse_move, place_label};
use crate::bank_tabs::LinkedInvestment;
use crate::entries::{amount_field, parse_amount};
use crate::form_state::{
    ConfirmButton, FormMessage, FormState, INVALID_AMOUNT, keyword_of, text_of,
};
use crate::goals::{
    box_status_text, deadline_month, deadline_text, parse_day, parse_month, progress_percent,
    signed_yield,
};
use crate::home::{LimitSignal, Services, TabSignal, refresh_limit};
use crate::sync::error_message;
use crate::today::money;
use crate::wealth::WealthSection;
use crate::widgets::{Amount, Menu, Meter, reveal};

const INVALID_DAY: &str = "Dia inválido: use um número de 1 a 31, ou deixe em branco.";
const INVALID_DEADLINE: &str = "Escolha o mês e o ano do prazo.";
const LEFT_MANUAL: &str = "Caixinha criada, mas não deu para ligá-la ao banco. Ela ficou como guardada por fora: use \"Ligar ao banco\" nela para tentar de novo.";

/// O que está aberto na aba, uma coisa de cada vez.
#[derive(Debug, Clone, PartialEq)]
enum Open {
    New,
    Panel(String, Panel),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    Edit,
    Yield,
    Move,
    Link,
}

#[derive(Clone, PartialEq)]
struct BoxesData {
    boxes: Vec<SavingsBoxView>,
    groups: Vec<SavingsGroupView>,
    places: Vec<BankPlaceView>,
}

fn load(services: &Services) -> Result<BoxesData, AppError> {
    Ok(BoxesData {
        boxes: services.app.savings_boxes()?,
        groups: services.app.savings_groups()?,
        places: services.app.bank_places()?,
    })
}

#[derive(Clone, PartialEq)]
struct Boxes {
    services: Services,
    form: FormState,
    open: Signal<Option<Open>>,
    /// A caixinha a que a mensagem se refere, para mostrá-la no bloco dela.
    about: Signal<Option<String>>,
    /// Cresce a cada mudança: a aba relê tudo e recalcula o limite.
    changes: Signal<u32>,
}

impl Boxes {
    fn show(&self, what: Option<Open>) {
        let (mut open, mut about) = (self.open, self.about);
        self.form.clear();
        about.set(match &what {
            Some(Open::Panel(id, _)) => Some(id.clone()),
            _ => None,
        });
        open.set(what);
    }

    fn refresh(&self) {
        let mut changes = self.changes;
        changes.with_mut(|n| *n = n.wrapping_add(1));
    }

    /// Depois de um comando sobre uma caixinha: aceito, fecha o que estava
    /// aberto; recusado, deixa aberto com o que foi digitado.
    fn finished(&self, id: &str, result: Result<(), AppError>, ok: &'static str) {
        let (mut open, mut about) = (self.open, self.about);
        if result.is_ok() {
            open.set(None);
        }
        about.set(Some(id.to_owned()));
        self.form.report(result, ok);
        self.refresh();
    }
}

#[component]
pub(crate) fn SavingsBoxesTab(services: Services, limit: LimitSignal, tab: TabSignal) -> Element {
    let boxes = Boxes {
        services: services.clone(),
        form: FormState::use_new(),
        open: use_signal(|| None),
        about: use_signal(|| None),
        changes: use_signal(|| 0),
    };
    let changes = boxes.changes;
    let data = {
        let services = services.clone();
        use_memo(move || {
            // Ler os sinais inscreve o memo: ele relê depois de cada mudança.
            let _ = (changes.read(), limit.read());
            load(&services)
        })
    };
    // Aqui, e não nos formulários: eles somem ao salvar, e a tarefa sumiria junto.
    {
        let services = services.clone();
        use_effect(move || {
            if *changes.read() > 0 {
                spawn(refresh_limit(services.clone(), limit));
            }
        });
    }
    let data = data.read().clone();
    let creating = *boxes.open.read() == Some(Open::New);
    let start = {
        let boxes = boxes.clone();
        move |_| boxes.show(Some(Open::New))
    };
    rsx! {
        div { class: "head",
            h1 { "Patrimônio e caixinhas" }
            if data.is_ok() && !creating {
                button { class: "pri", onclick: start, "Nova caixinha" }
            }
        }
        div { class: "grid",
            WealthSection { services, limit }
            match data {
                Ok(data) => rsx! { BoxesBody { boxes, data, tab } },
                Err(e) => rsx! {
                    section { class: "card c12", p { class: "bad-t", {error_message(e)} } }
                },
            }
        }
    }
}

#[component]
fn BoxesBody(boxes: Boxes, data: BoxesData, tab: TabSignal) -> Element {
    let BoxesData {
        boxes: items,
        groups,
        places,
    } = data;
    let creating = *boxes.open.read() == Some(Open::New);
    // A mensagem de uma caixinha que saiu da lista aparece aqui em cima.
    let message_here = !creating
        && boxes
            .about
            .read()
            .as_ref()
            .is_none_or(|id| !items.iter().any(|b| &b.id == id));
    let on_change = {
        let boxes = boxes.clone();
        move |()| boxes.refresh()
    };
    rsx! {
        if creating {
            NewBoxForm { boxes: boxes.clone(), places: places.clone() }
        }
        div { class: "c12 section-title",
            h2 { "Caixinhas" }
            p { class: "mut", "O aporte do mês é o que falta dividido pelos meses até o prazo, e sai do limite de cada dia até ser feito." }
            if message_here {
                FormMessage { form: boxes.form }
            }
            if items.is_empty() && !creating {
                p { class: "mut", "Nenhuma caixinha aberta." }
            }
        }
        div { class: "boxes c12",
            for item in items {
                BoxItem {
                    key: "{item.id}",
                    boxes: boxes.clone(),
                    group: groups.iter().find(|g| Some(&g.id) == item.bank_group.as_ref()).cloned(),
                    places: places.clone(),
                    item,
                }
            }
        }
        BoxSettings { services: boxes.services.clone(), groups, tab, on_change }
    }
}

/// Os investimentos ligados (NB5) e o dia padrão do aporte (GW6).
#[component]
fn BoxSettings(
    services: Services,
    groups: Vec<SavingsGroupView>,
    tab: TabSignal,
    on_change: EventHandler<()>,
) -> Element {
    let form = FormState::use_new();
    rsx! {
        section { class: "card c12",
            h2 { "Ajustes das caixinhas" }
            FormMessage { form }
            ul { class: "rows",
                for g in groups {
                    LinkedInvestment {
                        key: "{g.id}",
                        services: services.clone(),
                        form,
                        group: g,
                        tab,
                        on_change,
                    }
                }
                DefaultDayForm { services: services.clone() }
            }
        }
    }
}

// ---------- uma caixinha ----------

#[component]
fn BoxItem(
    boxes: Boxes,
    item: SavingsBoxView,
    group: Option<SavingsGroupView>,
    places: Vec<BankPlaceView>,
) -> Element {
    let panel = match &*boxes.open.read() {
        Some(Open::Panel(id, panel)) if *id == item.id => Some(*panel),
        _ => None,
    };
    let message_here = boxes.about.read().as_ref() == Some(&item.id);
    let percent = progress_percent(&item.saved, &item.goal);
    let place = match (&item.bank_group, &group) {
        (Some(_), Some(g)) => format!("No banco, em {}", g.name),
        (Some(_), None) => "No banco".to_owned(),
        (None, _) => "Guardado por fora".to_owned(),
    };
    let action = |label: &'static str, panel: Panel| {
        let boxes = boxes.clone();
        let id = item.id.clone();
        rsx! {
            button {
                r#type: "button",
                onclick: move |_| boxes.show(Some(Open::Panel(id.clone(), panel))),
                {label}
            }
        }
    };
    let manual = item.bank_group.is_none();
    let close = {
        let boxes = boxes.clone();
        let id = item.id.clone();
        move |_| {
            let result = boxes.services.app.close_savings_box(&id);
            boxes.finished(&id, result, "Caixinha encerrada.");
        }
    };
    let missed = item.contribution_missed;
    rsx! {
        article { class: "card",
            div { class: "top-row",
                h3 { {item.name.clone()} }
                Menu { name: item.name.clone(),
                    if manual && !places.is_empty() {
                        {action("Ligar ao banco", Panel::Link)}
                    }
                    {action("Editar", Panel::Edit)}
                    ConfirmButton {
                        form: boxes.form,
                        id: item.id.clone(),
                        label: "Encerrar",
                        confirm_label: "Confirmar encerramento",
                        on_confirm: close,
                    }
                }
            }
            p { class: "num s", Amount { text: money(&item.saved) } }
            small { "{percent}% de {money(&item.goal)} até {deadline_text(&item.deadline)}" }
            Meter { percent: Decimal::from(percent) }
            p {
                "Aportado no mês {money(&item.contributed_this_month)} "
                span { class: "mut", "de {money(&item.monthly_contribution)}" }
            }
            p { class: if missed { "bad-t" } else { "mut" }, {box_status_text(item.status, missed)} }
            small { {place} }
            div { class: "acts",
                if manual {
                    {action("Informar rendimento", Panel::Yield)}
                } else if group.is_some() {
                    {action("Mover dinheiro", Panel::Move)}
                }
            }
            match (panel, group) {
                (Some(Panel::Edit), _) => rsx! { EditForm { boxes: boxes.clone(), item: item.clone() } },
                (Some(Panel::Yield), _) => rsx! { YieldForm { boxes: boxes.clone(), id: item.id.clone() } },
                (Some(Panel::Link), _) => rsx! { LinkForm { boxes: boxes.clone(), id: item.id.clone(), places } },
                (Some(Panel::Move), Some(group)) => rsx! { MoveForm { boxes: boxes.clone(), item: item.clone(), group } },
                _ => rsx! {},
            }
            if message_here {
                FormMessage { form: boxes.form }
            }
        }
    }
}

// ---------- os campos ----------

/// O que os formulários de criar e editar leem em comum.
struct Details {
    name: String,
    goal: Decimal,
    deadline: Date,
    day: Option<u8>,
    keyword: Option<String>,
}

impl Details {
    fn of(event: &FormEvent) -> Result<Self, &'static str> {
        Ok(Self {
            name: text_of(event, "name"),
            goal: parse_amount(&text_of(event, "goal")).ok_or(INVALID_AMOUNT)?,
            deadline: parse_month(&text_of(event, "deadline")).ok_or(INVALID_DEADLINE)?,
            day: parse_day(&text_of(event, "day")).map_err(|_| INVALID_DAY)?,
            keyword: keyword_of(event),
        })
    }

    fn input(&self) -> SavingsBoxInput<'_> {
        SavingsBoxInput {
            name: &self.name,
            goal: self.goal,
            deadline: self.deadline,
            contribution_day: self.day,
            match_keyword: self.keyword.as_deref(),
        }
    }
}

#[component]
fn MainFields(boxes: Boxes, current: Option<SavingsBoxView>) -> Element {
    let today = boxes.services.app.clock().today();
    let min_month = format!("{:04}-{:02}", today.year(), u8::from(today.month()));
    let (name, goal, deadline) = current
        .map(|b| (b.name, amount_field(&b.goal), deadline_month(&b.deadline)))
        .unwrap_or_default();
    rsx! {
        label { "Nome"
            input { name: "name", autocomplete: "off", maxlength: "200", initial_value: "{name}" }
        }
        label { "Meta"
            input { name: "goal", inputmode: "decimal", autocomplete: "off", placeholder: "10.000,00", initial_value: "{goal}" }
        }
        label { "Prazo (mês e ano)"
            input { name: "deadline", r#type: "month", min: "{min_month}", initial_value: "{deadline}" }
        }
    }
}

/// O dia é um campo de texto, conferido com a mensagem da tela.
#[component]
fn DayField(current: Option<SavingsBoxView>) -> Element {
    let day = current
        .and_then(|b| b.contribution_day)
        .map(|d| d.to_string())
        .unwrap_or_default();
    rsx! {
        label { "Dia do aporte (sem ele, vale o dia padrão)"
            input { class: "short", name: "day", inputmode: "numeric", autocomplete: "off", maxlength: "2", initial_value: "{day}" }
        }
    }
}

#[component]
fn KeywordField(current: Option<SavingsBoxView>) -> Element {
    let keyword = current.and_then(|b| b.match_keyword).unwrap_or_default();
    rsx! {
        label { "Palavra-chave na descrição do extrato, para reconhecer o aporte (opcional)"
            input { name: "keyword", autocomplete: "off", maxlength: "64", initial_value: "{keyword}" }
        }
    }
}

/// O investimento e quanto dele é da caixinha (NB1).
#[component]
fn PlaceFields(places: Vec<BankPlaceView>) -> Element {
    rsx! {
        label { "Investimento"
            select { name: "place",
                for p in places {
                    option { key: "{p.asset_name}", value: "{p.asset_name}", {place_label(&p)} }
                }
            }
        }
        label { "Quanto deste investimento é da caixinha hoje"
            input { name: "share", inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
        }
    }
}

/// "Salvar" e "Cancelar" de cada formulário aberto.
#[component]
fn FormButtons(boxes: Boxes, submit: &'static str) -> Element {
    rsx! {
        div { class: "acts",
            button { class: "pri", r#type: "submit", {submit} }
            button { r#type: "button", onclick: move |_| boxes.show(None), "Cancelar" }
        }
    }
}

// ---------- os formulários ----------

/// "Já guardado" é opcional: vazio vale zero.
fn initial_saved(event: &FormEvent) -> Option<Decimal> {
    let saved = text_of(event, "saved");
    if saved.trim().is_empty() {
        Some(Decimal::ZERO)
    } else {
        parse_amount(&saved)
    }
}

#[component]
fn NewBoxForm(boxes: Boxes, places: Vec<BankPlaceView>) -> Element {
    let form = boxes.form;
    let has_places = !places.is_empty();
    let mut chose_bank = use_signal(|| true);
    let in_bank = has_places && *chose_bank.read();
    let save = {
        let boxes = boxes.clone();
        let places = places.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let details = match Details::of(&event) {
                Ok(details) => details,
                Err(text) => return form.say(text),
            };
            let app = &boxes.services.app;
            let result = if in_bank {
                let place = text_of(&event, "place");
                let amount = match check_place(&places, &place, &text_of(&event, "share")) {
                    Ok(amount) => amount,
                    Err(e) => return form.say(e.message()),
                };
                let Some(id) = form.entry_id() else { return };
                app.create_bank_savings_box(&id, details.input(), &place, amount)
                    .map(|placed| match placed {
                        BoxPlacement::InBank => "Caixinha criada e ligada ao banco.",
                        BoxPlacement::Manual => LEFT_MANUAL,
                    })
            } else {
                let Some(saved) = initial_saved(&event) else {
                    return form.say(INVALID_AMOUNT);
                };
                let Some(id) = form.entry_id() else { return };
                app.create_savings_box(&id, details.input(), saved)
                    .map(|()| "Caixinha criada.")
            };
            match result {
                Ok(text) => {
                    boxes.show(None);
                    form.saved();
                    form.say(text);
                }
                Err(e) => form.say(error_message(e)),
            }
            boxes.refresh();
        }
    };
    rsx! {
        section { class: "card c12", onmounted: reveal,
            h2 { "Nova caixinha" }
            form { onsubmit: save,
                div { class: "two",
                    MainFields { boxes: boxes.clone(), current: None }
                    DayField { current: None }
                }
                fieldset {
                    legend { "Onde está o dinheiro?" }
                    if has_places {
                        div { class: "pick",
                            label {
                                input { r#type: "radio", name: "where", value: "bank", initial_checked: true, onchange: move |_| chose_bank.set(true) }
                                "No banco"
                            }
                            label {
                                input { r#type: "radio", name: "where", value: "outside", onchange: move |_| chose_bank.set(false) }
                                "Guardado por fora"
                            }
                        }
                    } else {
                        p { class: "mut", "Nenhum investimento do banco tem dinheiro disponível para uma caixinha. Ela será guardada por fora." }
                    }
                }
                div { class: "two",
                    if in_bank {
                        PlaceFields { places }
                    } else {
                        label { "Já guardado (opcional)"
                            input { name: "saved", inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
                        }
                        KeywordField { current: None }
                    }
                }
                FormMessage { form }
                FormButtons { boxes: boxes.clone(), submit: "Criar caixinha" }
            }
        }
    }
}

#[component]
fn EditForm(boxes: Boxes, item: SavingsBoxView) -> Element {
    let linked = item.bank_group.is_some();
    let save = {
        let boxes = boxes.clone();
        let item = item.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let mut details = match Details::of(&event) {
                Ok(details) => details,
                Err(text) => return boxes.form.say(text),
            };
            if linked {
                // O campo não aparece: a palavra-chave de antes continua (NB1).
                details.keyword.clone_from(&item.match_keyword);
            }
            let result = boxes
                .services
                .app
                .update_savings_box(&item.id, details.input());
            boxes.finished(&item.id, result, "Caixinha salva.");
        }
    };
    rsx! {
        form { class: "panel", onsubmit: save,
            h3 { "Editar" }
            MainFields { boxes: boxes.clone(), current: item.clone() }
            DayField { current: item.clone() }
            if !linked {
                KeywordField { current: item.clone() }
            }
            FormButtons { boxes: boxes.clone(), submit: "Salvar alterações" }
        }
    }
}

#[component]
fn YieldForm(boxes: Boxes, id: String) -> Element {
    let save = {
        let boxes = boxes.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let Some(amount) = parse_amount(&text_of(&event, "yield")) else {
                return boxes.form.say(INVALID_AMOUNT);
            };
            let lost = text_of(&event, "kind") == "loss";
            let result = boxes
                .services
                .app
                .record_savings_box_yield(&id, signed_yield(amount, lost));
            boxes.finished(&id, result, "Rendimento registrado.");
        }
    };
    rsx! {
        form { class: "panel", onsubmit: save,
            h3 { "Informar rendimento" }
            label { "Valor"
                input { name: "yield", inputmode: "decimal", autocomplete: "off", placeholder: "12,34" }
            }
            div { class: "pick",
                label {
                    input { r#type: "radio", name: "kind", value: "gain", initial_checked: true }
                    "Rendeu"
                }
                label {
                    input { r#type: "radio", name: "kind", value: "loss" }
                    "Perdeu"
                }
            }
            FormButtons { boxes: boxes.clone(), submit: "Registrar rendimento" }
        }
    }
}

/// Liga uma caixinha manual ao banco (NB3).
#[component]
fn LinkForm(boxes: Boxes, id: String, places: Vec<BankPlaceView>) -> Element {
    let save = {
        let boxes = boxes.clone();
        let places = places.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let place = text_of(&event, "place");
            let amount = match check_place(&places, &place, &text_of(&event, "share")) {
                Ok(amount) => amount,
                Err(e) => return boxes.form.say(e.message()),
            };
            let result = boxes.services.app.link_savings_box(&id, &place, amount);
            boxes.finished(&id, result, "Caixinha ligada ao banco.");
        }
    };
    rsx! {
        form { class: "panel", onsubmit: save,
            h3 { "Ligar ao banco" }
            p { class: "mut", "O valor guardado passa a ser o que você informar aqui e, daí em diante, acompanha o banco." }
            PlaceFields { places }
            FormButtons { boxes: boxes.clone(), submit: "Ligar ao banco" }
        }
    }
}

/// Move dinheiro entre a caixinha e o "fora" do investimento dela (MV4).
#[component]
fn MoveForm(boxes: Boxes, item: SavingsBoxView, group: SavingsGroupView) -> Element {
    let save = {
        let boxes = boxes.clone();
        let (id, group_id) = (item.id.clone(), group.id.clone());
        move |event: FormEvent| {
            event.prevent_default();
            let moved = parse_move(&text_of(&event, "amount"), &text_of(&event, "direction"));
            let (amount, direction) = match moved {
                Ok(moved) => moved,
                Err(e) => return boxes.form.say(e.message()),
            };
            let result = boxes
                .services
                .app
                .move_group_share(&group_id, &id, amount, direction);
            boxes.finished(&id, result, "Valor movido.");
        }
    };
    rsx! {
        form { class: "panel", onsubmit: save,
            h3 { "Mover dinheiro" }
            p { class: "mut", "Em {group.name}: {money(&group.outside)} fora das caixinhas e {money(&item.saved)} nesta." }
            label { "Valor"
                input { name: "amount", inputmode: "decimal", autocomplete: "off", placeholder: "0,00" }
            }
            div { class: "pick",
                label {
                    input { r#type: "radio", name: "direction", value: TO_BOX, initial_checked: true }
                    "Pôr nesta caixinha"
                }
                label {
                    input { r#type: "radio", name: "direction", value: TO_OUTSIDE }
                    "Tirar desta caixinha"
                }
            }
            FormButtons { boxes: boxes.clone(), submit: "Mover" }
        }
    }
}

#[component]
fn DefaultDayForm(services: Services) -> Element {
    let form = FormState::use_new();
    let mut default_day = use_signal(|| services.app.default_contribution_day());
    let save = {
        let app = services.app.clone();
        move |event: FormEvent| {
            event.prevent_default();
            let result = match parse_day(&text_of(&event, "default_day")) {
                Ok(Some(day)) => app.set_default_contribution_day(day),
                _ => Err(AppError::InvalidContributionDay),
            };
            form.show(result, "Dia padrão do aporte salvo.");
            default_day.set(app.default_contribution_day());
            form.reset();
        }
    };
    let (current_day, problem) = match &*default_day.read() {
        Ok(day) => (day.to_string(), None),
        Err(e) => (String::new(), Some(error_message(*e))),
    };
    rsx! {
        li {
            span { class: "m",
                "Dia padrão do aporte"
                p { "Vale para as caixinhas sem dia próprio. Um aporte é reconhecido pelo valor até 5 dias antes ou depois dele." }
                if let Some(text) = problem {
                    p { class: "bad-t", {text} }
                }
                FormMessage { form }
            }
            // A chave só recria o formulário dentro de um bloco `rsx!` próprio.
            {rsx! {
                form { key: "day-{form.generation()}", class: "one-line", onsubmit: save,
                    input {
                        name: "default_day",
                        r#type: "number",
                        min: "1",
                        max: "31",
                        aria_label: "Dia padrão do aporte (1 a 31)",
                        initial_value: "{current_day}",
                    }
                    button { r#type: "submit", "Salvar dia padrão" }
                }
            }}
        }
    }
}

//! A distribuição do patrimônio, que abre a aba Patrimônio e caixinhas
//! (WD1–WD5, WT4), e a aba Aposentadoria (WU3–WU7): o texto das linhas, a
//! leitura e a validação do questionário.

use std::str::FromStr;

use app::{
    AppError, AssetClassView, RetirementPlanView, RetirementQuestionnaireInput, WealthClassView,
    WealthDistributionView, WealthGroupPartView, WealthPartView,
};
use dioxus::prelude::*;
use rust_decimal::Decimal;

use crate::chart::{Curve, curve, number};
use crate::entries::{amount_field, digits, parse_amount};
use crate::form_state::text_of;
use crate::goals::day_text;
use crate::home::{LimitSignal, Services};
use crate::sync::error_message;
use crate::today::reais;
use crate::widgets::Amount;

/// Uma linha da distribuição do patrimônio (WD2, WD3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionLine {
    /// "Nome · TICKER", ou só o nome na renda fixa, num grupo e numa caixinha.
    pub name: String,
    pub value: String,
    /// "62,5%".
    pub percent: String,
}

fn percent_text(text: &str) -> String {
    format!("{}%", text.replace('.', ","))
}

pub fn part_line(view: &WealthPartView) -> DistributionLine {
    let ticker = view.ticker.trim();
    let name = if ticker.is_empty() {
        view.name.clone()
    } else {
        format!("{} · {ticker}", view.name)
    };
    DistributionLine {
        name,
        value: reais(&view.value),
        percent: percent_text(&view.percent),
    }
}

/// O nome do tipo de investimento (WT4).
pub fn class_name(class: Option<AssetClassView>) -> &'static str {
    match class {
        Some(AssetClassView::FixedIncome) => "Renda fixa",
        Some(AssetClassView::Stock) => "Ações",
        Some(AssetClassView::RealEstateFund) => "Fundos imobiliários",
        Some(AssetClassView::Other) => "Outros",
        None => "Ainda sem classificação",
    }
}

/// A classe CSS que dá a cor do tipo, sempre a mesma (WT1).
pub fn class_key(class: Option<AssetClassView>) -> &'static str {
    match class {
        Some(AssetClassView::FixedIncome) => "fixed-income",
        Some(AssetClassView::Stock) => "stock",
        Some(AssetClassView::RealEstateFund) => "real-estate",
        Some(AssetClassView::Other) => "other",
        None => "unclassified",
    }
}

pub fn class_line(view: &WealthClassView) -> DistributionLine {
    DistributionLine {
        name: class_name(view.class).to_owned(),
        value: reais(&view.total),
        percent: percent_text(&view.percent),
    }
}

/// Um pedaço da barra dos tipos (WT4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarSegment {
    pub key: &'static str,
    /// O valor do tipo: a largura é proporcional a ele.
    pub weight: String,
    pub label: String,
}

pub fn bar_segments(view: &WealthDistributionView) -> Vec<BarSegment> {
    view.classes
        .iter()
        .map(|c| {
            let line = class_line(c);
            BarSegment {
                key: class_key(c.class),
                weight: c.total.clone(),
                label: format!("{}: {} · {}", line.name, line.value, line.percent),
            }
        })
        .collect()
}

/// As caixinhas de um grupo do banco e o "fora", quando há (WD2).
pub fn group_lines(group: &WealthGroupPartView) -> Vec<DistributionLine> {
    let mut lines: Vec<DistributionLine> = group
        .shares
        .iter()
        .map(|s| DistributionLine {
            name: s.name.clone(),
            value: reais(&s.amount),
            percent: percent_text(&s.percent),
        })
        .collect();
    if Decimal::from_str(&group.outside).is_ok_and(|v| v > Decimal::ZERO) {
        lines.push(DistributionLine {
            name: "Fora das caixinhas".to_owned(),
            value: reais(&group.outside),
            percent: percent_text(&group.outside_percent),
        });
    }
    lines
}

/// O aviso dos movimentos que esperam a caixinha (WD5).
pub fn pending_note(group: &WealthGroupPartView) -> Option<String> {
    match group.pending {
        0 => None,
        1 => Some(
            "1 movimento do banco espera a caixinha, no Início: as partes podem não somar o total."
                .to_owned(),
        ),
        n => Some(format!(
            "{n} movimentos do banco esperam a caixinha, no Início: as partes podem não somar o total."
        )),
    }
}

/// O que o total mostra (PL6) e, quando há, a soma das caixinhas manuais, que
/// ficam fora dele (WD4).
pub fn total_note(view: &WealthDistributionView) -> String {
    let base = "O total mostra só o que o banco informa.";
    if number(&view.manual_boxes) > Decimal::ZERO {
        format!(
            "{base} Fora dele, há {} em caixinhas manuais.",
            reais(&view.manual_boxes)
        )
    } else {
        base.to_owned()
    }
}

/// Idade inteira de 0 a 120 (RP3).
pub fn parse_age(text: &str) -> Option<u8> {
    let text = text.trim();
    if !digits(text) || text.len() > 3 {
        return None;
    }
    text.parse::<u8>().ok().filter(|age| *age <= 120)
}

const PERCENT_PLACES: usize = 4;

/// "4", "3,25", "3.25" ou "4%", com até 4 casas (RP3). Com `signed`, aceita
/// também "-2,5" ou "−2,5" (WU3). Os limites ficam com o questionário.
pub fn parse_percent(text: &str, signed: bool) -> Option<Decimal> {
    let text = text.trim();
    let text = text.strip_suffix('%').map_or(text, str::trim_end);
    let (negative, rest) = match text.strip_prefix('-').or_else(|| text.strip_prefix('−')) {
        Some(rest) if signed => (true, rest),
        Some(_) => return None,
        None => (false, text),
    };
    let normalized = match rest.split_once([',', '.']) {
        Some((units, places))
            if digits(units) && digits(places) && places.len() <= PERCENT_PLACES =>
        {
            format!("{units}.{places}")
        }
        Some(_) => return None,
        None if digits(rest) => rest.to_owned(),
        None => return None,
    };
    let sign = if negative { "-" } else { "" };
    Decimal::from_str(&format!("{sign}{normalized}")).ok()
}

/// O que está digitado no formulário. Vazio quando ainda não há plano.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuestionnaireFields {
    pub current_age: String,
    pub retirement_age: String,
    pub desired_monthly_income: String,
    pub monthly_contribution: String,
    pub annual_real_return: String,
    pub withdrawal_rate: String,
}

fn percent_field(text: &str) -> String {
    text.replace('.', ",")
}

impl QuestionnaireFields {
    /// As respostas guardadas, para o formulário vir preenchido (WU3).
    pub fn of(plan: &RetirementPlanView) -> Self {
        Self {
            current_age: plan.current_age.to_string(),
            retirement_age: plan.retirement_age.to_string(),
            desired_monthly_income: amount_field(&plan.desired_monthly_income),
            monthly_contribution: amount_field(&plan.monthly_contribution),
            annual_real_return: percent_field(&plan.annual_real_return),
            withdrawal_rate: percent_field(&plan.withdrawal_rate),
        }
    }
}

const INVALID_CURRENT_AGE: &str = "Idade atual inválida: use um número inteiro de 0 a 120.";
const INVALID_RETIREMENT_AGE: &str =
    "Idade da aposentadoria inválida: use um número inteiro de 0 a 120.";
const RETIREMENT_NOT_AFTER: &str = "A idade da aposentadoria precisa ser maior que a idade atual.";
const INVALID_INCOME: &str =
    "Renda mensal desejada inválida: use um valor maior que zero, como 5.000,00.";
const INVALID_CONTRIBUTION: &str = "Aporte mensal inválido: use zero ou um valor como 1.000,00.";
const INVALID_RETURN: &str = "Rentabilidade inválida: use um percentual acima de −100 e até 100, com até 4 casas, como 4 ou −1,5.";
const INVALID_RATE: &str =
    "Taxa de retirada inválida: use um percentual acima de 0 e até 100, com até 4 casas, como 4.";

/// Confere cada campo com os limites do domínio (RP3), cada um com a sua
/// mensagem (WU3).
pub fn questionnaire_input(
    fields: &QuestionnaireFields,
) -> Result<RetirementQuestionnaireInput, &'static str> {
    let hundred = Decimal::ONE_HUNDRED;
    let minus_hundred = Decimal::new(-100, 0);
    let current_age = parse_age(&fields.current_age).ok_or(INVALID_CURRENT_AGE)?;
    let retirement_age = parse_age(&fields.retirement_age).ok_or(INVALID_RETIREMENT_AGE)?;
    if retirement_age <= current_age {
        return Err(RETIREMENT_NOT_AFTER);
    }
    let desired_monthly_income = parse_amount(&fields.desired_monthly_income)
        .filter(|v| *v > Decimal::ZERO)
        .ok_or(INVALID_INCOME)?;
    let monthly_contribution =
        parse_amount(&fields.monthly_contribution).ok_or(INVALID_CONTRIBUTION)?;
    let annual_real_return = parse_percent(&fields.annual_real_return, true)
        .filter(|r| *r > minus_hundred && *r <= hundred)
        .ok_or(INVALID_RETURN)?;
    let withdrawal_rate = parse_percent(&fields.withdrawal_rate, false)
        .filter(|r| *r > Decimal::ZERO && *r <= hundred)
        .ok_or(INVALID_RATE)?;
    Ok(RetirementQuestionnaireInput {
        current_age,
        retirement_age,
        desired_monthly_income,
        monthly_contribution,
        annual_real_return,
        withdrawal_rate,
    })
}

/// O resultado como a aba o mostra (WU5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetirementResult {
    pub target_amount: String,
    pub monthly_withdrawal: String,
    pub projected_amount: String,
    pub wealth_used: String,
    pub reaches_target: bool,
    /// O sim ou não em texto, não só pela cor.
    pub verdict: &'static str,
    pub calculated: String,
}

pub fn retirement_result(plan: &RetirementPlanView) -> RetirementResult {
    RetirementResult {
        target_amount: reais(&plan.target_amount),
        monthly_withdrawal: reais(&plan.monthly_withdrawal),
        projected_amount: reais(&plan.projected_amount),
        wealth_used: reais(&plan.wealth_used),
        reaches_target: plan.reaches_target,
        verdict: if plan.reaches_target {
            "Atinge a meta"
        } else {
            "Não atinge a meta"
        },
        calculated: format!(
            "Calculado em {}. Clique em Recalcular para usar o patrimônio atual.",
            day_text(&plan.calculated_at)
        ),
    }
}

// ---------- as abas ----------

const UNCLASSIFIED_NOTE: &str = "O banco ainda não informou o tipo destes investimentos. Uma nova sincronização pode classificá-los.";

/// Um tipo: a linha com o subtotal, que abre os investimentos dele (WT4).
#[component]
fn ClassSection(view: WealthClassView) -> Element {
    let line = class_line(&view);
    let key = class_key(view.class);
    rsx! {
        details { class: "kind",
            summary {
                i { class: "sw {key}", "aria-hidden": "true" }
                span { class: "m", {line.name} }
                span { {line.value} }
                span { class: "pct", {line.percent} }
            }
            if view.class.is_none() {
                p { class: "mut", {UNCLASSIFIED_NOTE} }
            }
            ul { class: "rows",
                for (i, part) in view.parts.iter().enumerate() {
                    PartItem { key: "{i}", part: part.clone() }
                }
            }
        }
    }
}

/// Um investimento, com as caixinhas dele quando é um grupo do banco.
#[component]
fn PartItem(part: WealthPartView) -> Element {
    let line = part_line(&part);
    let inner = part.group.as_ref().map(group_lines).unwrap_or_default();
    let note = part.group.as_ref().and_then(pending_note);
    rsx! {
        li {
            span { class: "m", {line.name} }
            span { class: "v", {line.value} }
            span { class: "pct", {line.percent} }
        }
        if !inner.is_empty() || note.is_some() {
            li { class: "shares",
                ul {
                    for (k, share) in inner.into_iter().enumerate() {
                        li { key: "{k}",
                            span { class: "m", {share.name} }
                            span { {share.value} }
                            span { class: "pct", {share.percent} }
                        }
                    }
                }
                if let Some(note) = note {
                    small { {note} }
                }
            }
        }
    }
}

/// Lida ao abrir e sempre que o valor do dia é recalculado, numa thread de
/// trabalho: a leitura entrega antes os eventos pendentes e grava (WU2, WD1).
#[component]
pub(crate) fn WealthSection(services: Services, limit: LimitSignal) -> Element {
    let distribution = use_resource(move || {
        // Ler o sinal inscreve o recurso: ele roda de novo quando o limite muda.
        let _ = limit.read();
        let app = services.app.clone();
        async move {
            tokio::task::spawn_blocking(move || app.wealth_distribution())
                .await
                .unwrap_or(Err(AppError::StorageUnavailable))
        }
    });
    let body = match &*distribution.read() {
        None => rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(view)) => {
            let segments = bar_segments(view);
            let classes = view.classes.clone();
            rsx! {
                p { class: "mut", "Total" }
                p { class: "big", Amount { text: reais(&view.total) } }
                if classes.is_empty() {
                    p { class: "mut", "Nenhum investimento informado pelo banco ainda." }
                } else {
                    // As linhas abaixo dizem o mesmo em texto.
                    div { class: "split", "aria-hidden": "true",
                        for s in segments {
                            i { key: "{s.key}", class: "{s.key}", style: "flex-grow: {s.weight}", title: "{s.label}" }
                        }
                    }
                }
                for c in classes {
                    ClassSection { key: "{class_key(c.class)}", view: c }
                }
                p { class: "mut note", {total_note(view)} }
            }
        }
    };
    rsx! {
        section { class: "card c12", {body} }
    }
}

type PlanSignal = Signal<Option<Result<Option<RetirementPlanView>, AppError>>>;

fn fields_of(event: &FormEvent) -> QuestionnaireFields {
    QuestionnaireFields {
        current_age: text_of(event, "current_age"),
        retirement_age: text_of(event, "retirement_age"),
        desired_monthly_income: text_of(event, "desired_monthly_income"),
        monthly_contribution: text_of(event, "monthly_contribution"),
        annual_real_return: text_of(event, "annual_real_return"),
        withdrawal_rate: text_of(event, "withdrawal_rate"),
    }
}

/// Salva ou recalcula numa thread de trabalho (WU4). Com sucesso, o plano
/// novo aparece e o formulário volta preenchido com ele.
async fn write_plan(
    services: Services,
    input: Option<RetirementQuestionnaireInput>,
    ok: &'static str,
    mut tab: RetirementState,
) {
    tab.busy.set(true);
    tab.message.set(None);
    let app = services.app.clone();
    let result = tokio::task::spawn_blocking(move || match input {
        Some(input) => app.answer_retirement_questionnaire(input),
        None => app.recalculate_retirement_plan(),
    })
    .await
    .unwrap_or(Err(AppError::StorageUnavailable));
    match result {
        Ok(view) => {
            tab.plan.set(Some(Ok(Some(view))));
            tab.message.set(Some(ok));
            tab.generation.set((tab.generation)().wrapping_add(1));
        }
        Err(e) => tab.message.set(Some(error_message(e))),
    }
    tab.busy.set(false);
}

#[derive(Clone, Copy, PartialEq)]
struct RetirementState {
    plan: PlanSignal,
    busy: Signal<bool>,
    message: Signal<Option<&'static str>>,
    generation: Signal<u32>,
}

/// Lida ao abrir e depois de salvar ou recalcular (WU6).
#[component]
pub(crate) fn RetirementTab(services: Services) -> Element {
    let mut tab = RetirementState {
        plan: use_signal(|| None),
        busy: use_signal(|| false),
        message: use_signal(|| None),
        generation: use_signal(|| 0),
    };
    {
        let app = services.app.clone();
        use_future(move || {
            let app = app.clone();
            async move {
                let read = tokio::task::spawn_blocking(move || app.retirement_plan())
                    .await
                    .unwrap_or(Err(AppError::StorageUnavailable));
                tab.plan.set(Some(read));
            }
        });
    }
    let message = *tab.message.read();
    let busy = *tab.busy.read();
    let has_plan = matches!(&*tab.plan.read(), Some(Ok(Some(_))));
    let recalculate = {
        let services = services.clone();
        move |_| {
            spawn(write_plan(
                services.clone(),
                None,
                "Plano recalculado.",
                tab,
            ));
        }
    };
    let content = match &*tab.plan.read() {
        None => rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(plan)) => {
            let fields = plan
                .as_ref()
                .map(QuestionnaireFields::of)
                .unwrap_or_default();
            rsx! {
                div { class: "grid eq",
                    if let Some(plan) = plan.clone() {
                        RetirementResultSection { plan }
                    }
                    QuestionnaireForm { services, tab, fields }
                }
            }
        }
    };
    rsx! {
        div { class: "head",
            h1 { "Aposentadoria" }
            if has_plan {
                button { r#type: "button", disabled: busy, onclick: recalculate,
                    if busy { "Calculando…" } else { "Recalcular" }
                }
            }
        }
        if let Some(text) = message {
            p { class: "message", role: "status", {text} }
        }
        {content}
    }
}

#[component]
fn RetirementResultSection(plan: RetirementPlanView) -> Element {
    let result = retirement_result(&plan);
    let curve = curve(plan.current_age, &plan.yearly_balances, &plan.target_amount);
    rsx! {
        section { class: "card c12",
            div { class: "top-row",
                div {
                    p { class: "mut", "Valor projetado na aposentadoria" }
                    p { class: "num projected", Amount { text: result.projected_amount.clone() } }
                }
                span { class: if result.reaches_target { "tag ok" } else { "tag bad" }, {result.verdict} }
            }
            if let Some(curve) = curve {
                CurveChart { curve, target: result.target_amount.clone() }
            }
            div { class: "facts",
                div {
                    p { class: "mut", "Meta" }
                    p { class: "num s", Amount { text: result.target_amount.clone() } }
                    small { "a renda de 12 meses dividida pela taxa de retirada" }
                }
                div {
                    p { class: "mut", "Retirada mensal" }
                    p { class: "num s", Amount { text: result.monthly_withdrawal.clone() } }
                }
                div {
                    p { class: "mut", "Patrimônio usado na conta" }
                    p { class: "num s", Amount { text: result.wealth_used.clone() } }
                    small { {result.calculated.clone()} }
                }
            }
        }
    }
}

/// O saldo ano a ano e a meta (VS3). Passar o mouse mostra a idade e o valor.
#[component]
fn CurveChart(curve: Curve, target: String) -> Element {
    let labels: Vec<(u8, Decimal)> = curve.labels().iter().map(|p| (p.age, p.left)).collect();
    let last = labels.len().saturating_sub(1);
    let steps = curve.points.len().saturating_sub(1);
    rsx! {
        div {
            class: "curve",
            role: "img",
            aria_label: "Projeção do patrimônio por idade, comparada com a meta de {target}",
            div { class: "plot",
                svg { view_box: "0 0 100 100", preserve_aspect_ratio: "none",
                    polygon { points: curve.area() }
                    polyline { points: curve.line() }
                    line { x1: "0", x2: "100", y1: "{curve.target_top}", y2: "{curve.target_top}" }
                }
                span { class: "goal", style: "top: {curve.target_top}%", "Meta: {target}" }
                div { class: "ages", style: "--steps: {steps}",
                    for p in curve.points.iter() {
                        div {
                            key: "{p.age}",
                            class: "age",
                            title: "{p.age} anos: {reais(&p.balance)}",
                            style: "left: {p.left}%",
                            i { style: "top: {p.top}%" }
                        }
                    }
                }
            }
            div { class: "axis",
                for (i, (age, left)) in labels.into_iter().enumerate() {
                    span {
                        key: "{age}",
                        class: match i {
                            0 => "first",
                            _ if i == last => "last",
                            _ => "",
                        },
                        style: "left: {left}%",
                        if i == last { "{age} anos" } else { "{age}" }
                    }
                }
            }
        }
    }
}

#[component]
fn QuestionnaireForm(
    services: Services,
    mut tab: RetirementState,
    fields: QuestionnaireFields,
) -> Element {
    let busy = *tab.busy.read();
    let form_key = format!("retirement-{}", *tab.generation.read());
    let save = move |event: FormEvent| {
        event.prevent_default();
        match questionnaire_input(&fields_of(&event)) {
            Ok(input) => {
                spawn(write_plan(
                    services.clone(),
                    Some(input),
                    "Plano calculado.",
                    tab,
                ));
            }
            Err(problem) => tab.message.set(Some(problem)),
        }
    };
    rsx! {
        section { class: "card c12",
            h2 { "Questionário" }
            p { class: "mut gap", "A meta é a renda de 12 meses dividida pela taxa de retirada. A projeção soma ao patrimônio de hoje os rendimentos e os aportes, ano a ano, até a idade da aposentadoria." }
            {rsx! { form { key: "{form_key}", onsubmit: save,
                div { class: "fields",
                label { "Idade atual"
                    input { name: "current_age", inputmode: "numeric", autocomplete: "off", initial_value: "{fields.current_age}" }
                }
                label { "Idade em que quer se aposentar"
                    input { name: "retirement_age", inputmode: "numeric", autocomplete: "off", initial_value: "{fields.retirement_age}" }
                }
                label { "Renda mensal desejada, em reais de hoje"
                    input { name: "desired_monthly_income", inputmode: "decimal", autocomplete: "off", placeholder: "5.000,00", initial_value: "{fields.desired_monthly_income}" }
                }
                label { "Aporte mensal planejado"
                    input { name: "monthly_contribution", inputmode: "decimal", autocomplete: "off", placeholder: "1.000,00", initial_value: "{fields.monthly_contribution}" }
                }
                label { "Rentabilidade real anual esperada (%), acima da inflação"
                    input { name: "annual_real_return", inputmode: "decimal", autocomplete: "off", placeholder: "4", initial_value: "{fields.annual_real_return}" }
                }
                label { "Taxa de retirada (%) por ano"
                    input { name: "withdrawal_rate", inputmode: "decimal", autocomplete: "off", placeholder: "4", initial_value: "{fields.withdrawal_rate}" }
                }
                }
                div {
                    button { class: "pri", r#type: "submit", disabled: busy,
                        if busy { "Calculando…" } else { "Calcular" }
                    }
                }
            } }}
        }
    }
}

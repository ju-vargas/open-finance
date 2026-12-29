//! A tela Calendário (CL3): o gasto e o limite de cada dia do mês.

use app::{
    AccountFlowView, AppError, CalendarDayView, CalendarEventKind, CardPurchasesView, DayPhase,
    LimitPeriodView, MonthForecastView, MonthSummaryView, PerDayView, SpendableView,
};
use dioxus::prelude::*;
use rust_decimal::Decimal;

use crate::cards::{day_month, day_of_month};
use crate::chart::number;
use crate::home::{LimitSignal, Services};
use crate::sync::error_message;
use crate::today::{brl, long_date, month_name, month_short};
use crate::widgets::Amount;

const WEEKDAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DayStatus {
    Within,
    /// Quanto o gasto passou do maior entre o limite e zero (AV11).
    Over(String),
    /// O limite do dia era negativo (D8).
    Deficit(String),
    Unknown,
}

fn money(value: Decimal) -> String {
    let text = format!("{value:.2}");
    brl(&text).unwrap_or(text)
}

pub fn day_status(day: &CalendarDayView) -> DayStatus {
    let Some(limit) = day.limit.as_deref().map(number) else {
        return DayStatus::Unknown;
    };
    let over = number(&day.spent).saturating_sub(limit.max(Decimal::ZERO));
    if over > Decimal::ZERO {
        DayStatus::Over(money(over))
    } else if limit < Decimal::ZERO {
        DayStatus::Deficit(money(limit.abs()))
    } else {
        DayStatus::Within
    }
}

/// O limite nunca aparece negativo (D8).
pub fn limit_text(limit: Option<&str>) -> String {
    limit.map_or_else(|| "—".to_owned(), |l| money(number(l).max(Decimal::ZERO)))
}

pub fn day_label(day: &CalendarDayView) -> String {
    let limit = match (&day.limit, day.phase) {
        (None, _) => "sem limite registrado".to_owned(),
        (Some(l), DayPhase::Next) => format!("limite previsto {}", limit_text(Some(l))),
        (Some(l), _) => format!("limite {}", limit_text(Some(l))),
    };
    let status = match day_status(day) {
        DayStatus::Over(by) => format!(", passou {by}"),
        DayStatus::Deficit(by) => format!(", déficit de {by}"),
        DayStatus::Within | DayStatus::Unknown => String::new(),
    };
    format!(
        "{}: gasto {}, {limit}{status}{}",
        long_date(day.date),
        money(number(&day.spent)),
        day.events
            .iter()
            .map(|e| format!(", {} {}", e.description, money(number(&e.amount))))
            .collect::<String>()
    )
}

/// Os dias em semanas de domingo a sábado, com `None` fora do mês.
pub fn weeks(days: &[CalendarDayView]) -> Vec<Vec<Option<CalendarDayView>>> {
    let before = days.first().map_or(0, |d| {
        usize::from(d.date.weekday().number_days_from_sunday())
    });
    let mut cells = vec![None; before];
    cells.extend(days.iter().cloned().map(Some));
    cells
        .chunks(WEEKDAYS.len())
        .map(|week| {
            let mut week = week.to_vec();
            week.resize(WEEKDAYS.len(), None);
            week
        })
        .collect()
}

/// As linhas da caixa do mês que vem, cada uma com o seu sinal (CL5).
pub fn forecast_lines(f: &MonthForecastView) -> [(&'static str, String); 5] {
    let line = |label, value: &String| (label, money(number(value)));
    [
        line("Sobra deste mês", &f.starting_cash),
        line("+ Receita esperada", &f.income),
        line("− Fatura do cartão", &f.card_bills),
        line("− Contas fixas", &f.fixed_bills),
        line("− Aportes das caixinhas", &f.goal_contributions),
    ]
}

/// Entrada em verde e saída em vermelho (DC2). O sinal do rótulo diz o mesmo
/// a quem não distingue as cores.
pub fn flow_class(label: &str) -> &'static str {
    match label.chars().next() {
        Some('+') => "v in",
        Some('−') => "v out",
        _ => "v",
    }
}

pub fn period_text(p: &LimitPeriodView, days: usize) -> String {
    if p.first_day == 1 && usize::from(p.last_day) == days {
        "por dia".to_owned()
    } else if p.first_day == p.last_day {
        format!("no dia {}", p.first_day)
    } else {
        format!("por dia, do dia {} ao {}", p.first_day, p.last_day)
    }
}

pub fn forecast_note(month: &str) -> String {
    format!(
        "Previsão de {}: o limite de cada dia e o que cai nele, com o que você já cadastrou e já comprou.",
        month_name(month)
    )
}

pub fn summary_title(month: &str, is_current: bool) -> String {
    let until = if is_current { " até hoje" } else { "" };
    format!("Resumo de {}{until}", month_name(month))
}

/// Do saldo do começo do mês ao do fim, uma linha por tipo de movimento. Uma
/// linha sem valor não aparece (MD1).
pub fn account_lines(a: &AccountFlowView) -> Vec<(&'static str, String)> {
    let own = number(&a.own_transfers);
    let own_label = if own < Decimal::ZERO {
        "− Para outras contas suas"
    } else {
        "+ De outras contas suas"
    };
    let moves = [
        ("+ Entrou", number(&a.income)),
        ("+ Resgatado de investimentos", number(&a.redeemed)),
        ("− Débito e Pix", number(&a.everyday)),
        ("− Contas fixas e aportes", number(&a.committed)),
        ("− Fatura do cartão paga", number(&a.card_bills)),
        ("− Investido", number(&a.invested)),
        ("− Sacado", number(&a.withdrawn)),
        (own_label, own.abs()),
    ];
    std::iter::once(("Tinha no começo do mês", signed(number(&a.start))))
        .chain(
            moves
                .into_iter()
                .filter(|(_, value)| *value != Decimal::ZERO)
                .map(|(label, value)| (label, money(value))),
        )
        .collect()
}

fn signed(value: Decimal) -> String {
    if value < Decimal::ZERO {
        format!("− {}", money(value.abs()))
    } else {
        money(value)
    }
}

/// De quando são as compras e quando elas vencem, para o valor não parecer o
/// total da fatura (MD5).
pub fn purchases_label(c: &CardPurchasesView) -> String {
    let Some(period) = &c.period else {
        return c.card_name.clone();
    };
    let first = day_month(period.first);
    let days = match period.last {
        None => format!("desde {first}"),
        Some(last) if last == period.first => format!("de {first}"),
        Some(last) => format!("de {} a {}", day_of_month(period.first), day_month(last)),
    };
    format!(
        "{}, compras {days} (fatura que vence em {})",
        c.card_name,
        day_month(period.due)
    )
}

/// O débito e o crédito aparecem sempre; o dinheiro, só se houve gasto.
pub fn per_day_lines(p: &PerDayView) -> Vec<(&'static str, String)> {
    let mut lines = vec![
        ("No débito e no Pix", money(number(&p.account))),
        ("No cartão", money(number(&p.card))),
    ];
    if number(&p.wallet) > Decimal::ZERO {
        lines.push(("Em dinheiro", money(number(&p.wallet))));
    }
    lines
}

/// O valor da conta não é o que se pode gastar sem aperto (MD3).
pub fn spendable_note(s: &SpendableView) -> String {
    let lasts =
        "O dinheiro da conta precisa durar até a próxima receita. O ritmo seguro é o limite do dia";
    if s.cards.is_empty() {
        format!("{lasts}.")
    } else {
        format!(
            "{lasts}, que já conta com o débito e o crédito. Os valores não se somam: a fatura também sai da conta."
        )
    }
}

/// Quanto ainda dá para gastar em cada meio, e se já passou (MD3).
pub fn spendable_lines(s: &SpendableView) -> Vec<(String, String, bool)> {
    let left = |value: &str, over: &str| {
        let value = number(value);
        if value < Decimal::ZERO {
            (format!("{over} {}", money(value.abs())), true)
        } else {
            (money(value), false)
        }
    };
    let (text, is_over) = left(&s.account, "faltam");
    let account = ("Na conta, até o fim do mês".to_owned(), text, is_over);
    let cards = s.cards.iter().map(|c| {
        let last = c.closing.previous_day().unwrap_or(c.closing);
        let (text, is_over) = left(&c.left, "passou");
        (
            format!("No cartão ({}), até {}", c.card_name, day_month(last)),
            text,
            is_over,
        )
    });
    std::iter::once(account).chain(cards).collect()
}

pub fn over_limit_text(days: &[CalendarDayView]) -> String {
    let statuses: Vec<DayStatus> = days
        .iter()
        .filter(|d| d.phase != DayPhase::Next)
        .map(day_status)
        .filter(|s| *s != DayStatus::Unknown)
        .collect();
    let over = statuses
        .iter()
        .filter(|s| matches!(s, DayStatus::Over(_)))
        .count();
    match statuses.len() {
        0 => "Nenhum dia com limite registrado.".to_owned(),
        1 => format!("Passou do limite em {over} de 1 dia com limite registrado."),
        n => format!("Passou do limite em {over} de {n} dias com limite registrado."),
    }
}

#[component]
pub(crate) fn CalendarTab(services: Services, limit: LimitSignal) -> Element {
    let mut month = use_signal(|| None::<String>);
    let app = services.app.clone();
    let calendar = use_resource(move || {
        // Ler os sinais inscreve o recurso: outro mês, a virada do dia ou uma
        // sincronização nova releem o calendário.
        let _ = limit.read();
        let (app, month) = (app.clone(), month());
        async move {
            tokio::task::spawn_blocking(move || app.calendar(month.as_deref()))
                .await
                .unwrap_or(Err(AppError::StorageUnavailable))
        }
    });
    let view = match &*calendar.read() {
        None => return rsx! { p { class: "mut", "Carregando…" } },
        Some(Err(e)) => return rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some(Ok(view)) => view.clone(),
    };
    rsx! {
        div { class: "head",
            div {
                h1 { "Calendário" }
                if view.forecast.is_some() {
                    p { "O limite previsto para o mês que vem e as receitas, contas e faturas em cada dia." }
                } else {
                p { "Quanto foi gasto em cada dia e o limite que ele tinha. As contas fixas e os aportes que o app reconheceu não entram no gasto, porque o limite já os desconta. Os pagamentos de meses anteriores ao cadastro podem aparecer." }
                }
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
        div { class: "grid",
        if let Some(forecast) = view.forecast.clone() {
            ForecastBox { forecast, month: view.month.clone(), days: view.days.len() }
        }
        if let Some(summary) = view.summary.clone() {
            SummaryBox { summary, month: view.month.clone(), days: view.days.clone() }
        }
        section { class: "card c8",
            if view.forecast.is_some() {
                p { class: "note", {forecast_note(&view.month)} }
            }
            table { class: "calendar",
                thead {
                    tr {
                        for name in WEEKDAYS {
                            th { key: "{name}", scope: "col", {name} }
                        }
                    }
                }
                tbody {
                    for (i, week) in weeks(&view.days).into_iter().enumerate() {
                        tr { key: "{i}",
                            for (j, day) in week.into_iter().enumerate() {
                                if let Some(day) = day {
                                    DayCell { key: "{j}", day, is_forecast: view.forecast.is_some() }
                                } else {
                                    td { key: "{j}", class: "blank" }
                                }
                            }
                        }
                    }
                }
            }
            if view.forecast.is_none() {
            p { class: "note", "“—”: o app não tem o limite desse dia, porque ele não foi aberto ou ainda não guardava os limites. Os próximos dias, tracejados, mostram o limite previsto." }
            }
        }
        }
    }
}

#[component]
fn ForecastBox(forecast: MonthForecastView, month: String, days: usize) -> Element {
    let available = number(&forecast.available);
    rsx! {
        section { class: "card c4 forecast",
            h2 { "Limite previsto em {month_name(&month)}" }
            for p in forecast.periods.clone() {
                p { key: "{p.first_day}", class: "num", Amount { text: limit_text(Some(&p.limit)) } }
                p { class: "mut", {period_text(&p, days)} }
            }
            ul { class: "rows",
                for (label, value) in forecast_lines(&forecast) {
                    li { key: "{label}",
                        span { class: "m", {label} }
                        span { class: flow_class(label), {value} }
                    }
                }
                li {
                    if available < Decimal::ZERO {
                        b { class: "m bad-t", "Falta" }
                        b { class: "v bad-t", {money(available.abs())} }
                    } else {
                        b { class: "m", "= Para gastar em {days} dias" }
                        b { class: "v", {money(available)} }
                    }
                }
            }
            if forecast.is_held_back {
                p { class: "note", "O limite guarda uma parte desse valor para os dias do mês seguinte antes da próxima receita, ou para as contas dele." }
            }
            p { class: "note", "A sobra supõe que você gaste o limite de cada dia até o fim deste mês. Compras novas no cartão ainda vão entrar." }
        }
    }
}

#[component]
fn SummaryBox(summary: MonthSummaryView, month: String, days: Vec<CalendarDayView>) -> Element {
    let is_current = summary.spendable.is_some();
    rsx! {
        section { class: "card c4 forecast",
            h2 { {summary_title(&month, is_current)} }
            p { class: "mut", "Gasto do dia a dia, em média por dia" }
            ul { class: "rows",
                for (label, value) in per_day_lines(&summary.per_day) {
                    SummaryRow { key: "{label}", label, value }
                }
            }
            h2 { class: "gap-top", "Na conta" }
            ul { class: "rows",
                for (label, value) in account_lines(&summary.account) {
                    SummaryRow { key: "{label}", label, value }
                }
                li {
                    b { class: "m", if is_current { "= Tem hoje" } else { "= Tinha no fim do mês" } }
                    b { class: "v", {signed(number(&summary.account.end))} }
                }
            }
            h2 { class: "gap-top", "No cartão" }
            if summary.card.is_empty() {
                p { class: "mut", "Nenhuma compra no cartão." }
            }
            ul { class: "rows",
                for (i, c) in summary.card.iter().enumerate() {
                    SummaryRow { key: "{i}", label: purchases_label(c), value: money(number(&c.amount)) }
                }
            }
            if number(&summary.wallet) > Decimal::ZERO {
                p { class: "note", "Em dinheiro, da carteira: {money(number(&summary.wallet))}." }
            }
            if let Some(left) = &summary.spendable {
                h2 { class: "gap-top", "Ainda dá para gastar" }
                ul { class: "rows",
                    for (label, value, is_over) in spendable_lines(left) {
                        SummaryRow { key: "{label}", label, value, is_over }
                    }
                }
                p { class: "note", {spendable_note(left)} }
            }
            p { class: "note", {over_limit_text(&days)} }
            if let Some(since) = summary.since {
                p { class: "note", "As transações importadas começam em {day_month(since)}, então o resumo não tem o mês inteiro." }
            }
            p { class: "note", "O saldo do começo do mês é calculado a partir do de hoje, com as transações importadas." }
        }
    }
}

#[component]
fn SummaryRow(label: String, value: String, #[props(default)] is_over: bool) -> Element {
    rsx! {
        li {
            span { class: "m", {label.clone()} }
            span { class: if is_over { "v bad-t" } else { flow_class(&label) }, {value} }
        }
    }
}

#[component]
fn DayCell(day: CalendarDayView, is_forecast: bool) -> Element {
    let status = day_status(&day);
    let phase = match day.phase {
        DayPhase::Past => "",
        DayPhase::Today => "today",
        DayPhase::Next => "next",
    };
    let over = if matches!(status, DayStatus::Over(_)) {
        "over"
    } else {
        ""
    };
    let spent = number(&day.spent);
    let limit = limit_text(day.limit.as_deref());
    rsx! {
        td { class: "{phase} {over}", title: day_label(&day),
            span {
                "{day.date.day()}"
                if day.phase == DayPhase::Today { " · hoje" }
            }
            for (i, e) in day.events.iter().enumerate() {
                small {
                    key: "{i}",
                    class: if e.kind == CalendarEventKind::Income { "event in" } else { "event" },
                    {e.description.clone()}
                    b {
                        if e.kind == CalendarEventKind::Income { "+ " } else { "− " }
                        {money(number(&e.amount)).trim_start_matches("R$ ").to_owned()}
                    }
                }
            }
            if day.phase != DayPhase::Next || spent > Decimal::ZERO {
                b { {money(spent)} }
            }
            small {
                if is_forecast { "{limit}" } else if day.phase == DayPhase::Next { "previsto {limit}" } else { "limite {limit}" }
            }
            match status {
                DayStatus::Over(by) => rsx! { small { class: "bad-t", "passou {by}" } },
                DayStatus::Deficit(by) => rsx! { small { class: "bad-t", "déficit {by}" } },
                DayStatus::Within | DayStatus::Unknown => rsx! {},
            }
        }
    }
}

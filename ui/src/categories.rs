//! A tela Categorias (DV1–DV7, VS1, VS2, VS4, PI2): o mapa dos gastos, o mês a
//! mês, a lista de gastos e a comparação com a média.

use app::{AppError, CategoryExpenseView, CategorySpendingView, PaidWithView, SpendingHistoryView};
use dioxus::prelude::*;
use rust_decimal::Decimal;

use crate::category_picker::{CategoryPicker, row_key, use_category_names};
use crate::category_rules::CategoryRules;
use crate::chart::{Tile, number, percent_label, share, total, treemap};
use crate::home::{LimitSignal, Services};
use crate::note::{NoteEditor, titled};
use crate::sync::error_message;
use crate::today::{capitalized, month_name, month_short, reais};
use crate::widgets::{Amount, Glyph, Icon};

/// Uma linha como a aba a mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryLine {
    pub name: String,
    pub total: String,
    pub detail: String,
    /// Acima de 1,2 × a média (D12): a linha fica destacada e diz isso em
    /// texto, não só pela cor.
    pub above: bool,
}

pub fn category_line(view: &CategorySpendingView) -> CategoryLine {
    let mut parts = Vec::new();
    match (&view.average, view.percent_of_average) {
        (None, _) => parts.push("Sem histórico".to_owned()),
        (Some(average), Some(percent)) => {
            parts.push(format!("Média {}", reais(average)));
            parts.push(format!("{percent}% da média"));
        }
        (Some(average), None) => {
            parts.push(format!("Média {}", reais(average)));
            parts.push("sem gasto nos meses anteriores".to_owned());
        }
    }
    if view.above_average {
        parts.push("acima da média".to_owned());
    }
    CategoryLine {
        name: view.name.clone(),
        total: reais(&view.month_total),
        detail: parts.join(" · "),
        above: view.above_average,
    }
}

/// O traço da média, a barra e o texto de uma categoria na comparação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparisonLine {
    pub line: CategoryLine,
    /// De 0 a 100, na mesma escala em todas as linhas.
    pub width: Decimal,
    pub average_at: Option<Decimal>,
    /// "105% da média", "Sem histórico" ou "sem gasto nos meses anteriores".
    pub short: String,
}

pub fn comparison_lines(list: &[CategorySpendingView]) -> Vec<ComparisonLine> {
    let scale = list
        .iter()
        .flat_map(|v| {
            [
                Some(number(&v.month_total)),
                v.average.as_deref().map(number),
            ]
        })
        .flatten()
        .max()
        .unwrap_or(Decimal::ZERO);
    list.iter()
        .map(|v| ComparisonLine {
            line: category_line(v),
            width: share(number(&v.month_total), scale),
            average_at: v.average.as_deref().map(|a| share(number(a), scale)),
            short: match (&v.average, v.percent_of_average) {
                (None, _) => "Sem histórico".to_owned(),
                (Some(_), Some(percent)) => format!("{percent}% da média"),
                (Some(_), None) => "sem gasto nos meses anteriores".to_owned(),
            },
        })
        .collect()
}

/// A cor e o ícone de uma categoria (VS4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub color: &'static str,
    pub icon: Icon,
}

/// Partes de palavras, em português e em inglês, já em minúsculas. A primeira
/// linha que bate vale.
const LOOKS: [(&[&str], Look); 6] = [
    (
        &["mercado", "grocer", "supermarket"],
        Look {
            color: "#a9cdf0",
            icon: Icon::Cart,
        },
    ),
    (
        &[
            "aliment",
            "restaurante",
            "delivery",
            "eating",
            "food",
            "bares",
            "padaria",
        ],
        Look {
            color: "#f6d58a",
            icon: Icon::Fork,
        },
    ),
    (
        &[
            "transport",
            "combust",
            "taxi",
            "ride",
            "gas station",
            "parking",
            "estacionamento",
            "automotive",
            "veículo",
        ],
        Look {
            color: "#a8dfbe",
            icon: Icon::Car,
        },
    ),
    (
        &[
            "lazer",
            "entret",
            "entertain",
            "leisure",
            "cinema",
            "ticket",
            "viage",
            "travel",
        ],
        Look {
            color: "#cbc1f2",
            icon: Icon::Ticket,
        },
    ),
    (
        &[
            "saúde", "saude", "health", "pharmac", "farm", "hospital", "dentist",
        ],
        Look {
            color: "#f4bfa9",
            icon: Icon::Heart,
        },
    ),
    (
        &["vestu", "cloth", "roupa"],
        Look {
            color: "#a5dbe1",
            icon: Icon::Shirt,
        },
    ),
];

/// Para as categorias sem palavra conhecida: tons fora dos de cima.
const OTHER_COLORS: [&str; 5] = ["#e3c7b0", "#c9d6a3", "#efbfd3", "#b9c4d6", "#d8d2c4"];

pub fn category_look(name: &str) -> Look {
    let name = name.trim().to_lowercase();
    LOOKS
        .iter()
        .find(|(words, _)| words.iter().any(|w| name.contains(w)))
        .map_or_else(
            || {
                let sum = name.bytes().fold(0u8, u8::wrapping_add);
                let slot = usize::from(sum).checked_rem(OTHER_COLORS.len());
                Look {
                    color: slot
                        .and_then(|i| OTHER_COLORS.get(i))
                        .copied()
                        .unwrap_or("#d8d2c4"),
                    icon: Icon::Grid,
                }
            },
            |(_, look)| *look,
        )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapTile {
    pub name: String,
    pub tile: Tile,
    pub percent: String,
    /// "Mercado: R$ 920,00 · 36,8%".
    pub label: String,
    pub look: Look,
}

/// As categorias de um mês do histórico, da maior para a menor.
pub fn month_tiles(history: &SpendingHistoryView, month: usize) -> Vec<MapTile> {
    let values = month_values(history, month);
    let sum = total(values.iter().copied());
    treemap(&values)
        .into_iter()
        .filter_map(|tile| {
            let name = history.categories.get(tile.index)?.name.clone();
            let value = *values.get(tile.index)?;
            let percent = percent_label(value, sum);
            Some(MapTile {
                label: format!("{name}: {} · {percent}", reais(&format!("{value:.2}"))),
                look: category_look(&name),
                name,
                tile,
                percent,
            })
        })
        .collect()
}

fn month_values(history: &SpendingHistoryView, month: usize) -> Vec<Decimal> {
    history
        .categories
        .iter()
        .map(|c| c.totals.get(month).map_or(Decimal::ZERO, |t| number(t)))
        .collect()
}

pub fn month_total(history: &SpendingHistoryView, month: usize) -> String {
    let sum = total(month_values(history, month));
    reais(&format!("{sum:.2}"))
}

/// O débito e o crédito aparecem sempre; o dinheiro, só se houve gasto (DC1).
/// `None` num mês sem nenhum gasto.
pub fn paid_with_lines<'a>(
    parts: impl IntoIterator<Item = &'a PaidWithView>,
) -> Option<Vec<(&'static str, String)>> {
    let parts: Vec<&PaidWithView> = parts.into_iter().collect();
    let sum = |value: fn(&PaidWithView) -> &str| total(parts.iter().map(|p| number(value(p))));
    let account = sum(|p| &p.account);
    let card = sum(|p| &p.card);
    let wallet = sum(|p| &p.wallet);
    if [account, card, wallet].iter().all(Decimal::is_zero) {
        return None;
    }
    let shown = |value: Decimal| reais(&format!("{value:.2}"));
    let mut lines = vec![
        ("No débito e no Pix", shown(account)),
        ("No crédito", shown(card)),
    ];
    if !wallet.is_zero() {
        lines.push(("Em dinheiro", shown(wallet)));
    }
    Some(lines)
}

/// "9 gastos em dezembro, R$ 920,00 no total". Num mês seguinte, são as
/// parcelas já conhecidas (PI2).
pub fn expenses_summary(count: usize, month: &str, total: &str, upcoming: bool) -> String {
    let what = match (upcoming, count) {
        (false, 1) => "gasto",
        (false, _) => "gastos",
        (true, 1) => "parcela",
        (true, _) => "parcelas",
    };
    format!(
        "{count} {what} em {}, {} no total",
        month_name(month),
        reais(total)
    )
}

/// "R$ 920,00" sem os centavos, para o topo de uma coluna: "920". Zero é "–".
pub fn column_label(total: &str) -> String {
    let value = number(total).round();
    if value.is_zero() && number(total).is_zero() {
        return "–".to_owned();
    }
    reais(&format!("{value:.2}"))
        .trim_start_matches("R$ ")
        .trim_end_matches(",00")
        .to_owned()
}

// ---------- a tela ----------

type HistoryResource = Resource<Result<SpendingHistoryView, AppError>>;

#[component]
pub(crate) fn CategoriesTab(services: Services, limit: LimitSignal) -> Element {
    let history: HistoryResource = {
        let app = services.app.clone();
        use_resource(move || {
            // Ler o sinal inscreve o recurso: ele roda de novo quando o limite muda.
            let _ = limit.read();
            let app = app.clone();
            async move {
                tokio::task::spawn_blocking(move || app.spending_history())
                    .await
                    .unwrap_or(Err(AppError::StorageUnavailable))
            }
        })
    };
    let mut month = use_signal(|| None::<usize>);
    let data = match &*history.read() {
        None => None,
        Some(Ok(h)) => Some(Ok(h.clone())),
        Some(Err(e)) => Some(Err(*e)),
    };
    let months = match &data {
        Some(Ok(h)) => h.months.clone(),
        _ => Vec::new(),
    };
    // Sem escolha, o mês atual.
    let this_month = match &data {
        Some(Ok(h)) => h.current,
        _ => 0,
    };
    let current = month.read().unwrap_or(this_month);
    rsx! {
        div { class: "head",
            div {
                h1 { "Categorias" }
                p { "Clique numa categoria para ver os gastos dela." }
            }
            div { class: "seg", role: "group", aria_label: "Mês",
                for (i, m) in months.iter().enumerate() {
                    button {
                        key: "{m}",
                        aria_pressed: i == current,
                        title: month_name(m),
                        class: if i > this_month { "next" } else { "" },
                        onclick: move |_| month.set(Some(i)),
                        {month_short(m)}
                    }
                }
            }
        }
        match data {
            None => rsx! { p { class: "mut", "Carregando…" } },
            Some(Err(e)) => rsx! { p { class: "bad-t", {error_message(e)} } },
            Some(Ok(h)) => rsx! { MonthView { services: services.clone(), limit, history: h, month: current } },
        }
        CategoryRules { services, limit }
    }
}

#[component]
fn MonthView(
    services: Services,
    limit: LimitSignal,
    history: SpendingHistoryView,
    month: usize,
) -> Element {
    let mut chosen = use_signal(|| None::<String>);
    let tiles = month_tiles(&history, month);
    let key = history.months.get(month).cloned().unwrap_or_default();
    // A escolhida, se ainda tem gasto neste mês; senão, a maior.
    let selected = chosen
        .read()
        .as_ref()
        .filter(|name| tiles.iter().any(|t| t.name == **name))
        .cloned()
        .or_else(|| tiles.first().map(|t| t.name.clone()));
    let month_sum = month_total(&history, month);
    let current_month = history
        .months
        .get(history.current)
        .cloned()
        .unwrap_or_default();
    let upcoming = month > history.current;
    // Num mês seguinte só há parcelas do cartão, e o texto da tela já diz isso.
    let paid_with = (!upcoming)
        .then(|| {
            paid_with_lines(
                history
                    .categories
                    .iter()
                    .filter_map(|c| c.paid_with.get(month)),
            )
        })
        .flatten();
    let comparison = comparison_lines(&history.comparison);
    rsx! {
        div { class: "grid eq",
            section { class: "card c8 map-card",
                p { class: "num", Amount { text: month_sum } }
                if let Some(lines) = paid_with {
                    PaidWith { lines }
                }
                if upcoming {
                    p { class: "mut", "Só as parcelas do cartão que o banco já informa. Compras novas e contas fixas não entram." }
                }
                if tiles.is_empty() {
                    p { class: "mut",
                        if upcoming { "Nenhuma parcela conhecida em {month_name(&key)}." } else { "Nenhum gasto em {month_name(&key)}." }
                    }
                } else {
                    div { class: "map",
                        for t in tiles.clone() {
                            button {
                                key: "{t.name}",
                                aria_pressed: selected.as_ref() == Some(&t.name),
                                aria_label: "{t.label}",
                                title: "{t.label}",
                                style: "left: {t.tile.left}%; top: {t.tile.top}%; width: calc({t.tile.width}% - 4px); height: calc({t.tile.height}% - 4px); background: {t.look.color}",
                                onclick: {
                                    let name = t.name.clone();
                                    move |_| chosen.set(Some(name.clone()))
                                },
                                b { {t.name.clone()} }
                                span { {t.percent.clone()} }
                                Glyph { icon: t.look.icon }
                            }
                        }
                    }
                }
            }
            if let Some(name) = selected {
                CategoryDetail { history: history.clone(), month, name: name.clone() }
                CategoryExpenses { services, limit, name, month: key, upcoming }
            }
            if !comparison.is_empty() {
                section { class: "card c12",
                    h2 { "{capitalized(&month_name(&current_month))} e a média dos 3 meses anteriores" }
                    p { class: "mut", "O traço é a média. Em vermelho, as categorias acima de 120% dela." }
                    div { class: "cmps",
                        for c in comparison {
                            div {
                                key: "{c.line.name}",
                                class: if c.line.above { "cmp up" } else { "cmp" },
                                title: "{c.line.name}: {c.line.detail}",
                                span { {c.line.name.clone()} }
                                span { class: "t", "aria-hidden": "true",
                                    i { style: "width: {c.width}%" }
                                    if let Some(at) = c.average_at {
                                        u { style: "left: {at}%" }
                                    }
                                }
                                b { {c.line.total.clone()} }
                                small { {c.short.clone()} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PaidWith(lines: Vec<(&'static str, String)>) -> Element {
    rsx! {
        ul { class: "paid-with",
            for (label, value) in lines {
                li { key: "{label}",
                    span { class: "mut", {label} }
                    b { {value} }
                }
            }
        }
    }
}

/// O valor da categoria no mês e todos os meses em colunas (VS2, PI2).
#[component]
fn CategoryDetail(history: SpendingHistoryView, month: usize, name: String) -> Element {
    let category = history.categories.iter().find(|c| c.name == name);
    let totals = category.map(|c| c.totals.clone()).unwrap_or_default();
    let paid_with = category
        .filter(|_| month <= history.current)
        .and_then(|c| paid_with_lines(c.paid_with.get(month)));
    let value = totals.get(month).cloned().unwrap_or_default();
    let highest = totals
        .iter()
        .map(|t| number(t))
        .max()
        .unwrap_or(Decimal::ZERO);
    let month_sum = total(month_values(&history, month));
    let shown_month = history.months.get(month).cloned().unwrap_or_default();
    let current = history
        .months
        .get(history.current)
        .cloned()
        .unwrap_or_default();
    let line = history
        .comparison
        .iter()
        .find(|c| c.name == name)
        .map(category_line);
    let columns: Vec<(String, String, Decimal)> = history
        .months
        .iter()
        .zip(&totals)
        .map(|(m, t)| (m.clone(), t.clone(), share(number(t), highest)))
        .collect();
    rsx! {
        section { class: "card c4 detail",
            div {
                h2 { {name.clone()} }
                p { class: "num", Amount { text: reais(&value) } }
                small {
                    "{percent_label(number(&value), month_sum)} "
                    if month > history.current { "das parcelas de " } else { "do gasto de " }
                    "{month_name(&shown_month)}"
                }
            }
            if let Some(lines) = paid_with {
                PaidWith { lines }
            }
            div { class: "cols",
                for (i, (m, t, height)) in columns.into_iter().enumerate() {
                    div {
                        key: "{m}",
                        class: if i == month { "now" } else if i > history.current { "next" } else { "" },
                        title: "{month_name(&m)}: {reais(&t)}",
                        span { {column_label(&t)} }
                        div { class: "col", i { style: "height: {height}%" } }
                        span { class: "mut", {month_short(&m)} }
                    }
                }
            }
            if let Some(line) = line {
                p { class: if line.above { "bad-t" } else { "mut" },
                    "{capitalized(&month_name(&current))}: {line.detail}"
                }
            }
        }
    }
}

/// Os gastos, ou as parcelas, que somam o total da categoria no mês (VS1, PI2).
#[component]
fn CategoryExpenses(
    services: Services,
    limit: LimitSignal,
    name: ReadSignal<String>,
    month: ReadSignal<String>,
    upcoming: bool,
) -> Element {
    let app = services.app.clone();
    let names = use_category_names(services.clone(), limit);
    let expenses = use_resource(move || {
        // Ler os sinais inscreve o recurso: outra categoria, outro mês ou
        // outro valor do dia releem a lista.
        let _ = limit.read();
        let (app, name, month) = (app.clone(), name(), month());
        async move {
            let list = {
                let (name, month) = (name.clone(), month.clone());
                tokio::task::spawn_blocking(move || app.category_expenses(&name, &month))
                    .await
                    .unwrap_or(Err(AppError::StorageUnavailable))
            };
            (name, month, list)
        }
    });
    let body = match &*expenses.read() {
        // A resposta de outra escolha não aparece com o título desta.
        Some((n, m, _)) if *n != name() || *m != month() => {
            rsx! { p { class: "mut", "Carregando…" } }
        }
        None => rsx! { p { class: "mut", "Carregando…" } },
        Some((_, _, Err(e))) => rsx! { p { class: "bad-t", {error_message(*e)} } },
        Some((_, _, Ok(list))) => {
            let sum = total(list.iter().map(|e| number(&e.amount)));
            let summary = expenses_summary(list.len(), &month(), &format!("{sum:.2}"), upcoming);
            let list: Vec<CategoryExpenseView> = list.clone();
            rsx! {
                p { class: "mut", {summary} }
                ul { class: "rows",
                    for (i, e) in list.into_iter().enumerate() {
                        li { key: "{row_key(e.expense.as_ref(), i)}",
                            span { class: "day", {e.day.map(|d| d.to_string()).unwrap_or_default()} }
                            div { class: "m",
                                {titled(e.description.as_deref(), e.note.as_deref())}
                                if let Some(expense) = e.expense {
                                    div {
                                        NoteEditor {
                                            services: services.clone(),
                                            limit,
                                            expense: expense.clone(),
                                            current: e.note,
                                        }
                                        CategoryPicker {
                                            services: services.clone(),
                                            limit,
                                            expense,
                                            rule_name: e.rule_name,
                                            has_own_category: e.has_own_category,
                                            current: name(),
                                            names: names(),
                                        }
                                    }
                                }
                            }
                            span { class: "v", {reais(&e.amount)} }
                        }
                    }
                }
            }
        }
    };
    rsx! {
        section { class: "card c12",
            h2 { if upcoming { "Parcelas em {name}" } else { "Gastos em {name}" } }
            {body}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(
        total: &str,
        average: Option<&str>,
        percent: Option<u64>,
        above: bool,
    ) -> CategorySpendingView {
        CategorySpendingView {
            name: "Mercado".into(),
            month_total: total.into(),
            average: average.map(str::to_owned),
            percent_of_average: percent,
            above_average: above,
        }
    }

    #[test]
    fn a_normal_row_shows_the_average_and_percent() {
        assert_eq!(
            category_line(&view("540.00", Some("600.00"), Some(90), false)),
            CategoryLine {
                name: "Mercado".into(),
                total: "R$ 540,00".into(),
                detail: "Média R$ 600,00 · 90% da média".into(),
                above: false,
            }
        );
    }

    #[test]
    fn an_above_row_says_so_in_words() {
        let line = category_line(&view("1234.50", Some("600.00"), Some(206), true));
        assert_eq!(line.total, "R$ 1.234,50");
        assert_eq!(
            line.detail,
            "Média R$ 600,00 · 206% da média · acima da média"
        );
        assert!(line.above);
    }

    #[test]
    fn no_history_reads_sem_historico() {
        let line = category_line(&view("50.00", None, None, false));
        assert_eq!(line.detail, "Sem histórico");
        assert!(!line.above);
    }

    #[test]
    fn zero_average_with_spending_reads_no_spending_before() {
        let line = category_line(&view("10.00", Some("0.00"), None, true));
        assert_eq!(
            line.detail,
            "Média R$ 0,00 · sem gasto nos meses anteriores · acima da média"
        );
        assert!(line.above);
    }

    // ---------- o mapa e a comparação (VS2, VS4) ----------

    fn history() -> SpendingHistoryView {
        let c = |name: &str, totals: [&str; 2]| app::CategoryHistoryView {
            name: name.into(),
            totals: totals.map(str::to_owned).to_vec(),
            paid_with: vec![],
        };
        SpendingHistoryView {
            months: vec!["2026-11".into(), "2026-12".into()],
            current: 1,
            categories: vec![
                c("Lazer", ["0.00", "250.00"]),
                c("Mercado", ["100.00", "750.00"]),
            ],
            comparison: vec![],
        }
    }

    #[test]
    fn the_map_shows_the_month_from_the_biggest() {
        let labels = |m| -> Vec<String> {
            month_tiles(&history(), m)
                .into_iter()
                .map(|t| t.label)
                .collect()
        };
        assert_eq!(
            labels(1),
            ["Mercado: R$ 750,00 · 75,0%", "Lazer: R$ 250,00 · 25,0%"]
        );
        assert_eq!(labels(0), ["Mercado: R$ 100,00 · 100,0%"]);
        assert!(labels(9).is_empty());
        assert_eq!(month_total(&history(), 1), "R$ 1.000,00");
    }

    #[test]
    fn debit_and_credit_always_show_and_cash_only_when_used() {
        let paid = |account: &str, card: &str, wallet: &str| PaidWithView {
            account: account.into(),
            card: card.into(),
            wallet: wallet.into(),
        };
        let (food, fun) = (paid("40.00", "20.50", "0.00"), paid("0.00", "9.50", "0.00"));
        assert_eq!(
            paid_with_lines([&food, &fun]),
            Some(vec![
                ("No débito e no Pix", "R$ 40,00".to_owned()),
                ("No crédito", "R$ 30,00".to_owned())
            ])
        );
        assert_eq!(
            paid_with_lines([&fun, &paid("0.00", "0.00", "5.00")]),
            Some(vec![
                ("No débito e no Pix", "R$ 0,00".to_owned()),
                ("No crédito", "R$ 9,50".to_owned()),
                ("Em dinheiro", "R$ 5,00".to_owned())
            ])
        );
        assert_eq!(paid_with_lines([&paid("0.00", "0.00", "0.00")]), None);
        assert_eq!(paid_with_lines([]), None);
    }

    #[test]
    fn known_words_choose_the_look_in_both_languages() {
        for (name, icon) in [
            ("Mercado", Icon::Cart),
            ("Groceries", Icon::Cart),
            ("Alimentação", Icon::Fork),
            ("Eating out", Icon::Fork),
            ("Taxi and ride-hailing", Icon::Car),
            ("SAÚDE", Icon::Heart),
            ("Clothing", Icon::Shirt),
            ("Lazer", Icon::Ticket),
            ("Qualquer outra", Icon::Grid),
        ] {
            assert_eq!(category_look(name).icon, icon, "{name}");
        }
        assert_eq!(category_look("Pets"), category_look(" pets "));
    }

    #[test]
    fn the_comparison_uses_one_scale_for_every_bar() {
        let lines = comparison_lines(&[
            view("500.00", Some("1000.00"), Some(50), false),
            view("250.00", None, None, false),
            view("100.00", Some("0.00"), None, true),
        ]);
        let seen: Vec<_> = lines
            .iter()
            .map(|l| {
                let at = l.average_at.map(|a| a.to_string());
                (l.width.to_string(), at, l.short.as_str())
            })
            .collect();
        assert_eq!(
            seen,
            [
                ("50".into(), Some("100".into()), "50% da média"),
                ("25".into(), None, "Sem histórico"),
                (
                    "10".into(),
                    Some("0".into()),
                    "sem gasto nos meses anteriores"
                ),
            ]
        );
    }

    #[test]
    fn the_columns_and_the_list_have_short_texts() {
        assert_eq!(column_label("1234.40"), "1.234");
        assert_eq!(column_label("0.00"), "–");
        assert_eq!(column_label("0.30"), "0");
        assert_eq!(
            expenses_summary(1, "2026-12", "9.90", false),
            "1 gasto em dezembro, R$ 9,90 no total"
        );
        assert_eq!(
            expenses_summary(2, "2026-11", "9.90", false),
            "2 gastos em novembro, R$ 9,90 no total"
        );
        assert_eq!(
            expenses_summary(1, "2027-01", "9.90", true),
            "1 parcela em janeiro, R$ 9,90 no total"
        );
        assert_eq!(
            expenses_summary(2, "2027-01", "9.90", true),
            "2 parcelas em janeiro, R$ 9,90 no total"
        );
    }
}

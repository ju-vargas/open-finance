//! O gráfico das parcelas do cartão, até a última (BC13).

use app::{InstallmentPurchaseView, InstallmentScheduleView};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::Date;

use crate::chart::{number, share};
use crate::today::{brl, month_name};

/// "jan". Com o ano em janeiro e na primeira coluna: "jan 27".
pub fn month_label(date: Date, is_first: bool) -> String {
    let name: String = month_name(&date.to_string()).chars().take(3).collect();
    if is_first || date.month() == time::Month::January {
        format!("{name} {:02}", date.year().rem_euclid(100))
    } else {
        name
    }
}

/// "R$ 1.235", sem os centavos.
pub fn whole_reais(text: &str) -> String {
    let rounded = number(text).round_dp(0);
    let shown = brl(&format!("{rounded:.2}")).unwrap_or_default();
    shown.strip_suffix(",00").unwrap_or(&shown).to_owned()
}

/// "Até mar 27 · faltam R$ 800,00".
pub fn purchase_note(purchase: &InstallmentPurchaseView) -> String {
    let until = month_label(purchase.last_due, true);
    if number(&purchase.remaining) == Decimal::ZERO {
        format!("Última parcela já lançada, na fatura de {until}")
    } else {
        format!(
            "Até {until} · faltam {}",
            brl(&purchase.remaining).unwrap_or_default()
        )
    }
}

/// Seis cores que se distinguem lado a lado, também para quem não vê todas.
const COLORS: [&str; 6] = [
    "#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17",
];
const OTHER_INSTALLMENTS: &str = "#8a8f9c";
const OTHER_PURCHASES: &str = "#d5d7de";

/// A cor de cada compra: as com mais a pagar têm a sua, e as outras dividem a
/// mesma (BC14).
pub fn purchase_colors(purchases: &[InstallmentPurchaseView]) -> Vec<&'static str> {
    let mut order: Vec<usize> = (0..purchases.len()).collect();
    order.sort_by_key(|i| {
        std::cmp::Reverse(
            purchases
                .get(*i)
                .map_or(Decimal::ZERO, |p| number(&p.remaining)),
        )
    });
    (0..purchases.len())
        .map(|i| {
            order
                .iter()
                .position(|o| *o == i)
                .and_then(|rank| COLORS.get(rank).copied())
                .unwrap_or(OTHER_INSTALLMENTS)
        })
        .collect()
}

/// Um pedaço da coluna de uma fatura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub name: String,
    pub amount: Decimal,
    pub color: &'static str,
}

impl Segment {
    fn tooltip(&self) -> String {
        let amount = brl(&format!("{:.2}", self.amount)).unwrap_or_default();
        format!("{}: {amount}", self.name)
    }
}

/// Os pedaços da fatura `bill`, de baixo para cima: as compras com cor, as
/// outras parcelas e as outras compras. A soma é o total da fatura.
pub fn bill_segments(schedule: &InstallmentScheduleView, bill: usize) -> Vec<Segment> {
    let Some(b) = schedule.bills.get(bill) else {
        return Vec::new();
    };
    let mut rest = number(&b.installments);
    let mut segments = Vec::new();
    for color in COLORS {
        for (p, c) in schedule
            .purchases
            .iter()
            .zip(purchase_colors(&schedule.purchases))
        {
            let Some(Some((amount, _))) = p.installments.get(bill).filter(|_| c == color) else {
                continue;
            };
            let amount = number(amount);
            rest = rest.saturating_sub(amount);
            segments.push(Segment {
                name: p.name.clone(),
                amount,
                color,
            });
        }
    }
    segments.push(Segment {
        name: "Outras parcelas".into(),
        amount: rest,
        color: OTHER_INSTALLMENTS,
    });
    segments.push(Segment {
        name: "Outras compras".into(),
        amount: number(&b.other),
        color: OTHER_PURCHASES,
    });
    segments.retain(|s| s.amount > Decimal::ZERO);
    segments
}

/// O valor da parcela que ainda pesa: a última conhecida.
fn monthly(purchase: &InstallmentPurchaseView) -> String {
    purchase
        .installments
        .iter()
        .flatten()
        .last()
        .and_then(|(amount, _)| brl(amount))
        .unwrap_or_default()
}

#[component]
pub(crate) fn InstallmentChart(schedule: InstallmentScheduleView) -> Element {
    let top = schedule
        .bills
        .iter()
        .map(|b| number(&b.total))
        .max()
        .unwrap_or(Decimal::ZERO);
    let has_forecast = schedule
        .purchases
        .iter()
        .any(|p| p.installments.iter().flatten().any(|(_, f)| *f));
    let columns: Vec<_> = schedule
        .bills
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let segments = bill_segments(&schedule, i);
            (
                month_label(b.due, i == 0),
                b.is_open,
                whole_reais(&b.total),
                segments,
            )
        })
        .collect();
    let has = |color| {
        columns
            .iter()
            .any(|(_, _, _, s)| s.iter().any(|s| s.color == color))
    };
    let (has_rest, has_other) = (has(OTHER_INSTALLMENTS), has(OTHER_PURCHASES));
    let colors = purchase_colors(&schedule.purchases);
    rsx! {
        div {
            p { class: "mut", "Pelo mês em que a fatura vence, até a última parcela. As próximas faturas ainda vão receber compras novas." }
            div { class: "plan-scroll", tabindex: "0", role: "region", aria_label: "Compras em cada fatura",
                div { class: "plan",
                    for (i, (label, is_open, total, segments)) in columns.into_iter().enumerate() {
                        div { key: "{i}", class: if is_open { "now" },
                            div { class: "bill-stack",
                                small { {total} }
                                // De cima para baixo na tela.
                                for (j, s) in segments.into_iter().rev().enumerate() {
                                    i {
                                        key: "{j}",
                                        title: "{s.tooltip()}",
                                        style: "height: {share(s.amount, top)}%; background: {s.color}",
                                    }
                                }
                            }
                            span {
                                {label}
                                if is_open { small { "aberta" } }
                            }
                        }
                    }
                }
            }
            ul { class: "rows plan-key",
                for (i, (p, color)) in schedule.purchases.iter().zip(colors).enumerate() {
                    li { key: "{i}",
                        i { style: "background: {color}" }
                        span { class: "m",
                            {p.name.clone()}
                            p { {purchase_note(p)} }
                        }
                        span { class: "v", "{monthly(p)} por mês" }
                    }
                }
                if has_rest {
                    li {
                        i { style: "background: {OTHER_INSTALLMENTS}" }
                        span { class: "m", "Outras parcelas" p { "As menores desta lista e as que já acabaram" } }
                    }
                }
                if has_other {
                    li {
                        i { style: "background: {OTHER_PURCHASES}" }
                        span { class: "m", "Outras compras" p { "O que não é parcela" } }
                    }
                }
            }
            if has_forecast {
                p { class: "note", "As últimas parcelas que o banco ainda não informou são previstas pelo número da parcela." }
            }
        }
    }
}

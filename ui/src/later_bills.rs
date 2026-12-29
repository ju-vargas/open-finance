//! As próximas faturas numa lista só (CD1), e o aviso de quando nada cabe no
//! cartão (CD2).

use std::collections::BTreeMap;

use app::{CardBudgetView, CardView};
use dioxus::prelude::*;
use rust_decimal::Decimal;
use time::Date;

use crate::card_budget::month_and_year;
use crate::chart::{number, share};
use crate::today::money;
use crate::widgets::Meter;

const SHOWN_BILLS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillItem {
    pub name: String,
    pub amount: Decimal,
    /// O banco ainda não a informou (BC13).
    pub is_forecast: bool,
}

/// As faturas de todos os cartões que vencem num mês.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterBill {
    /// AAAA-MM.
    pub month: String,
    pub used: Decimal,
    /// `None` sem orçamento. Negativo se passou dele.
    pub room: Option<Decimal>,
    /// As parcelas, da maior para a menor.
    pub items: Vec<BillItem>,
    /// O resto de `used`: compras de um cartão com outras datas.
    pub other: Decimal,
}

fn reais(value: Decimal) -> String {
    money(&format!("{value:.2}"))
}

fn month_key(date: Date) -> String {
    format!("{:04}-{:02}", date.year(), u8::from(date.month()))
}

fn installments_by_month(cards: &[CardView]) -> BTreeMap<String, Vec<BillItem>> {
    let mut months: BTreeMap<String, Vec<BillItem>> = BTreeMap::new();
    for schedule in cards.iter().filter_map(|c| c.schedule.as_ref()) {
        let later = schedule
            .bills
            .iter()
            .enumerate()
            .skip_while(|(_, b)| !b.is_open)
            .skip(1);
        for (i, bill) in later {
            let items = months.entry(month_key(bill.due)).or_default();
            for purchase in &schedule.purchases {
                if let Some(Some((amount, is_forecast))) = purchase.installments.get(i) {
                    items.push(BillItem {
                        name: purchase.name.clone(),
                        amount: number(amount),
                        is_forecast: *is_forecast,
                    });
                }
            }
        }
    }
    months
}

fn sum(items: &[BillItem]) -> Decimal {
    items
        .iter()
        .fold(Decimal::ZERO, |total, i| total.saturating_add(i.amount))
}

/// As faturas depois da aberta, com o que cada uma já tem.
pub fn later_bills(cards: &[CardView], budget: Option<&CardBudgetView>) -> Vec<LaterBill> {
    let mut installments = installments_by_month(cards);
    let mut bills: Vec<LaterBill> = match budget {
        // A primeira do orçamento é a aberta, mostrada à parte.
        Some(budget) => budget
            .bills
            .iter()
            .skip(1)
            .map(|b| LaterBill {
                month: b.month.clone(),
                used: number(&b.used),
                room: Some(number(&b.room)),
                items: installments.remove(&b.month).unwrap_or_default(),
                other: Decimal::ZERO,
            })
            .collect(),
        None => installments
            .into_iter()
            .take(SHOWN_BILLS)
            .map(|(month, items)| LaterBill {
                month,
                used: sum(&items),
                room: None,
                items,
                other: Decimal::ZERO,
            })
            .collect(),
    };
    for bill in &mut bills {
        bill.items
            .sort_by(|a, b| (b.amount, &a.name).cmp(&(a.amount, &b.name)));
        bill.other = bill.used.saturating_sub(sum(&bill.items));
    }
    bills
}

/// "R$ 490,00 de R$ 1.000,00", e quanto ainda cabe, com o alerta se passou.
/// Se nada cabe em mês nenhum, só o valor: o aviso é um só (CD2).
pub fn bill_texts(bill: &LaterBill, per_bill: Option<Decimal>) -> (String, Option<(String, bool)>) {
    let used = reais(bill.used);
    let fits = per_bill.filter(|p| *p > Decimal::ZERO);
    let Some((per_bill, room)) = fits.zip(bill.room) else {
        return (used, None);
    };
    let note = if room < Decimal::ZERO {
        (format!("Passa {} do que cabe", reais(room.abs())), true)
    } else {
        (format!("Ainda cabem {}", reais(room)), false)
    };
    (format!("{used} de {}", reais(per_bill)), Some(note))
}

pub fn items_note(bill: &LaterBill) -> String {
    match bill.items.len() {
        0 => "Nenhuma parcela".to_owned(),
        1 => "1 parcela".to_owned(),
        n => format!("{n} parcelas"),
    }
}

/// Por que nada cabe no cartão. `None` se algo cabe.
pub fn shortfall_message(budget: &CardBudgetView) -> Option<String> {
    let per_bill = number(&budget.per_bill);
    if per_bill > Decimal::ZERO {
        return None;
    }
    let off_card = number(&budget.off_card);
    let (name, amount) = [
        ("as contas fixas", number(&budget.fixed_bills)),
        (
            "os aportes nas caixinhas",
            number(&budget.goal_contributions),
        ),
        ("o gasto médio fora do cartão", off_card),
    ]
    .into_iter()
    .max_by_key(|(_, amount)| *amount)?;
    let hint = if amount == off_card {
        " Se ele tem um gasto grande que não vai acontecer de novo, marque \"Não se repete\" na lista de gastos, mais abaixo."
    } else {
        ""
    };
    Some(format!(
        "Nenhuma compra no cartão cabe no seu mês: faltam {} por mês para pagar o que já sai fora dele. O que mais pesa é {name}, de {}.{hint}",
        reais(per_bill.abs()),
        reais(amount)
    ))
}

#[component]
pub(crate) fn LaterBills(cards: Vec<CardView>, budget: Option<CardBudgetView>) -> Element {
    let bills = later_bills(&cards, budget.as_ref());
    let per_bill = budget.as_ref().map(|b| number(&b.per_bill));
    let shortfall = budget.as_ref().and_then(shortfall_message);
    let has_forecast = bills
        .iter()
        .flat_map(|b| &b.items)
        .any(|item| item.is_forecast);
    rsx! {
        section { class: "card c12",
            h2 { "Próximas faturas" }
            if let Some(text) = &shortfall {
                p { class: "warning gap", role: "status", {text.clone()} }
            } else if let Some(per_bill) = per_bill {
                p { class: "mut gap", "Cabem {reais(per_bill)} por fatura, já com as parcelas, sem apertar os meses seguintes." }
            } else {
                p { class: "mut gap", "Cadastre as suas receitas para ver quanto cabe em cada uma." }
            }
            if bills.is_empty() {
                p { class: "mut", "Nenhuma parcela nas próximas faturas." }
            }
            for bill in bills {
                BillLine { key: "{bill.month}", bill: bill.clone(), per_bill }
            }
            if has_forecast {
                p { class: "note", "\"Prevista\" é a parcela que o banco ainda não informou: o app a deduz pelo número da última." }
            }
        }
    }
}

#[component]
fn BillLine(bill: LaterBill, per_bill: Option<Decimal>) -> Element {
    let (value, note) = bill_texts(&bill, per_bill);
    let is_over = note.as_ref().is_some_and(|(_, is_over)| *is_over);
    rsx! {
        details { class: "kind bill-line",
            summary {
                span { class: "m",
                    {month_and_year(&bill.month)}
                    small { {items_note(&bill)} }
                }
                span { class: "used",
                    b { {value} }
                    if let Some((text, _)) = &note {
                        small { class: if is_over { "bad-t" }, {text.clone()} }
                    }
                    if let Some(per_bill) = per_bill.filter(|_| note.is_some()) {
                        Meter { percent: share(bill.used, per_bill), bad: is_over }
                    }
                }
            }
            ul { class: "rows",
                for (i, item) in bill.items.iter().enumerate() {
                    li { key: "{i}",
                        span { class: "m",
                            {item.name.clone()}
                            if item.is_forecast {
                                p { "Prevista" }
                            }
                        }
                        span { class: "v", {reais(item.amount)} }
                    }
                }
                if bill.other > Decimal::ZERO {
                    li {
                        span { class: "m", "Outras compras" }
                        span { class: "v", {reais(bill.other)} }
                    }
                }
            }
        }
    }
}

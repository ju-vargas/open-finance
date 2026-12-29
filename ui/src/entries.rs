//! Valores digitados, ids de envio e a composição do limite (UI14-UI17).

use std::str::FromStr;

use app::LimitBreakdownView;
use rust_decimal::Decimal;
use time::{Date, Month};

use crate::goals::day_text;
use crate::recovery::RandomUnavailable;
use crate::today::{brl, is_zero_amount};

pub(crate) fn digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Inteiros com ponto de milhar: o primeiro grupo com 1 a 3 dígitos, os
/// outros com 3. Devolve os dígitos sem os pontos.
fn grouped(s: &str) -> Option<String> {
    let mut groups = s.split('.');
    let first = groups.next()?;
    if !digits(first) || first.len() > 3 {
        return None;
    }
    let mut out = first.to_owned();
    for group in groups {
        if !digits(group) || group.len() != 3 {
            return None;
        }
        out.push_str(group);
    }
    Some(out)
}

/// "1.234,56", "1234,56", "R$ 50" ou "12.5" (UI14). Sem sinal: a tela só
/// pede valores positivos ou zero.
pub fn parse_amount(text: &str) -> Option<Decimal> {
    let text = text.trim();
    let text = text.strip_prefix("R$").map_or(text, str::trim_start);
    if text.is_empty()
        || !text
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    {
        return None;
    }
    let (units, cents) = match text.split_once(',') {
        Some((units, cents)) => {
            if cents.contains(',') || cents.contains('.') || !digits(cents) || cents.len() > 2 {
                return None;
            }
            let units = if units.contains('.') {
                grouped(units)?
            } else if digits(units) {
                units.to_owned()
            } else {
                return None;
            };
            (units, cents.to_owned())
        }
        None => match text.split_once('.') {
            // Um ponto com 1 ou 2 dígitos no fim separa os centavos.
            Some((units, cents)) if digits(units) && digits(cents) && cents.len() <= 2 => {
                (units.to_owned(), cents.to_owned())
            }
            Some(_) => (grouped(text)?, String::new()),
            None => (text.to_owned(), String::new()),
        },
    };
    let normalized = if cents.is_empty() {
        units
    } else {
        format!("{units}.{cents}")
    };
    Decimal::from_str(&normalized).ok()
}

/// Um valor guardado, para preencher um campo: "1.234,50", sem o "R$ ".
pub fn amount_field(text: &str) -> String {
    brl(text)
        .map(|t| t.trim_start_matches("R$ ").to_owned())
        .unwrap_or_default()
}

/// As categorias que o formulário de gasto em dinheiro oferece (VS9).
pub const CASH_CATEGORIES: [&str; 6] = [
    "Mercado",
    "Alimentação",
    "Transporte",
    "Lazer",
    "Saúde",
    "Outros",
];

/// A categoria digitada em "Outra…" vale sobre o botão marcado (VS9).
pub fn cash_category(chosen: &str, other: &str) -> String {
    let other = other.trim();
    if other.is_empty() { chosen } else { other }.to_owned()
}

/// Um UUID v4 para o envio de um formulário (UI15).
pub fn new_entry_id() -> Result<String, RandomUnavailable> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| RandomUnavailable)?;
    if let Some(b) = bytes.get_mut(6) {
        *b = (*b & 0x0f) | 0x40;
    }
    if let Some(b) = bytes.get_mut(8) {
        *b = (*b & 0x3f) | 0x80;
    }
    let mut id = String::with_capacity(36);
    for (i, b) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            id.push('-');
        }
        id.push_str(&format!("{b:02x}"));
    }
    Ok(id)
}

/// O valor de um `input type="date"`: AAAA-MM-DD.
pub fn parse_date(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    if !(digits(year) && digits(month) && digits(day)) {
        return None;
    }
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreakdownLine {
    pub label: &'static str,
    pub value: String,
    pub note: Option<String>,
}

fn money(text: &str) -> String {
    brl(text).unwrap_or_else(|| "—".to_owned())
}

/// As linhas do "Como esse valor é calculado" (UI17).
pub fn breakdown_lines(view: &LimitBreakdownView) -> Vec<BreakdownLine> {
    let same = |a: &str, b: &str| match (Decimal::from_str(a), Decimal::from_str(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    let mut notes = Vec::new();
    if !same(&view.balance, &view.day_base) {
        notes.push(format!("agora {}", money(&view.balance)));
    }
    if !is_zero_amount(&view.wallet) {
        notes.push(format!("inclui {} na carteira", money(&view.wallet)));
    }
    let first_note = (!notes.is_empty()).then(|| notes.join("; "));
    let days = if view.remaining_days == 1 {
        "1 dia".to_owned()
    } else {
        format!("{} dias", view.remaining_days)
    };
    let mut lines = vec![
        BreakdownLine {
            label: "Saldo no começo do dia",
            value: money(&view.day_base),
            note: first_note,
        },
        BreakdownLine {
            label: "+ Receitas a receber",
            value: money(&view.pending_income),
            note: None,
        },
        BreakdownLine {
            label: "− Faturas do cartão",
            value: money(view.card_bills.as_deref().unwrap_or("0")),
            note: None,
        },
        BreakdownLine {
            label: "− Contas fixas a pagar",
            value: money(&view.pending_fixed_bills),
            note: None,
        },
        BreakdownLine {
            label: "− Aportes das caixinhas",
            value: money(&view.pending_goal_contributions),
            note: None,
        },
        BreakdownLine {
            label: "÷ Dias restantes, contando hoje",
            value: days,
            note: None,
        },
        BreakdownLine {
            label: "= Limite de hoje",
            value: money(&view.today_limit),
            note: None,
        },
    ];
    if view.card_bills.is_none() {
        // Sem as datas do cartão, as faturas já saíram do saldo (BC9).
        lines.remove(2);
    }
    lines
}

/// Até quando a conta vai (BC9, PD1), e quanto do mês que vem já é do cartão.
pub fn horizon_notes(view: &LimitBreakdownView) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(before) = &view.before_income {
        notes.push(format!(
            "Conta até {}, a véspera da receita “{}”: o dinheiro precisa durar até lá.",
            day_text(&before.until),
            before.income
        ));
    }
    let Some(two) = &view.two_months else {
        return notes;
    };
    if view.before_income.is_none() {
        let (valid, other) = if two.until_next_month {
            ("do mês que vem", "deste mês")
        } else {
            ("deste mês", "do mês que vem")
        };
        notes.push(format!(
            "Conta até o fim {valid}, o menor dos dois cálculos. Até o fim {other}, daria {} por dia.",
            money(&two.other_limit)
        ));
    }
    if !is_zero_amount(&two.next_month_bills) {
        notes.push(format!(
            "Das receitas do mês que vem ({}), {} já estão comprometidos com o cartão.",
            money(&two.next_month_income),
            money(&two.next_month_bills)
        ));
    }
    notes
}

/// As partes marcadas na prévia do salário (SL1). `None` se as marcas não
/// batem com os depósitos ou um valor não pode ser lido.
pub fn salary_parts(
    found: &[app::SalaryDepositView],
    keep: &[bool],
) -> Option<Vec<app::SalaryPart>> {
    if found.len() != keep.len() {
        return None;
    }
    found
        .iter()
        .zip(keep)
        .filter(|(_, keep)| **keep)
        .map(|(deposit, _)| {
            Some(app::SalaryPart {
                amount: Decimal::from_str(&deposit.amount).ok()?,
                day: deposit.day,
            })
        })
        .collect()
}

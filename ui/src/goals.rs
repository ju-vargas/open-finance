//! Prazos, dias, rendimentos e rótulos das telas de caixinhas, contas fixas
//! e empates (UI19–UI22), e das sugestões de conta fixa (UI24).

use std::str::FromStr;

use app::{GoalCandidateKind, GoalCandidateView, SavingsBoxStatusView, SuggestedFixedBillView};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use time::{Date, Month};

use crate::entries::digits;
use crate::today::brl;

/// O valor de um `input type="month"` (AAAA-MM): o prazo vence no último dia
/// desse mês (UI20).
pub fn parse_month(text: &str) -> Option<Date> {
    let (year, month) = text.split_once('-')?;
    if year.len() != 4 || month.len() != 2 || !digits(year) || !digits(month) {
        return None;
    }
    let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
    let year: i32 = year.parse().ok()?;
    let last = time::util::days_in_month(month, year);
    Date::from_calendar_date(year, month, last).ok()
}

/// "2027-06-30" → "06/2027".
pub fn deadline_text(deadline: &str) -> String {
    match deadline.get(0..4).zip(deadline.get(5..7)) {
        Some((year, month)) if deadline.len() == 10 => format!("{month}/{year}"),
        _ => deadline.to_owned(),
    }
}

/// "2026-12-20" → "20/12/2026".
pub fn day_text(date: &str) -> String {
    match (date.get(0..4), date.get(5..7), date.get(8..10)) {
        (Some(year), Some(month), Some(day)) if date.len() == 10 => {
            format!("{day}/{month}/{year}")
        }
        _ => date.to_owned(),
    }
}

/// "2027-06-30" → "2027-06", para preencher o formulário.
pub fn deadline_month(deadline: &str) -> String {
    match deadline.get(0..7) {
        Some(month) if deadline.len() == 10 => month.to_owned(),
        _ => String::new(),
    }
}

/// Dia fora de 1 a 31, ou que não é número.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDay;

/// Dia opcional: vazio é `None`; fora de 1 a 31 é erro.
pub fn parse_day(text: &str) -> Result<Option<u8>, InvalidDay> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u8>() {
        Ok(day) if (1..=31).contains(&day) => Ok(Some(day)),
        _ => Err(InvalidDay),
    }
}

/// "Perdeu" vira rendimento negativo (G14). O valor digitado não tem sinal.
pub fn signed_yield(amount: Decimal, lost: bool) -> Decimal {
    let mut signed = amount;
    signed.set_sign_negative(lost);
    signed
}

pub fn status_label(status: SavingsBoxStatusView) -> &'static str {
    match status {
        SavingsBoxStatusView::InProgress => "em andamento",
        SavingsBoxStatusView::FulfilledThisMonth => "aporte do mês cumprido",
        SavingsBoxStatusView::DeadlinePassed => "prazo vencido",
        SavingsBoxStatusView::Concluded => "concluída",
    }
}

/// Quanto da meta já foi guardado, de 0 a 100, arredondado para baixo: 100
/// só quando a meta foi atingida (NB5).
pub fn progress_percent(saved: &str, goal: &str) -> u8 {
    let (Ok(saved), Ok(goal)) = (Decimal::from_str(saved), Decimal::from_str(goal)) else {
        return 0;
    };
    saved
        .checked_mul(Decimal::ONE_HUNDRED)
        .and_then(|v| v.checked_div(goal))
        .map(|v| v.floor().clamp(Decimal::ZERO, Decimal::ONE_HUNDRED))
        .and_then(|v| v.to_u8())
        .unwrap_or(0)
}

/// O que o botão do candidato faz (UI22).
pub fn candidate_label(candidate: &GoalCandidateView) -> String {
    match candidate.kind {
        GoalCandidateKind::FixedBill => format!("Conta {}", candidate.name),
        GoalCandidateKind::Contribution => format!("Aporte em {}", candidate.name),
        GoalCandidateKind::Withdrawal => format!("Resgate de {}", candidate.name),
    }
}

/// "R$ 142,86, por volta do dia 20, há 3 meses seguidos" (UI24).
pub fn suggestion_detail(s: &SuggestedFixedBillView) -> String {
    let amount = brl(&s.amount).unwrap_or_default();
    format!(
        "{amount}, por volta do dia {}, há {} meses seguidos",
        s.day, s.months
    )
}

/// A situação da caixinha, ou o aporte perdido, que pede atenção (AV8).
pub fn box_status_text(status: SavingsBoxStatusView, missed: bool) -> &'static str {
    if missed {
        "aporte do mês perdido"
    } else {
        status_label(status)
    }
}

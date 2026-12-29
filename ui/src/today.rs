//! A tela "Quanto posso gastar hoje?": valores em reais, o estado da tela e
//! a espera até a virada do dia (UI12, UI13).

use std::time::Duration;

use std::str::FromStr;

use app::TodayLimitView;
use rust_decimal::Decimal;
use time::{Date, PrimitiveDateTime, Weekday};

use crate::chart::{number, share};

const DAY_SECONDS: u64 = 86_400;

/// Um valor do `TodayLimitView`, lido do texto: sinal, inteiros e centavos.
struct Amount {
    negative: bool,
    units: String,
    cents: String,
}

impl Amount {
    fn parse(text: &str) -> Option<Self> {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (units, fraction) = match rest.split_once('.') {
            Some((u, f)) => (u, f),
            None => (rest, ""),
        };
        let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        if units.is_empty() || !digits(units) || !digits(fraction) || fraction.len() > 2 {
            return None;
        }
        if rest.contains('.') && fraction.is_empty() {
            return None;
        }
        let mut cents = fraction.to_owned();
        while cents.len() < 2 {
            cents.push('0');
        }
        Some(Self {
            negative,
            units: units.to_owned(),
            cents,
        })
    }

    fn is_zero(&self) -> bool {
        self.units
            .chars()
            .chain(self.cents.chars())
            .all(|c| c == '0')
    }

    fn is_negative(&self) -> bool {
        self.negative && !self.is_zero()
    }

    fn decimal(&self) -> Option<Decimal> {
        let sign = if self.negative { "-" } else { "" };
        Decimal::from_str(&format!("{sign}{}.{}", self.units, self.cents)).ok()
    }

    fn brl(&self, with_sign: bool) -> String {
        let mut grouped = String::new();
        let count = self.units.chars().count();
        for (i, c) in self.units.chars().enumerate() {
            let left = count.saturating_sub(i);
            if i > 0 && left % 3 == 0 {
                grouped.push('.');
            }
            grouped.push(c);
        }
        let sign = if with_sign && self.is_negative() {
            "-"
        } else {
            ""
        };
        format!("{sign}R$ {grouped},{}", self.cents)
    }
}

/// O texto é um valor igual a zero (ou não é um valor).
pub(crate) fn is_zero_amount(text: &str) -> bool {
    Amount::parse(text).is_none_or(|a| a.is_zero())
}

/// "R$ 1.234,50"; `None` se o texto não for um valor.
pub fn brl(text: &str) -> Option<String> {
    Amount::parse(text).map(|a| a.brl(true))
}

/// Como `brl`, vazio se o texto não for um valor.
pub(crate) fn money(text: &str) -> String {
    brl(text).unwrap_or_default()
}

/// Como `brl`, o próprio texto se ele não for um valor.
pub(crate) fn reais(text: &str) -> String {
    brl(text).unwrap_or_else(|| text.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TodayState {
    Normal {
        available: String,
        limit: String,
        spent: String,
    },
    /// Não sobra nada hoje: a tela mostra R$ 0,00 e a causa (D8, UI25).
    NothingLeft {
        limit: String,
        spent: String,
        /// O limite de hoje já nasce negativo: as contas e os aportes do mês
        /// passam do saldo.
        deficit: Option<String>,
        /// O gasto de hoje passou do maior entre o limite e zero (AV11).
        over: Option<String>,
    },
    /// Nada sincronizado desde que o app abriu e nenhum valor ainda.
    NoData,
    Unreadable,
}

/// `synced`: houve uma sincronização bem-sucedida desde que o app abriu.
pub fn today_state(view: &TodayLimitView, synced: bool) -> TodayState {
    let parsed = (
        Amount::parse(&view.limit),
        Amount::parse(&view.spent),
        Amount::parse(&view.remaining),
        Amount::parse(&view.available_to_spend),
    );
    let (Some(limit), Some(spent), Some(remaining), Some(available)) = parsed else {
        return TodayState::Unreadable;
    };
    if remaining.is_negative() {
        let (Some(limit_value), Some(spent_value)) = (limit.decimal(), spent.decimal()) else {
            return TodayState::Unreadable;
        };
        let over = spent_value
            .checked_sub(limit_value.max(Decimal::ZERO))
            .filter(|o| o.is_sign_positive() && !o.is_zero())
            .and_then(|o| brl(&o.round_dp(2).to_string()));
        return TodayState::NothingLeft {
            limit: limit.brl(true),
            spent: spent.brl(true),
            deficit: limit.is_negative().then(|| limit.brl(false)),
            over,
        };
    }
    if !synced && limit.is_zero() && spent.is_zero() {
        return TodayState::NoData;
    }
    TodayState::Normal {
        available: available.brl(true),
        limit: limit.brl(true),
        spent: spent.brl(true),
    }
}

/// A barra do gasto de hoje (VS7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    /// O gasto dentro do limite, de 0 a 100.
    pub percent: Decimal,
    /// Não sobra nada: o gasto passou do limite, ou o limite é negativo.
    pub over: bool,
}

pub fn usage(view: &TodayLimitView) -> Usage {
    let (limit, spent) = (number(&view.limit), number(&view.spent));
    let over = spent > limit;
    let percent = if over && spent > Decimal::ZERO {
        Decimal::ONE_HUNDRED
    } else {
        share(spent, limit)
    };
    Usage { percent, over }
}

const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// "2026-12" → "dezembro". Um texto fora do formato volta como veio.
pub fn month_name(month: &str) -> String {
    month
        .get(5..7)
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.checked_sub(1)?))
        .map_or_else(|| month.to_owned(), |name| (*name).to_owned())
}

/// "dezembro" → "Dezembro", para o começo de uma frase.
pub fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// "2026-12" → "Dez".
pub fn month_short(month: &str) -> String {
    capitalized(&month_name(month).chars().take(3).collect::<String>())
}

/// "domingo, 20/12/2026".
pub fn long_date(date: Date) -> String {
    let weekday = match date.weekday() {
        Weekday::Monday => "segunda-feira",
        Weekday::Tuesday => "terça-feira",
        Weekday::Wednesday => "quarta-feira",
        Weekday::Thursday => "quinta-feira",
        Weekday::Friday => "sexta-feira",
        Weekday::Saturday => "sábado",
        Weekday::Sunday => "domingo",
    };
    format!(
        "{weekday}, {:02}/{:02}/{}",
        date.day(),
        u8::from(date.month()),
        date.year()
    )
}

/// Quanto esperar a partir da hora local para passar da meia-noite, com 1
/// segundo de folga. Num dia com mudança de horário, a espera erra por uma
/// hora; quem chama recalcula ao acordar e espera de novo, se preciso.
pub fn until_midnight(local: PrimitiveDateTime) -> Duration {
    let elapsed = u64::from(local.hour())
        .saturating_mul(3_600)
        .saturating_add(u64::from(local.minute()).saturating_mul(60))
        .saturating_add(u64::from(local.second()));
    Duration::from_secs(DAY_SECONDS.saturating_sub(elapsed).saturating_add(1))
}

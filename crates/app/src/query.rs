use daily_limit::{DayLimit, Money};
use rust_decimal::Decimal;
use serde::Serialize;

/// "Quanto posso gastar hoje?", pronto para a interface. Valores em texto com
/// 2 casas, para não perder precisão no caminho. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct TodayLimitView {
    /// Data local, AAAA-MM-DD.
    pub date: String,
    pub limit: String,
    pub spent: String,
    /// Limite − gasto; pode ser negativo (D8).
    pub remaining: String,
    /// O que a interface mostra: o restante, ou 0 se ele for negativo (D8).
    pub available_to_spend: String,
}

impl TodayLimitView {
    pub(crate) fn of(day: &DayLimit) -> Self {
        let remaining = day.remaining().amount();
        Self {
            date: day.date().to_string(),
            limit: cents(day.limit()),
            spent: cents(day.spent()),
            remaining: format!("{remaining:.2}"),
            available_to_spend: format!("{:.2}", remaining.max(Decimal::ZERO)),
        }
    }
}

fn cents(money: Money) -> String {
    format!("{:.2}", money.amount())
}

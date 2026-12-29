#![allow(dead_code, clippy::unwrap_used)]

use goals::{
    FixedBill, FixedBillDetails, FixedBillId, Money, SavingsBox, SavingsBoxDetails, SavingsBoxId,
    TransactionId, YearMonth,
};
use rust_decimal::Decimal;
use time::macros::{date, datetime};
use time::{Date, Month, OffsetDateTime};

pub const TODAY: Date = date!(2026 - 12 - 20);
/// Dia de criação das caixinhas dos testes, antes dos aportes do mês (SL5).
pub const START_OF_MONTH: Date = date!(2026 - 12 - 01);
pub const NOW: OffsetDateTime = datetime!(2026-12-20 12:00 -3);

pub fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

pub fn december() -> YearMonth {
    YearMonth::new(2026, Month::December)
}

pub fn january() -> YearMonth {
    YearMonth::new(2027, Month::January)
}

pub fn box_id(s: &str) -> SavingsBoxId {
    SavingsBoxId::new(s).unwrap()
}

pub fn bill_id(s: &str) -> FixedBillId {
    FixedBillId::new(s).unwrap()
}

pub fn tx(s: &str) -> TransactionId {
    TransactionId::new(s).unwrap()
}

pub fn details<'a>(goal: Decimal, deadline: Date) -> SavingsBoxDetails<'a> {
    SavingsBoxDetails {
        name: "Viagem",
        goal: brl(goal),
        deadline,
        contribution_day: None,
        match_keyword: None,
    }
}

/// Caixinha de R$ 1.200,00 até junho de 2027, começando do zero em 1º de
/// dezembro: 7 meses contando os dois (dez a jun), aporte de R$ 171,43.
pub fn trip_box() -> SavingsBox {
    SavingsBox::create(
        box_id("viagem"),
        details(Decimal::new(1200, 0), date!(2027 - 06 - 30)),
        brl(Decimal::ZERO),
        START_OF_MONTH,
        NOW,
    )
    .unwrap()
}

pub fn bill_details<'a>(amount: Decimal, due_day: u8) -> FixedBillDetails<'a> {
    FixedBillDetails {
        description: "Aluguel",
        amount: brl(amount),
        due_day,
        match_keyword: None,
    }
}

pub fn rent() -> FixedBill {
    FixedBill::register(
        bill_id("aluguel"),
        bill_details(Decimal::new(2000, 0), 5),
        NOW,
    )
    .unwrap()
}

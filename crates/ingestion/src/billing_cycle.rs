//! Value Object **BillingCycle**: quando a fatura de um cartão fecha e vence.

use time::{Date, Month};

use crate::error::IngestionError;

/// As datas de uma fatura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillDates {
    pub closing: Date,
    pub due: Date,
}

/// Os dias de fechamento e de vencimento, iguais todo mês (BC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillingCycle {
    closing_day: u8,
    due_day: u8,
}

/// Um dia que o mês não tem vale o último.
fn day_in(year: i32, month: Month, day: u8) -> Result<Date, IngestionError> {
    Date::from_calendar_date(year, month, day.min(month.length(year)))
        .map_err(|_| IngestionError::Overflow)
}

fn next_month(date: Date) -> Result<(i32, Month), IngestionError> {
    let month = date.month().next();
    let year = if month == Month::January {
        date.year().checked_add(1).ok_or(IngestionError::Overflow)?
    } else {
        date.year()
    };
    Ok((year, month))
}

fn previous_month(date: Date) -> Result<(i32, Month), IngestionError> {
    let month = date.month().previous();
    let year = if month == Month::December {
        date.year().checked_sub(1).ok_or(IngestionError::Overflow)?
    } else {
        date.year()
    };
    Ok((year, month))
}

impl BillingCycle {
    pub fn new(closing_day: u8, due_day: u8) -> Result<Self, IngestionError> {
        let valid = 1..=31;
        if !valid.contains(&closing_day) || !valid.contains(&due_day) || closing_day == due_day {
            return Err(IngestionError::InvalidBillingCycle);
        }
        Ok(Self {
            closing_day,
            due_day,
        })
    }

    pub fn closing_day(&self) -> u8 {
        self.closing_day
    }

    pub fn due_day(&self) -> u8 {
        self.due_day
    }

    /// A fatura em que cai uma compra. A do dia do fechamento já é da
    /// seguinte (BC3).
    pub fn bill_of(&self, purchase: Date) -> Result<BillDates, IngestionError> {
        let this_month = day_in(purchase.year(), purchase.month(), self.closing_day)?;
        let closing = if purchase < this_month {
            this_month
        } else {
            let (year, month) = next_month(purchase)?;
            day_in(year, month, self.closing_day)?
        };
        let (year, month) = if self.due_day > self.closing_day {
            (closing.year(), closing.month())
        } else {
            next_month(closing)?
        };
        Ok(BillDates {
            closing,
            due: day_in(year, month, self.due_day)?,
        })
    }

    /// O último fechamento até `day`: as compras desde ele são da fatura
    /// aberta.
    pub fn last_closing(&self, day: Date) -> Result<Date, IngestionError> {
        let this_month = day_in(day.year(), day.month(), self.closing_day)?;
        if this_month <= day {
            return Ok(this_month);
        }
        let (year, month) = previous_month(day)?;
        day_in(year, month, self.closing_day)
    }
}

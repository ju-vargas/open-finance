//! O relógio real: a data de hoje em America/Sao_Paulo pela base de fusos
//! (D3, UI1).

use std::fmt;

use app::Clock;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};

const ZONE: &str = "America/Sao_Paulo";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockError {
    /// A base de fusos não tem America/Sao_Paulo.
    TimeZoneMissing,
}

impl fmt::Display for ClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("fuso de São Paulo indisponível")
    }
}

impl std::error::Error for ClockError {}

pub struct SystemClock {
    zone: TimeZone,
}

impl SystemClock {
    /// Lê o fuso uma vez: se faltar, o app avisa ao abrir em vez de errar a
    /// data em silêncio.
    pub fn new() -> Result<Self, ClockError> {
        let zone = jiff::tz::db()
            .get(ZONE)
            .map_err(|_| ClockError::TimeZoneMissing)?;
        Ok(Self { zone })
    }

    /// A data em São Paulo no instante dado.
    pub fn date_at(&self, instant: OffsetDateTime) -> Date {
        self.local_at(instant).date()
    }

    /// A data e a hora em São Paulo no instante dado.
    pub fn local_at(&self, instant: OffsetDateTime) -> PrimitiveDateTime {
        self.zoned(instant)
            .unwrap_or_else(|| brasilia_standard_time(instant))
    }

    fn zoned(&self, instant: OffsetDateTime) -> Option<PrimitiveDateTime> {
        let timestamp = Timestamp::from_nanosecond(instant.unix_timestamp_nanos()).ok()?;
        let local = self.zone.to_datetime(timestamp);
        let month = Month::try_from(u8::try_from(local.month()).ok()?).ok()?;
        let day = u8::try_from(local.day()).ok()?;
        let date = Date::from_calendar_date(i32::from(local.year()), month, day).ok()?;
        let time = Time::from_hms(
            u8::try_from(local.hour()).ok()?,
            u8::try_from(local.minute()).ok()?,
            u8::try_from(local.second()).ok()?,
        )
        .ok()?;
        Some(PrimitiveDateTime::new(date, time))
    }
}

/// Reserva para um instante fora do alcance da base de fusos: o horário de
/// Brasília sem horário de verão.
fn brasilia_standard_time(instant: OffsetDateTime) -> PrimitiveDateTime {
    let local = UtcOffset::from_hms(-3, 0, 0)
        .ok()
        .and_then(|offset| instant.checked_to_offset(offset))
        .unwrap_or(instant);
    PrimitiveDateTime::new(local.date(), local.time())
}

impl Clock for SystemClock {
    fn today(&self) -> Date {
        self.date_at(self.now())
    }

    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn date_of(&self, instant: OffsetDateTime) -> Date {
        self.date_at(instant)
    }

    fn local_time_of(&self, instant: OffsetDateTime) -> PrimitiveDateTime {
        SystemClock::local_at(self, instant)
    }
}

use time::{Date, OffsetDateTime, PrimitiveDateTime};

/// O relógio é uma porta: o adaptador real dá a data local (America/Sao_Paulo,
/// D3) e os testes usam um relógio manual.
pub trait Clock {
    fn today(&self) -> Date;
    fn now(&self) -> OffsetDateTime;

    /// A data local de um instante. O relógio real a dá em São Paulo; sem
    /// fuso, é a data do próprio instante.
    fn date_of(&self, instant: OffsetDateTime) -> Date {
        instant.date()
    }

    /// A data e a hora locais de um instante, como `date_of` (AI11).
    fn local_time_of(&self, instant: OffsetDateTime) -> PrimitiveDateTime {
        PrimitiveDateTime::new(instant.date(), instant.time())
    }
}

use time::{Date, Month};

/// Mês de um ano. Serializado como "AAAA-MM".
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearMonth {
    year: i32,
    month: u8,
}

impl YearMonth {
    pub fn new(year: i32, month: Month) -> Self {
        Self {
            year,
            month: month as u8,
        }
    }

    pub fn of(date: Date) -> Self {
        Self::new(date.year(), date.month())
    }

    pub fn year(&self) -> i32 {
        self.year
    }

    pub fn month(&self) -> Month {
        Month::try_from(self.month).unwrap_or(Month::January)
    }

    pub fn contains(&self, date: Date) -> bool {
        Self::of(date) == *self
    }

    /// Último dia do mês (28 a 31).
    pub fn last_day(&self) -> u8 {
        self.month().length(self.year)
    }

    /// Quantos meses de `self` até `other`, contando os dois (G1). `None`
    /// se `other` vem antes.
    pub fn months_until_inclusive(&self, other: YearMonth) -> Option<u32> {
        let index = |m: &YearMonth| {
            i64::from(m.year)
                .checked_mul(12)
                .and_then(|y| y.checked_add(i64::from(m.month)))
        };
        let diff = index(&other)?.checked_sub(index(self)?)?;
        u32::try_from(diff).ok()?.checked_add(1)
    }

    pub fn previous(&self) -> Option<Self> {
        match self.month() {
            Month::January => self
                .year
                .checked_sub(1)
                .map(|y| Self::new(y, Month::December)),
            m => Some(Self::new(self.year, m.previous())),
        }
    }
}

/// Texto que não é um mês "AAAA-MM".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidYearMonth;

impl std::fmt::Display for InvalidYearMonth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("mês inválido")
    }
}

impl TryFrom<String> for YearMonth {
    type Error = InvalidYearMonth;
    fn try_from(text: String) -> Result<Self, InvalidYearMonth> {
        let (year, month) = text.split_once('-').ok_or(InvalidYearMonth)?;
        if year.len() != 4 || month.len() != 2 {
            return Err(InvalidYearMonth);
        }
        let year: i32 = year.parse().map_err(|_| InvalidYearMonth)?;
        let month: u8 = month.parse().map_err(|_| InvalidYearMonth)?;
        let month = Month::try_from(month).map_err(|_| InvalidYearMonth)?;
        Ok(Self::new(year, month))
    }
}

impl From<YearMonth> for String {
    fn from(m: YearMonth) -> Self {
        format!("{:04}-{:02}", m.year, m.month)
    }
}

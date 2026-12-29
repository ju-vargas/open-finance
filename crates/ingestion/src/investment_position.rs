//! Aggregate **InvestmentPosition**: posição de investimento ou ação trazida
//! do Open Finance.

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use crate::error::IngestionError;
use crate::events::IngestionEvent;
use crate::text;
use crate::{InvestmentPositionId, Money};

const MAX_NAME_LEN: usize = 200;
const MAX_TICKER_LEN: usize = 20;
/// Dias diferentes em falta até a posição ser tratada como vendida (CX1).
const DAYS_MISSING_TO_SELL: u8 = 3;

/// A classe do investimento, como o banco a informa (AC1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetClass {
    FixedIncome,
    Stock,
    RealEstateFund,
    Other,
}

/// Uma leitura da posição na fonte.
#[derive(Debug, Clone, Copy)]
pub struct FetchedPosition<'a> {
    pub asset_name: &'a str,
    pub ticker: &'a str,
    pub quantity: Decimal,
    pub value: Money,
    /// O valor aplicado, se a fonte o informa (CX6).
    pub applied: Option<Money>,
    /// A classe, se a fonte a informa (AC3).
    pub asset_class: Option<AssetClass>,
}

/// O estado de um InvestmentPosition, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvestmentPositionSnapshot {
    pub investment_position_id: InvestmentPositionId,
    pub asset_name: String,
    pub ticker: String,
    pub quantity: Decimal,
    pub value: Money,
    /// O valor aplicado (CX6), só quando difere do saldo. Sem ele, vale o
    /// saldo: as linhas antigas continuam iguais.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub applied: Option<Money>,
    /// Dias diferentes em que faltou, ainda sem ser zerada (CX1).
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub missing_days: u8,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub last_missing_day: Option<Date>,
    /// Sem ela nas linhas de antes da AC1 e quando a fonte nunca a informou.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub asset_class: Option<AssetClass>,
}

#[cfg(feature = "serde")]
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &u8) -> bool {
    *n == 0
}

#[derive(Debug, Clone)]
pub struct InvestmentPosition {
    id: InvestmentPositionId,
    asset_name: String,
    /// Vazio para renda fixa, que não tem ticker.
    ticker: String,
    quantity: Decimal,
    value: Money,
    /// Sem o valor da fonte, o saldo do dia em que apareceu (CX6).
    applied: Money,
    missing_days: u8,
    last_missing_day: Option<Date>,
    /// A última que a fonte informou (AC3).
    asset_class: Option<AssetClass>,
    version: u64,
    events: Vec<IngestionEvent>,
}

impl InvestmentPosition {
    pub fn snapshot(&self) -> InvestmentPositionSnapshot {
        InvestmentPositionSnapshot {
            investment_position_id: self.id.clone(),
            asset_name: self.asset_name.clone(),
            ticker: self.ticker.clone(),
            quantity: self.quantity,
            value: self.value,
            // Igual ao saldo, não é gravado: a leitura volta ao saldo.
            applied: (self.applied != self.value).then_some(self.applied),
            missing_days: self.missing_days,
            last_missing_day: self.last_missing_day,
            asset_class: self.asset_class,
        }
    }

    /// Reconstrói pelas mesmas validações da busca, sem levantar evento.
    pub fn restore(s: InvestmentPositionSnapshot) -> Result<Self, IngestionError> {
        let counted = s.missing_days > 0;
        if s.missing_days >= DAYS_MISSING_TO_SELL || counted != s.last_missing_day.is_some() {
            return Err(IngestionError::InvalidSnapshot);
        }
        let (missing_days, last_missing_day) = (s.missing_days, s.last_missing_day);
        let mut position = Self::fetched_from(
            s.investment_position_id,
            &FetchedPosition {
                asset_name: &s.asset_name,
                ticker: &s.ticker,
                quantity: s.quantity,
                value: s.value,
                applied: s.applied,
                asset_class: s.asset_class,
            },
            OffsetDateTime::UNIX_EPOCH,
        )?;
        position.events.clear();
        position.missing_days = missing_days;
        position.last_missing_day = last_missing_day;
        Ok(position)
    }

    pub fn fetched(
        id: InvestmentPositionId,
        asset_name: &str,
        ticker: &str,
        quantity: Decimal,
        value: Money,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        Self::fetched_from(
            id,
            &FetchedPosition {
                asset_name,
                ticker,
                quantity,
                value,
                applied: None,
                asset_class: None,
            },
            now,
        )
    }

    /// Primeira leitura, com o que a fonte informar do valor aplicado (CX6) e
    /// da classe (AC3).
    pub fn fetched_from(
        id: InvestmentPositionId,
        reading: &FetchedPosition<'_>,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        let FetchedPosition {
            asset_name,
            ticker,
            quantity,
            value,
            applied,
            asset_class,
        } = *reading;
        validate_amounts(quantity, value)?;
        let applied = validate_applied(applied, value)?.unwrap_or(value);
        let mut position = Self {
            id,
            asset_name: text::required(asset_name, MAX_NAME_LEN)?,
            ticker: text::clean(ticker, MAX_TICKER_LEN)?.to_uppercase(),
            quantity,
            value,
            applied,
            missing_days: 0,
            last_missing_day: None,
            asset_class,
            version: 0,
            events: Vec::new(),
        };
        position.emit(now);
        Ok(position)
    }

    /// Nova leitura da fonte. Só levanta evento se o valor ou o ativo mudaram (I7).
    pub fn update_from_source(
        &mut self,
        asset_name: &str,
        ticker: &str,
        quantity: Decimal,
        value: Money,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        self.update_from(
            &FetchedPosition {
                asset_name,
                ticker,
                quantity,
                value,
                applied: None,
                asset_class: None,
            },
            now,
        )
    }

    /// Nova leitura. Sem o valor aplicado ou a classe, fica o último conhecido
    /// (CX6, AC3). Também levanta evento quando só um deles muda.
    pub fn update_from(
        &mut self,
        reading: &FetchedPosition<'_>,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        let FetchedPosition {
            asset_name,
            ticker,
            quantity,
            value,
            applied,
            asset_class,
        } = *reading;
        if value.currency() != self.value.currency() {
            return Err(IngestionError::CurrencyMismatch);
        }
        validate_amounts(quantity, value)?;
        let applied = validate_applied(applied, value)?.unwrap_or(self.applied);
        let asset_name = text::required(asset_name, MAX_NAME_LEN)?;
        let ticker = text::clean(ticker, MAX_TICKER_LEN)?.to_uppercase();
        let asset_class = asset_class.or(self.asset_class);
        let changed = asset_name != self.asset_name
            || ticker != self.ticker
            || value != self.value
            || applied != self.applied
            || asset_class != self.asset_class;
        self.asset_name = asset_name;
        self.ticker = ticker;
        self.quantity = quantity;
        self.value = value;
        self.applied = applied;
        self.asset_class = asset_class;
        self.missing_days = 0;
        self.last_missing_day = None;
        if changed {
            self.emit(now);
        }
        Ok(())
    }

    /// A posição não veio numa lista completa. Só no 3º dia diferente em
    /// falta ela é tratada como vendida e vira zero, uma vez só (I7, CX1):
    /// sumir da lista pode ser falha de cobertura do banco (PL6).
    pub fn mark_missing(&mut self, day: Date, now: OffsetDateTime) {
        if self.value.amount().is_zero() && self.quantity.is_zero() {
            return;
        }
        if self.last_missing_day.is_some_and(|last| last >= day) {
            return;
        }
        self.missing_days = self.missing_days.saturating_add(1);
        self.last_missing_day = Some(day);
        if self.missing_days < DAYS_MISSING_TO_SELL {
            return;
        }
        self.missing_days = 0;
        self.last_missing_day = None;
        self.quantity = Decimal::ZERO;
        self.value = Money::zero(self.value.currency());
        self.emit(now);
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events.push(IngestionEvent::InvestmentPositionUpdated {
            investment_position_id: self.id.clone(),
            occurred_on: now,
            asset_name: self.asset_name.clone(),
            ticker: self.ticker.clone(),
            value: self.value,
            applied: Some(self.applied),
            asset_class: self.asset_class,
        });
    }

    pub fn investment_position_id(&self) -> &InvestmentPositionId {
        &self.id
    }

    pub fn asset_name(&self) -> &str {
        &self.asset_name
    }

    pub fn ticker(&self) -> &str {
        &self.ticker
    }

    pub fn quantity(&self) -> Decimal {
        self.quantity
    }

    pub fn value(&self) -> Money {
        self.value
    }

    /// O valor aplicado (CX6).
    pub fn applied(&self) -> Money {
        self.applied
    }

    /// A classe (AC1); `None` enquanto a fonte não a informou (AC3).
    pub fn asset_class(&self) -> Option<AssetClass> {
        self.asset_class
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<IngestionEvent> {
        std::mem::take(&mut self.events)
    }
}

fn validate_applied(applied: Option<Money>, value: Money) -> Result<Option<Money>, IngestionError> {
    let Some(applied) = applied else {
        return Ok(None);
    };
    if applied.currency() != value.currency() {
        return Err(IngestionError::CurrencyMismatch);
    }
    if applied.is_negative() {
        return Err(IngestionError::NegativeAmount);
    }
    Ok(Some(applied))
}

fn validate_amounts(quantity: Decimal, value: Money) -> Result<(), IngestionError> {
    if quantity < Decimal::ZERO || value.is_negative() {
        return Err(IngestionError::NegativeAmount);
    }
    Ok(())
}

//! Aggregate **Wealth**: as posições consolidadas e o total, mantidos juntos.

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use time::OffsetDateTime;

use crate::{Currency, InvestmentPositionId, Money, WealthError, WealthEvent, WealthId};

/// O patrimônio é em reais (WL3).
pub const CURRENCY: &str = "BRL";
const MAX_NAME_LEN: usize = 200;
const MAX_TICKER_LEN: usize = 20;

/// A classe do investimento no patrimônio (AC1).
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

/// Uma leitura da posição, como chega do Ingestion: o estado inteiro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionReading {
    pub investment_position_id: InvestmentPositionId,
    pub asset_name: String,
    pub ticker: String,
    pub value: Money,
    /// `None` enquanto o banco não a informou (AC3).
    pub asset_class: Option<AssetClass>,
}

/// Posição de investimento ou de ação consolidada (Value Object), sempre com
/// valor maior que zero: a de valor zero sai (I7).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidatedPosition {
    investment_position_id: InvestmentPositionId,
    asset_name: String,
    ticker: String,
    value: Money,
    /// Do último evento aplicado; sem ele, a posição veio da criação (WL2, WL5).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    occurred_on: Option<OffsetDateTime>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    asset_class: Option<AssetClass>,
}

impl ConsolidatedPosition {
    /// Valida a leitura. Valor zero não é posição: `InvalidSnapshot`.
    pub fn new(
        reading: PositionReading,
        occurred_on: Option<OffsetDateTime>,
    ) -> Result<Self, WealthError> {
        let position = Self::checked(reading, occurred_on)?;
        if position.value.amount().is_zero() {
            return Err(WealthError::InvalidSnapshot);
        }
        Ok(position)
    }

    /// Valida a leitura, aceitando valor zero.
    fn checked(
        reading: PositionReading,
        occurred_on: Option<OffsetDateTime>,
    ) -> Result<Self, WealthError> {
        if reading.value.currency() != Currency::BRL {
            return Err(WealthError::CurrencyMismatch);
        }
        if reading.value.amount() < Decimal::ZERO {
            return Err(WealthError::NegativeValue);
        }
        let asset_name = clean(&reading.asset_name, MAX_NAME_LEN)
            .filter(|n| !n.is_empty())
            .ok_or(WealthError::InvalidAssetName)?;
        let ticker = clean(&reading.ticker, MAX_TICKER_LEN).ok_or(WealthError::InvalidTicker)?;
        Ok(Self {
            investment_position_id: reading.investment_position_id,
            asset_name,
            ticker,
            value: reading.value,
            occurred_on,
            asset_class: reading.asset_class,
        })
    }

    pub fn investment_position_id(&self) -> &InvestmentPositionId {
        &self.investment_position_id
    }

    pub fn asset_name(&self) -> &str {
        &self.asset_name
    }

    /// Vazio para renda fixa, que não tem ticker.
    pub fn ticker(&self) -> &str {
        &self.ticker
    }

    pub fn value(&self) -> Money {
        self.value
    }

    /// `None` enquanto o banco não a informou (AC3).
    pub fn asset_class(&self) -> Option<AssetClass> {
        self.asset_class
    }

    pub fn occurred_on(&self) -> Option<OffsetDateTime> {
        self.occurred_on
    }

    fn reading(&self) -> PositionReading {
        PositionReading {
            investment_position_id: self.investment_position_id.clone(),
            asset_name: self.asset_name.clone(),
            ticker: self.ticker.clone(),
            value: self.value,
            asset_class: self.asset_class,
        }
    }
}

/// Sem espaços nas pontas; `None` se passa de `max` caracteres ou tem
/// caractere de controle.
fn clean(text: &str, max: usize) -> Option<String> {
    let trimmed = text.trim();
    (trimmed.chars().count() <= max && !trimmed.chars().any(char::is_control))
        .then(|| trimmed.to_owned())
}

/// O estado do Wealth, só dados (WL8).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WealthSnapshot {
    pub id: WealthId,
    pub positions: Vec<ConsolidatedPosition>,
    pub total: Money,
}

#[derive(Debug, Clone)]
pub struct Wealth {
    id: WealthId,
    positions: BTreeMap<InvestmentPositionId, ConsolidatedPosition>,
    /// Sempre a soma do valor das posições (invariante).
    total: Money,
    version: u64,
    events: Vec<WealthEvent>,
}

fn sum<'a>(
    positions: impl IntoIterator<Item = &'a ConsolidatedPosition>,
) -> Result<Money, WealthError> {
    positions
        .into_iter()
        .try_fold(Money::zero(Currency::BRL), |total, p| {
            total
                .checked_add(p.value)
                .map_err(|_| WealthError::Overflow)
        })
}

impl Wealth {
    /// Cria o Wealth com as posições que já existem (WL5). Uma posição de
    /// valor zero ou recusada pelas regras fica de fora. Levanta um
    /// WealthConsolidated (WL4).
    pub fn seeded(
        id: WealthId,
        readings: impl IntoIterator<Item = PositionReading>,
        now: OffsetDateTime,
    ) -> Self {
        let mut wealth = Self {
            id,
            positions: BTreeMap::new(),
            total: Money::zero(Currency::BRL),
            version: 0,
            events: Vec::new(),
        };
        for reading in readings {
            let _ = wealth.put(reading, None);
        }
        wealth.emit(now);
        wealth
    }

    /// Reconstrói pelas mesmas regras, sem levantar evento: o total gravado
    /// tem de ser a soma das posições.
    pub fn restore(s: WealthSnapshot) -> Result<Self, WealthError> {
        let invalid = |_| WealthError::InvalidSnapshot;
        let mut positions = BTreeMap::new();
        for p in s.positions {
            let occurred_on = p.occurred_on;
            let position = ConsolidatedPosition::new(p.reading(), occurred_on).map_err(invalid)?;
            let id = position.investment_position_id.clone();
            if positions.insert(id, position).is_some() {
                return Err(WealthError::InvalidSnapshot);
            }
        }
        let total = sum(positions.values()).map_err(invalid)?;
        if total != s.total {
            return Err(WealthError::InvalidSnapshot);
        }
        Ok(Self {
            id: s.id,
            positions,
            total,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn snapshot(&self) -> WealthSnapshot {
        WealthSnapshot {
            id: self.id.clone(),
            positions: self.positions.values().cloned().collect(),
            total: self.total,
        }
    }

    /// Reação ao InvestmentPositionUpdated (WL2): a posição passa a ser o que
    /// o evento traz; valor zero a tira. Um evento mais antigo que o último
    /// aplicado à mesma posição é ignorado. Só levanta evento se mudou algo.
    pub fn apply_position_updated(
        &mut self,
        reading: PositionReading,
        occurred_on: OffsetDateTime,
        now: OffsetDateTime,
    ) -> Result<(), WealthError> {
        let older = self
            .positions
            .get(&reading.investment_position_id)
            .and_then(|p| p.occurred_on)
            .is_some_and(|last| occurred_on < last);
        if older {
            return Ok(());
        }
        if self.put(reading, Some(occurred_on))? {
            self.emit(now);
        }
        Ok(())
    }

    /// Troca ou tira a posição e recalcula o total; nada muda numa recusa.
    /// Devolve se a posição ou o total mudaram.
    fn put(
        &mut self,
        reading: PositionReading,
        occurred_on: Option<OffsetDateTime>,
    ) -> Result<bool, WealthError> {
        let position = ConsolidatedPosition::checked(reading, occurred_on)?;
        let id = position.investment_position_id.clone();
        let mut positions = self.positions.clone();
        let before = positions.get(&id).map(ConsolidatedPosition::reading);
        if position.value.amount().is_zero() {
            positions.remove(&id);
        } else {
            positions.insert(id.clone(), position);
        }
        let total = sum(positions.values())?;
        let after = positions.get(&id).map(ConsolidatedPosition::reading);
        let changed = before != after || total != self.total;
        self.positions = positions;
        self.total = total;
        Ok(changed)
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events.push(WealthEvent::WealthConsolidated {
            wealth_id: self.id.clone(),
            occurred_on: now,
            total: self.total,
        });
    }

    pub fn id(&self) -> &WealthId {
        &self.id
    }

    /// As posições, pela ordem do id.
    pub fn positions(&self) -> Vec<&ConsolidatedPosition> {
        self.positions.values().collect()
    }

    pub fn total(&self) -> Money {
        self.total
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<WealthEvent> {
        std::mem::take(&mut self.events)
    }
}

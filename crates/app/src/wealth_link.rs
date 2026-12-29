//! Wealth ligado ao Ingestion (WL2–WL7). Os contextos não dependem um do
//! outro: a tradução e a reação acontecem aqui. O Wealth é conformista: lê
//! o InvestmentPositionUpdated como ele vem.

use std::cmp::Ordering;

use ingestion::{IngestionEvent, InvestmentPosition, InvestmentPositionRepository};
use serde::Serialize;
use time::OffsetDateTime;
use wealth::{
    AssetClass, ConsolidatedPosition, Money, PositionReading, RepositoryError, Wealth, WealthId,
    WealthRepository,
};

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::delivery::EventLog;
use crate::reactions::{Failure, MAX_ATTEMPTS, RefusalReason};

/// A classe de um investimento para a tela (AC1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AssetClassView {
    FixedIncome,
    Stock,
    RealEstateFund,
    Other,
}

impl AssetClassView {
    pub(crate) fn of(class: AssetClass) -> Self {
        match class {
            AssetClass::FixedIncome => Self::FixedIncome,
            AssetClass::Stock => Self::Stock,
            AssetClass::RealEstateFund => Self::RealEstateFund,
            AssetClass::Other => Self::Other,
        }
    }
}

/// Uma posição do patrimônio como a tela a mostra. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthPositionView {
    pub asset_name: String,
    /// Vazio para renda fixa.
    pub ticker: String,
    pub value: String,
    /// `None` enquanto o banco não a informou (AC3).
    pub asset_class: Option<AssetClassView>,
}

/// O patrimônio: o total e as posições, do maior valor para o menor (WL7).
/// Valores em texto com 2 casas. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthView {
    pub total: String,
    pub positions: Vec<WealthPositionView>,
}

pub(crate) fn cents(money: Money) -> String {
    format!("{:.2}", money.amount())
}

/// Maior valor primeiro; empate pelo nome, sem diferenciar maiúsculas.
fn largest_first(a: &&ConsolidatedPosition, b: &&ConsolidatedPosition) -> Ordering {
    b.value().amount().cmp(&a.value().amount()).then_with(|| {
        a.asset_name()
            .to_lowercase()
            .cmp(&b.asset_name().to_lowercase())
    })
}

impl WealthView {
    fn of(w: &Wealth) -> Self {
        let mut positions = w.positions();
        positions.sort_by(largest_first);
        Self {
            total: cents(w.total()),
            positions: positions
                .into_iter()
                .map(|p| WealthPositionView {
                    asset_name: p.asset_name().to_owned(),
                    ticker: p.ticker().to_owned(),
                    value: cents(p.value()),
                    asset_class: p.asset_class().map(AssetClassView::of),
                })
                .collect(),
        }
    }
}

impl<C: Clock> App<C> {
    /// Qual é o meu patrimônio? Entrega antes o que estiver pendente (WL7).
    /// Sem o Wealth depois da entrega, a criação falhou: erro, e não zero.
    pub fn wealth(&self) -> Result<WealthView, AppError> {
        self.dispatch();
        let w = self
            .wealth
            .by_id(&WealthId::single())
            .map_err(|_| AppError::StorageUnavailable)?
            .ok_or(AppError::StorageUnavailable)?;
        Ok(WealthView::of(&w))
    }
}

// ---------- tradução ----------

fn refused<E>(_: E) -> Failure {
    Failure::Refused(RefusalReason::Translation)
}

/// A classe do Ingestion na língua do Wealth (AC1).
fn class_of(class: ingestion::AssetClass) -> AssetClass {
    match class {
        ingestion::AssetClass::FixedIncome => AssetClass::FixedIncome,
        ingestion::AssetClass::Stock => AssetClass::Stock,
        ingestion::AssetClass::RealEstateFund => AssetClass::RealEstateFund,
        ingestion::AssetClass::Other => AssetClass::Other,
    }
}

/// `None`: evento que não é de posição e não muda o patrimônio.
pub(crate) fn translate_for_wealth(
    event: &IngestionEvent,
) -> Result<Option<(PositionReading, OffsetDateTime)>, Failure> {
    let IngestionEvent::InvestmentPositionUpdated {
        investment_position_id,
        occurred_on,
        asset_name,
        ticker,
        value,
        asset_class,
        ..
    } = event
    else {
        return Ok(None);
    };
    let reading = PositionReading {
        investment_position_id: wealth::InvestmentPositionId::new(investment_position_id.as_str())
            .map_err(refused)?,
        asset_name: asset_name.clone(),
        ticker: ticker.clone(),
        value: Money::new(value.amount(), value.currency().as_str()).map_err(refused)?,
        asset_class: asset_class.map(class_of),
    };
    Ok(Some((reading, *occurred_on)))
}

/// A posição do Ingestion na língua do Wealth; `None` se não tem tradução.
fn reading_of(p: &InvestmentPosition) -> Option<PositionReading> {
    let value = p.value();
    Some(PositionReading {
        investment_position_id: wealth::InvestmentPositionId::new(
            p.investment_position_id().as_str(),
        )
        .ok()?,
        asset_name: p.asset_name().to_owned(),
        ticker: p.ticker().to_owned(),
        value: Money::new(value.amount(), value.currency().as_str()).ok()?,
        asset_class: p.asset_class().map(class_of),
    })
}

// ---------- criação e reação ----------

/// Cria o Wealth a partir das posições que o Ingestion já tem, se ele ainda
/// não existe (WL5). Devolve o número do último evento do Ingestion que as
/// posições já contêm, para onde o cursor do consumidor deve ir; `None` se o
/// Wealth já existia.
pub(crate) fn seed_wealth(
    repo: &(impl WealthRepository + ?Sized),
    positions: &(impl InvestmentPositionRepository + ?Sized),
    log: &(impl EventLog + ?Sized),
    now: OffsetDateTime,
) -> Result<Option<u64>, Failure> {
    if repo
        .by_id(&WealthId::single())
        .map_err(|_| Failure::Technical)?
        .is_some()
    {
        return Ok(None);
    }
    // O número antes das posições: elas já contêm tudo até ele.
    let last = log.last_sequence().map_err(|_| Failure::Technical)?;
    let readings = positions
        .all_positions()
        .map_err(|_| Failure::Technical)?
        .iter()
        .filter_map(reading_of)
        .collect::<Vec<_>>();
    let mut w = Wealth::seeded(WealthId::single(), readings, now);
    match repo.add(&mut w) {
        Ok(()) => Ok(Some(last)),
        // Outra entrega criou antes: o cursor dela é o que vale.
        Err(RepositoryError::AlreadyExists) => Ok(None),
        Err(_) => Err(Failure::Technical),
    }
}

/// O único Wealth reage à posição (WL2). Num conflito, relê e refaz; uma
/// recusa por regra é registrada pelo despachante. Sem o Wealth, a próxima
/// entrega o cria e refaz.
pub(crate) fn react_wealth(
    repo: &(impl WealthRepository + ?Sized),
    reading: &PositionReading,
    occurred_on: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    for _ in 0..MAX_ATTEMPTS {
        let mut w = repo
            .by_id(&WealthId::single())
            .map_err(|_| Failure::Technical)?
            .ok_or(Failure::Technical)?;
        let before = w.snapshot();
        w.apply_position_updated(reading.clone(), occurred_on, now)
            .map_err(|e| Failure::Refused(RefusalReason::Wealth(e)))?;
        if w.snapshot() == before {
            return Ok(());
        }
        match repo.save(&mut w) {
            Ok(()) => return Ok(()),
            Err(RepositoryError::Conflict) => {}
            Err(_) => return Err(Failure::Technical),
        }
    }
    Err(Failure::Technical)
}

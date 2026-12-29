//! A lógica da tela das caixinhas do banco: onde a caixinha fica (NB1), a
//! divisão de um movimento e os rótulos (CX11).

use std::str::FromStr;

use app::{BankPlaceView, GroupMovementKindView, GroupMovementView, ShareDirection};
use rust_decimal::Decimal;

use crate::entries::parse_amount;
use crate::today::brl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankSplitError {
    /// As partes não somam o valor do movimento, ou há uma parte só.
    NotTheMovement,
    InvalidAmount,
}

impl BankSplitError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotTheMovement => {
                "Divida entre pelo menos duas partes, que somem exatamente o valor do movimento."
            }
            Self::InvalidAmount => "Valor inválido. Use, por exemplo, 12,50 ou 1.234,56.",
        }
    }
}

/// O valor de uma caixinha na divisão: em branco ou zero é `None`.
pub fn parse_part(text: &str) -> Result<Option<Decimal>, BankSplitError> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    let amount = parse_amount(text).ok_or(BankSplitError::InvalidAmount)?;
    Ok((!amount.is_zero()).then_some(amount))
}

/// As partes somam o valor do movimento e são pelo menos duas.
pub fn check_parts(movement_amount: &str, parts: &[Decimal]) -> Result<(), BankSplitError> {
    let amount = Decimal::from_str(movement_amount).map_err(|_| BankSplitError::NotTheMovement)?;
    let sum = parts
        .iter()
        .try_fold(Decimal::ZERO, |acc, p| acc.checked_add(*p))
        .ok_or(BankSplitError::NotTheMovement)?;
    if parts.len() < 2 || sum != amount {
        return Err(BankSplitError::NotTheMovement);
    }
    Ok(())
}

/// "Nova aplicação de R$ 300,00". A data vem na linha de baixo.
pub fn movement_label(m: &GroupMovementView) -> String {
    let what = match m.kind {
        GroupMovementKindView::Application => "Nova aplicação",
        GroupMovementKindView::Withdrawal => "Resgate",
    };
    let amount = brl(&m.amount).unwrap_or_default();
    format!("{what} de {amount}")
}

/// "CDB BANCO X · R$ 10.500,00 disponíveis" (NB2).
pub fn place_label(place: &BankPlaceView) -> String {
    let available = brl(&place.available).unwrap_or_default();
    format!("{} · {available} disponíveis", place.asset_name)
}

/// Por que o "No banco" foi recusado, antes de gravar (NB1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceError {
    NoPlace,
    NoAmount,
    InvalidAmount,
    AboveAvailable,
}

impl PlaceError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoPlace => "Escolha o investimento em que o dinheiro está.",
            Self::NoAmount => "Informe quanto deste investimento é da caixinha hoje.",
            Self::InvalidAmount => BankSplitError::InvalidAmount.message(),
            Self::AboveAvailable => "O valor passa do que está disponível neste investimento.",
        }
    }
}

/// Quanto do investimento escolhido é da caixinha: maior que zero e no
/// máximo o disponível (NB3).
pub fn check_place(
    places: &[BankPlaceView],
    asset_name: &str,
    amount: &str,
) -> Result<Decimal, PlaceError> {
    let place = places
        .iter()
        .find(|p| p.asset_name == asset_name)
        .ok_or(PlaceError::NoPlace)?;
    let amount = parse_part(amount)
        .map_err(|_| PlaceError::InvalidAmount)?
        .ok_or(PlaceError::NoAmount)?;
    if Decimal::from_str(&place.available).is_ok_and(|available| amount <= available) {
        Ok(amount)
    } else {
        Err(PlaceError::AboveAvailable)
    }
}

/// O sentido do "Mover", como o formulário o envia (MV4).
pub const TO_BOX: &str = "to_box";
pub const TO_OUTSIDE: &str = "to_outside";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    NoAmount,
    InvalidAmount,
    NoDirection,
}

impl MoveError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NoAmount => "Informe um valor maior que zero.",
            Self::InvalidAmount => BankSplitError::InvalidAmount.message(),
            Self::NoDirection => {
                "Escolha se o valor vai do fora para a caixinha ou da caixinha para o fora."
            }
        }
    }
}

/// O valor e o sentido do "Mover" (MV4).
pub fn parse_move(amount: &str, direction: &str) -> Result<(Decimal, ShareDirection), MoveError> {
    let amount = parse_part(amount)
        .map_err(|_| MoveError::InvalidAmount)?
        .ok_or(MoveError::NoAmount)?;
    let direction = match direction {
        TO_BOX => ShareDirection::ToBox,
        TO_OUTSIDE => ShareDirection::ToOutside,
        _ => return Err(MoveError::NoDirection),
    };
    Ok((amount, direction))
}

//! Aggregate **Account**: conta do usuário trazida do Open Finance.

/// Tipo de conta (I2). Só a conta corrente entra no disponível do Daily Limit.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    Checking,
    Savings,
    Investment,
    Other,
}

use time::OffsetDateTime;

use crate::error::IngestionError;
use crate::events::IngestionEvent;
use crate::text;
use crate::{AccountId, Money};

const MAX_NAME_LEN: usize = 100;

/// O estado de um Account, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSnapshot {
    pub account_id: AccountId,
    pub name: String,
    pub kind: AccountKind,
    pub balance: Money,
}

#[derive(Debug, Clone)]
pub struct Account {
    id: AccountId,
    name: String,
    kind: AccountKind,
    balance: Money,
    version: u64,
    events: Vec<IngestionEvent>,
}

impl Account {
    pub fn snapshot(&self) -> AccountSnapshot {
        AccountSnapshot {
            account_id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind,
            balance: self.balance,
        }
    }

    /// Reconstrói pelas mesmas validações da busca, sem levantar evento.
    pub fn restore(s: AccountSnapshot) -> Result<Self, IngestionError> {
        let mut account = Self::fetched(
            s.account_id,
            &s.name,
            s.kind,
            s.balance,
            OffsetDateTime::UNIX_EPOCH,
        )?;
        account.events.clear();
        Ok(account)
    }

    /// Conta vista pela primeira vez numa sincronização.
    pub fn fetched(
        id: AccountId,
        name: &str,
        kind: AccountKind,
        balance: Money,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        let mut account = Self {
            id,
            name: text::required(name, MAX_NAME_LEN)?,
            kind,
            balance,
            version: 0,
            events: Vec::new(),
        };
        account.emit(now);
        Ok(account)
    }

    /// Nova leitura da fonte. Só levanta AccountBalanceUpdated se o saldo ou
    /// o tipo mudaram (I7).
    pub fn update_from_source(
        &mut self,
        name: &str,
        kind: AccountKind,
        balance: Money,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        if balance.currency() != self.balance.currency() {
            return Err(IngestionError::CurrencyMismatch);
        }
        let name = text::required(name, MAX_NAME_LEN)?;
        let changed = kind != self.kind || balance != self.balance;
        self.name = name;
        self.kind = kind;
        self.balance = balance;
        if changed {
            self.emit(now);
        }
        Ok(())
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events.push(IngestionEvent::AccountBalanceUpdated {
            account_id: self.id.clone(),
            occurred_on: now,
            balance: self.balance,
            kind: self.kind,
        });
    }

    pub fn account_id(&self) -> &AccountId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> AccountKind {
        self.kind
    }

    pub fn balance(&self) -> Money {
        self.balance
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

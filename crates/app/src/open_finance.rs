//! Conexões do Meu Pluggy e a sincronização com o segredo do cofre (PL1, PL2).
//!
//! O app não conhece o Pluggy: ele lê o segredo e as conexões e os entrega a
//! um `OpenFinanceConnector`, que o adaptador implementa.

use std::fmt;
use std::sync::Mutex;

use credentials::{CredentialProvider, CredentialSecret, get_secret};
use ingestion::OpenFinanceSource;
use time::{Date, OffsetDateTime};

use crate::app::{App, AppError, SyncSummary};
use crate::clock::Clock;

/// No máximo 20 conexões (PL1).
pub const MAX_CONNECTIONS: usize = 20;

/// Id de uma conexão do Meu Pluggy (`itemId`): um UUID em minúsculas.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectionId(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidConnectionId;

impl ConnectionId {
    /// Aceita espaços nas pontas e maiúsculas; guarda só o UUID em minúsculas.
    pub fn new(value: &str) -> Result<Self, InvalidConnectionId> {
        let value = value.trim().to_ascii_lowercase();
        let shape_ok = value.len() == 36
            && value.char_indices().all(|(i, c)| match i {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            });
        if shape_ok {
            Ok(Self(value))
        } else {
            Err(InvalidConnectionId)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ConnectionId({})", self.0)
    }
}

/// O armazenamento não respondeu. Sem detalhes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsError;

/// Onde ficam os ids das conexões (no banco local, PL1).
pub trait ConnectionSettings: Send + Sync {
    fn open_finance_connections(&self) -> Result<Vec<ConnectionId>, SettingsError>;
    fn set_open_finance_connections(&self, ids: &[ConnectionId]) -> Result<(), SettingsError>;
    /// Quando o Meu Pluggy leu o banco pela última vez (EX3).
    fn bank_updated_at(&self) -> Result<Option<OffsetDateTime>, SettingsError>;
    fn set_bank_updated_at(&self, at: OffsetDateTime) -> Result<(), SettingsError>;
}

#[derive(Default)]
pub struct InMemoryConnectionSettings {
    connections: Mutex<Vec<ConnectionId>>,
    bank_updated_at: Mutex<Option<OffsetDateTime>>,
}

impl ConnectionSettings for InMemoryConnectionSettings {
    fn open_finance_connections(&self) -> Result<Vec<ConnectionId>, SettingsError> {
        Ok(self.connections.lock().map_err(|_| SettingsError)?.clone())
    }

    fn set_open_finance_connections(&self, ids: &[ConnectionId]) -> Result<(), SettingsError> {
        *self.connections.lock().map_err(|_| SettingsError)? = ids.to_vec();
        Ok(())
    }

    fn bank_updated_at(&self) -> Result<Option<OffsetDateTime>, SettingsError> {
        Ok(*self.bank_updated_at.lock().map_err(|_| SettingsError)?)
    }

    fn set_bank_updated_at(&self, at: OffsetDateTime) -> Result<(), SettingsError> {
        *self.bank_updated_at.lock().map_err(|_| SettingsError)? = Some(at);
        Ok(())
    }
}

impl<T: ConnectionSettings + ?Sized> ConnectionSettings for std::sync::Arc<T> {
    fn open_finance_connections(&self) -> Result<Vec<ConnectionId>, SettingsError> {
        (**self).open_finance_connections()
    }

    fn set_open_finance_connections(&self, ids: &[ConnectionId]) -> Result<(), SettingsError> {
        (**self).set_open_finance_connections(ids)
    }

    fn bank_updated_at(&self) -> Result<Option<OffsetDateTime>, SettingsError> {
        (**self).bank_updated_at()
    }

    fn set_bank_updated_at(&self, at: OffsetDateTime) -> Result<(), SettingsError> {
        (**self).set_bank_updated_at(at)
    }
}

/// Monta a fonte do Open Finance com o segredo e as conexões (o adaptador do
/// Pluggy a implementa). `today` define a janela de busca das transações.
pub trait OpenFinanceConnector {
    fn source<'a>(
        &'a self,
        secret: &'a CredentialSecret,
        connections: &'a [ConnectionId],
        today: Date,
    ) -> Box<dyn OpenFinanceSource + 'a>;
}

impl<C: Clock> App<C> {
    /// Troca a lista de conexões. Se um id for inválido, nada muda.
    pub fn set_open_finance_connections(&self, ids: &[&str]) -> Result<(), AppError> {
        let mut parsed: Vec<ConnectionId> = Vec::new();
        for id in ids {
            let id = ConnectionId::new(id).map_err(|_| AppError::InvalidConnection)?;
            if !parsed.contains(&id) {
                parsed.push(id);
            }
        }
        if parsed.len() > MAX_CONNECTIONS {
            return Err(AppError::InvalidConnection);
        }
        self.connections
            .set_open_finance_connections(&parsed)
            .map_err(|_| AppError::StorageUnavailable)
    }

    pub fn open_finance_connections(&self) -> Result<Vec<String>, AppError> {
        Ok(self
            .connections
            .open_finance_connections()
            .map_err(|_| AppError::StorageUnavailable)?
            .into_iter()
            .map(|c| c.0)
            .collect())
    }

    /// SyncOpenFinance com o segredo do cofre e as conexões guardadas.
    pub fn sync_open_finance_now(
        &self,
        connector: &dyn OpenFinanceConnector,
    ) -> Result<SyncSummary, AppError> {
        let secret = get_secret(
            &*self.credentials,
            &*self.keychain,
            CredentialProvider::OpenFinance,
        )?
        .ok_or(AppError::CredentialMissing)?;
        let connections = self
            .connections
            .open_finance_connections()
            .map_err(|_| AppError::StorageUnavailable)?;
        if connections.is_empty() {
            return Err(AppError::NoConnections);
        }
        let source = connector.source(&secret, &connections, self.clock.today());
        self.sync_open_finance(&*source)
    }
}

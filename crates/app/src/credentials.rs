//! Serviços de credencial para a interface (C1-C4). A interface envia o
//! segredo e recebe só se ele está configurado e desde quando (C3).

use credentials::{
    CredentialError, CredentialId, CredentialProvider, CredentialSecret, configure_credential,
    credential_configured_at, forget_orphan_secrets, remove_credential,
};
use serde::Serialize;
use time::format_description::well_known::Rfc3339;

use crate::app::{App, AppError};
use crate::clock::Clock;

/// O que a interface vê de uma credencial. Nunca o segredo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CredentialStatusView {
    pub configured: bool,
    /// Data e hora em RFC 3339 (UTC).
    pub configured_at: Option<String>,
}

impl From<CredentialError> for AppError {
    fn from(e: CredentialError) -> Self {
        match e {
            CredentialError::InvalidSecret => Self::InvalidCredential,
            CredentialError::KeychainUnavailable => Self::KeychainUnavailable,
            CredentialError::SecretMissing => Self::CredentialMissing,
            CredentialError::InvalidId
            | CredentialError::InvalidReference
            | CredentialError::InvalidSnapshot
            | CredentialError::StorageUnavailable
            | CredentialError::Busy => Self::StorageUnavailable,
        }
    }
}

/// Uma credencial por provedor (C1): a identidade é fixa por provedor.
fn credential_id(provider: CredentialProvider) -> Result<CredentialId, AppError> {
    Ok(CredentialId::new(&format!(
        "credential-{}",
        provider.as_str()
    ))?)
}

impl<C: Clock> App<C> {
    /// ConfigureCredential do Open Finance (Meu Pluggy).
    pub fn configure_open_finance(
        &self,
        client_id: &str,
        client_secret: &str,
    ) -> Result<(), AppError> {
        self.configure(CredentialSecret::open_finance(client_id, client_secret)?)
    }

    fn configure(&self, secret: CredentialSecret) -> Result<(), AppError> {
        let id = credential_id(secret.provider())?;
        Ok(configure_credential(
            &*self.credentials,
            &*self.keychain,
            id,
            secret,
            self.clock.now(),
        )?)
    }

    /// RemoveCredential (C2).
    /// Remover a do Open Finance apaga também as conexões do Meu Pluggy (PL1).
    pub fn remove_credential(&self, provider: CredentialProvider) -> Result<(), AppError> {
        remove_credential(&*self.credentials, &*self.keychain, provider)?;
        if provider == CredentialProvider::OpenFinance {
            self.connections
                .set_open_finance_connections(&[])
                .map_err(|_| AppError::StorageUnavailable)?;
        }
        Ok(())
    }

    /// Apaga do cofre os segredos sem registro (C5). Só a abertura do app
    /// chama, quando ninguém está configurando uma credencial.
    pub fn forget_orphan_secrets(&self) -> Result<(), AppError> {
        Ok(forget_orphan_secrets(&*self.credentials, &*self.keychain)?)
    }

    pub fn credential_status(
        &self,
        provider: CredentialProvider,
    ) -> Result<CredentialStatusView, AppError> {
        let at = credential_configured_at(&*self.credentials, provider)?;
        let configured_at = at
            .map(|t| t.format(&Rfc3339))
            .transpose()
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(CredentialStatusView {
            configured: configured_at.is_some(),
            configured_at,
        })
    }
}

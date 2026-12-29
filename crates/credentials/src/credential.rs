use time::OffsetDateTime;

use crate::error::CredentialError;

const MAX_ID_LEN: usize = 128;

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CredentialId(String);

impl CredentialId {
    pub fn new(value: &str) -> Result<Self, CredentialError> {
        let ok = !value.trim().is_empty()
            && value.chars().count() <= MAX_ID_LEN
            && !value.chars().any(char::is_control);
        if ok {
            Ok(Self(value.to_owned()))
        } else {
            Err(CredentialError::InvalidId)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for CredentialId {
    type Error = CredentialError;
    fn try_from(value: String) -> Result<Self, CredentialError> {
        Self::new(&value)
    }
}

impl From<CredentialId> for String {
    fn from(id: CredentialId) -> Self {
        id.0
    }
}

/// Provedor da credencial. Só o Open Finance (CR1).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CredentialProvider {
    OpenFinance,
}

impl CredentialProvider {
    pub const ALL: [Self; 1] = [Self::OpenFinance];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::OpenFinance => "open-finance",
        }
    }
}

/// Onde o segredo está no cofre. Só letras minúsculas, dígitos, `-` e `/`.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SecretReference(String);

impl SecretReference {
    pub fn new(value: &str) -> Result<Self, CredentialError> {
        let ok = !value.is_empty()
            && value.len() <= MAX_ID_LEN
            && value
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '/');
        if ok {
            Ok(Self(value.to_owned()))
        } else {
            Err(CredentialError::InvalidReference)
        }
    }

    /// A referência fixa de cada provedor: substituir sobrescreve (C4).
    pub fn for_provider(provider: CredentialProvider) -> Self {
        Self(format!("credential/{}", provider.as_str()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SecretReference {
    type Error = CredentialError;
    fn try_from(value: String) -> Result<Self, CredentialError> {
        Self::new(&value)
    }
}

impl From<SecretReference> for String {
    fn from(r: SecretReference) -> Self {
        r.0
    }
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialEvent {
    /// A credencial foi configurada (ou substituída). Sem o segredo (C3).
    CredentialConfigured {
        credential_id: CredentialId,
        occurred_on: OffsetDateTime,
        provider: CredentialProvider,
    },
}

/// O estado de uma Credential, só dados (P1). Nunca contém o segredo.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialSnapshot {
    pub credential_id: CredentialId,
    pub provider: CredentialProvider,
    pub secret_reference: SecretReference,
    pub configured_at: OffsetDateTime,
}

/// Registro de uma credencial configurada pela interface: só a referência ao
/// segredo, que fica no cofre do sistema.
#[derive(Debug, Clone)]
pub struct Credential {
    id: CredentialId,
    provider: CredentialProvider,
    secret_reference: SecretReference,
    configured_at: OffsetDateTime,
    version: u64,
    events: Vec<CredentialEvent>,
}

impl Credential {
    /// ConfigureCredential para um provedor sem credencial.
    pub fn configure(id: CredentialId, provider: CredentialProvider, now: OffsetDateTime) -> Self {
        let mut credential = Self {
            id,
            provider,
            secret_reference: SecretReference::for_provider(provider),
            configured_at: now,
            version: 0,
            events: Vec::new(),
        };
        credential.emit(now);
        credential
    }

    /// ConfigureCredential para um provedor que já tinha credencial (C1).
    pub fn reconfigure(&mut self, now: OffsetDateTime) {
        self.configured_at = now;
        self.emit(now);
    }

    fn emit(&mut self, now: OffsetDateTime) {
        self.events.push(CredentialEvent::CredentialConfigured {
            credential_id: self.id.clone(),
            occurred_on: now,
            provider: self.provider,
        });
    }

    pub fn snapshot(&self) -> CredentialSnapshot {
        CredentialSnapshot {
            credential_id: self.id.clone(),
            provider: self.provider,
            secret_reference: self.secret_reference.clone(),
            configured_at: self.configured_at,
        }
    }

    pub fn restore(s: CredentialSnapshot) -> Result<Self, CredentialError> {
        if s.secret_reference != SecretReference::for_provider(s.provider) {
            return Err(CredentialError::InvalidSnapshot);
        }
        Ok(Self {
            id: s.credential_id,
            provider: s.provider,
            secret_reference: s.secret_reference,
            configured_at: s.configured_at,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn id(&self) -> &CredentialId {
        &self.id
    }

    pub fn provider(&self) -> CredentialProvider {
        self.provider
    }

    pub fn secret_reference(&self) -> &SecretReference {
        &self.secret_reference
    }

    pub fn configured_at(&self) -> OffsetDateTime {
        self.configured_at
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<CredentialEvent> {
        std::mem::take(&mut self.events)
    }
}

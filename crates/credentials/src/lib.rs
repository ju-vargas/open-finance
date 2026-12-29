//! Bounded Context **Credentials** (Generic): guarda as credenciais do
//! Open Finance e da API do Claude só no cofre do sistema operacional (C1-C4).
//! O registro guarda só a referência ao segredo; o segredo fica no Keychain.
#![forbid(unsafe_code)]

mod credential;
mod error;
pub mod in_memory;
mod keychain;
mod secret;
mod service;

pub use credential::{
    Credential, CredentialEvent, CredentialId, CredentialProvider, CredentialSnapshot,
    SecretReference,
};
pub use error::{CredentialError, RepositoryError};
pub use keychain::{CredentialRepository, Keychain, KeychainError};
pub use secret::CredentialSecret;
pub use service::{
    configure_credential, credential_configured_at, forget_orphan_secrets, get_secret,
    remove_credential,
};

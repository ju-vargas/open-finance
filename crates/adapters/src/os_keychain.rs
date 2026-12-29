//! O cofre nativo do sistema operacional: Keychain (macOS), Credential
//! Manager (Windows) ou Secret Service (Linux, pela libdbus), pelo
//! `keyring-core` e pelo cofre de cada sistema (K3).

use std::sync::Arc;

use credentials::{Keychain, KeychainError, SecretReference};
use keyring_core::{CredentialStore, Entry, Error};
use zeroize::{Zeroize, Zeroizing};

/// Só o código de inicialização do executável cria este cofre; os testes
/// usam um falso (C3).
pub struct OsKeychain {
    store: Arc<CredentialStore>,
    service: String,
}

#[cfg(target_os = "macos")]
fn native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(apple_native_keyring_store::keychain::Store::new()?)
}

#[cfg(target_os = "windows")]
fn native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}

#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
fn native_store() -> keyring_core::Result<Arc<CredentialStore>> {
    Ok(dbus_secret_service_keyring_store::Store::new()?)
}

impl OsKeychain {
    /// `service` agrupa os segredos do app no cofre. Falha se o sistema
    /// não tem cofre disponível; o app não abre sem ele (K1).
    pub fn new(service: &str) -> Result<Self, KeychainError> {
        Ok(Self {
            store: native_store().map_err(|_| KeychainError::Unavailable)?,
            service: service.to_owned(),
        })
    }

    fn entry(&self, reference: &SecretReference) -> Result<Entry, KeychainError> {
        self.store
            .build(&self.service, reference.as_str(), None)
            .map_err(discard)
    }
}

/// Os erros do cofre podem carregar bytes do segredo: nunca são repassados,
/// e esses bytes são apagados da memória antes de o erro ser descartado (C5).
fn discard(error: Error) -> KeychainError {
    match error {
        Error::BadEncoding(mut bytes) | Error::BadDataFormat(mut bytes, _) => bytes.zeroize(),
        _ => {}
    }
    KeychainError::Unavailable
}

impl Keychain for OsKeychain {
    fn store(&self, reference: &SecretReference, secret: &[u8]) -> Result<(), KeychainError> {
        self.entry(reference)?.set_secret(secret).map_err(discard)
    }

    fn read(
        &self,
        reference: &SecretReference,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError> {
        match self.entry(reference)?.get_secret() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(discard(e)),
        }
    }

    fn delete(&self, reference: &SecretReference) -> Result<(), KeychainError> {
        match self.entry(reference)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(discard(e)),
        }
    }
}

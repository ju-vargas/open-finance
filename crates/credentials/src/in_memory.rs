//! Registro de credenciais em memória, com concorrência otimista e outbox.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use zeroize::Zeroizing;

use crate::credential::{Credential, CredentialEvent, CredentialProvider, SecretReference};
use crate::error::RepositoryError;
use crate::keychain::{CredentialRepository, Keychain, KeychainError};

#[derive(Default)]
struct Inner {
    items: BTreeMap<CredentialProvider, Credential>,
    outbox: Vec<CredentialEvent>,
}

#[derive(Default)]
pub struct InMemoryCredentialRepository {
    inner: Mutex<Inner>,
}

impl InMemoryCredentialRepository {
    fn lock(&self) -> Result<MutexGuard<'_, Inner>, RepositoryError> {
        self.inner.lock().map_err(|_| RepositoryError::Unavailable)
    }

    pub fn outbox(&self) -> Result<Vec<CredentialEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }

    pub fn count(&self) -> Result<usize, RepositoryError> {
        Ok(self.lock()?.items.len())
    }
}

impl CredentialRepository for InMemoryCredentialRepository {
    fn by_provider(
        &self,
        provider: CredentialProvider,
    ) -> Result<Option<Credential>, RepositoryError> {
        Ok(self.lock()?.items.get(&provider).cloned())
    }

    fn add(&self, credential: &mut Credential) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner.items.contains_key(&credential.provider()) {
            return Err(RepositoryError::AlreadyExists);
        }
        credential.set_version(1);
        inner.outbox.extend(credential.take_events());
        inner
            .items
            .insert(credential.provider(), credential.clone());
        Ok(())
    }

    fn save(&self, credential: &mut Credential) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .items
            .get(&credential.provider())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != credential.version() {
            return Err(RepositoryError::Conflict);
        }
        let next = credential
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        credential.set_version(next);
        inner.outbox.extend(credential.take_events());
        inner
            .items
            .insert(credential.provider(), credential.clone());
        Ok(())
    }

    fn remove(&self, provider: CredentialProvider) -> Result<(), RepositoryError> {
        self.lock()?.items.remove(&provider);
        Ok(())
    }
}

/// Cofre em memória, só para testes e desenvolvimento: não protege nada e
/// some quando o processo acaba. O app de verdade usa o cofre do sistema.
#[derive(Default)]
pub struct InMemoryKeychain {
    secrets: Mutex<BTreeMap<SecretReference, Zeroizing<Vec<u8>>>>,
}

impl Keychain for InMemoryKeychain {
    fn store(&self, reference: &SecretReference, secret: &[u8]) -> Result<(), KeychainError> {
        self.secrets
            .lock()
            .map_err(|_| KeychainError::Unavailable)?
            .insert(reference.clone(), Zeroizing::new(secret.to_vec()));
        Ok(())
    }

    fn read(
        &self,
        reference: &SecretReference,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError> {
        Ok(self
            .secrets
            .lock()
            .map_err(|_| KeychainError::Unavailable)?
            .get(reference)
            .cloned())
    }

    fn delete(&self, reference: &SecretReference) -> Result<(), KeychainError> {
        self.secrets
            .lock()
            .map_err(|_| KeychainError::Unavailable)?
            .remove(reference);
        Ok(())
    }
}

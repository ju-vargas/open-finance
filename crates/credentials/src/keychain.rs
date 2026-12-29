use zeroize::Zeroizing;

use crate::credential::{Credential, CredentialProvider, SecretReference};
use crate::error::RepositoryError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeychainError {
    /// O cofre do sistema não respondeu ou recusou o acesso.
    Unavailable,
}

/// O cofre nativo do sistema operacional (Keychain, Credential Manager ou
/// Secret Service): único lugar onde os segredos ficam (C3). Nos testes, é
/// trocado por uma implementação falsa.
pub trait Keychain {
    /// Grava, sobrescrevendo o que houver na referência.
    fn store(&self, reference: &SecretReference, secret: &[u8]) -> Result<(), KeychainError>;
    fn read(
        &self,
        reference: &SecretReference,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError>;
    /// Apaga; apagar o que não existe não é erro.
    fn delete(&self, reference: &SecretReference) -> Result<(), KeychainError>;
}

impl<T: Keychain + ?Sized> Keychain for std::sync::Arc<T> {
    fn store(&self, reference: &SecretReference, secret: &[u8]) -> Result<(), KeychainError> {
        (**self).store(reference, secret)
    }
    fn read(
        &self,
        reference: &SecretReference,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeychainError> {
        (**self).read(reference)
    }
    fn delete(&self, reference: &SecretReference) -> Result<(), KeychainError> {
        (**self).delete(reference)
    }
}

/// Registro das credenciais, com concorrência otimista. Uma por provedor (C1).
pub trait CredentialRepository {
    fn by_provider(
        &self,
        provider: CredentialProvider,
    ) -> Result<Option<Credential>, RepositoryError>;
    /// Insere; `AlreadyExists` se o provedor já tem credencial.
    fn add(&self, credential: &mut Credential) -> Result<(), RepositoryError>;
    /// Grava se a versão lida ainda é a gravada; senão, `Conflict`.
    fn save(&self, credential: &mut Credential) -> Result<(), RepositoryError>;
    /// Apaga o registro do provedor; apagar o que não existe não é erro.
    fn remove(&self, provider: CredentialProvider) -> Result<(), RepositoryError>;
}

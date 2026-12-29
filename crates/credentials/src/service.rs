//! Comandos de Credentials: ConfigureCredential, RemoveCredential e GetSecret.

use time::OffsetDateTime;

use crate::credential::{Credential, CredentialId, CredentialProvider, SecretReference};
use crate::error::{CredentialError, RepositoryError};
use crate::keychain::{CredentialRepository, Keychain};
use crate::secret::CredentialSecret;

/// Tentativas num conflito de versão.
const MAX_ATTEMPTS: usize = 5;

fn keychain_error<E>(_: E) -> CredentialError {
    CredentialError::KeychainUnavailable
}

fn storage_error<E>(_: E) -> CredentialError {
    CredentialError::StorageUnavailable
}

/// ConfigureCredential: grava o segredo no cofre e depois o registro. Se o
/// registro falhar, o cofre volta a ter o que tinha antes (C4). Uma credencial
/// por provedor: configurar de novo substitui (C1).
pub fn configure_credential(
    repo: &(impl CredentialRepository + ?Sized),
    keychain: &(impl Keychain + ?Sized),
    new_id: CredentialId,
    secret: CredentialSecret,
    now: OffsetDateTime,
) -> Result<(), CredentialError> {
    let provider = secret.provider();
    let reference = SecretReference::for_provider(provider);
    let previous = keychain.read(&reference).map_err(keychain_error)?;
    keychain
        .store(&reference, &secret.to_bytes())
        .map_err(keychain_error)?;
    if let Err(e) = record(repo, new_id, provider, now) {
        // Melhor esforço: o erro que importa é o do registro.
        let _ = match &previous {
            Some(old) => keychain.store(&reference, old),
            None => keychain.delete(&reference),
        };
        return Err(e);
    }
    Ok(())
}

fn record(
    repo: &(impl CredentialRepository + ?Sized),
    new_id: CredentialId,
    provider: CredentialProvider,
    now: OffsetDateTime,
) -> Result<(), CredentialError> {
    for _ in 0..MAX_ATTEMPTS {
        let result = match repo.by_provider(provider).map_err(storage_error)? {
            Some(mut credential) => {
                credential.reconfigure(now);
                repo.save(&mut credential)
            }
            None => repo.add(&mut Credential::configure(new_id.clone(), provider, now)),
        };
        match result {
            Ok(()) => return Ok(()),
            Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {}
            Err(_) => return Err(CredentialError::StorageUnavailable),
        }
    }
    Err(CredentialError::Busy)
}

/// RemoveCredential (C2): apaga o registro e depois o segredo.
pub fn remove_credential(
    repo: &(impl CredentialRepository + ?Sized),
    keychain: &(impl Keychain + ?Sized),
    provider: CredentialProvider,
) -> Result<(), CredentialError> {
    repo.remove(provider).map_err(storage_error)?;
    keychain
        .delete(&SecretReference::for_provider(provider))
        .map_err(keychain_error)
}

/// GetSecret (C3): a única porta de leitura do segredo. `None` se o provedor
/// não tem credencial.
pub fn get_secret(
    repo: &(impl CredentialRepository + ?Sized),
    keychain: &(impl Keychain + ?Sized),
    provider: CredentialProvider,
) -> Result<Option<CredentialSecret>, CredentialError> {
    let Some(credential) = repo.by_provider(provider).map_err(storage_error)? else {
        return Ok(None);
    };
    let bytes = keychain
        .read(credential.secret_reference())
        .map_err(keychain_error)?
        .ok_or(CredentialError::SecretMissing)?;
    CredentialSecret::from_bytes(provider, &bytes).map(Some)
}

/// Quando a credencial do provedor foi configurada, sem tocar no segredo.
pub fn credential_configured_at(
    repo: &(impl CredentialRepository + ?Sized),
    provider: CredentialProvider,
) -> Result<Option<OffsetDateTime>, CredentialError> {
    Ok(repo
        .by_provider(provider)
        .map_err(storage_error)?
        .map(|c| c.configured_at()))
}

/// Onde ficava a chave da API do Claude, provedor que saiu (CR2).
const RETIRED_REFERENCES: [&str; 1] = ["credential/claude-api"];

/// Apaga do cofre o segredo de todo provedor sem registro, sobra de um
/// RemoveCredential em que o cofre falhou (C5), e o dos provedores que saíram
/// (CR2). Uma falha não pula as outras limpezas; devolve a primeira. Só é
/// seguro quando ninguém está configurando uma credencial ao mesmo tempo, como
/// na abertura do app.
pub fn forget_orphan_secrets(
    repo: &(impl CredentialRepository + ?Sized),
    keychain: &(impl Keychain + ?Sized),
) -> Result<(), CredentialError> {
    let retired = RETIRED_REFERENCES.iter().map(|reference| {
        let reference = SecretReference::new(reference)?;
        keychain.delete(&reference).map_err(keychain_error)
    });
    let orphans = CredentialProvider::ALL.into_iter().map(|provider| {
        if repo.by_provider(provider).map_err(storage_error)?.is_none() {
            keychain
                .delete(&SecretReference::for_provider(provider))
                .map_err(keychain_error)?;
        }
        Ok(())
    });
    retired
        .collect::<Vec<_>>()
        .into_iter()
        .chain(orphans.collect::<Vec<_>>())
        .collect::<Result<(), CredentialError>>()
}

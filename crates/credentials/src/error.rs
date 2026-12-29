use std::fmt;

/// Erros de Credentials. Nenhum leva o segredo ou parte dele (C3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialError {
    /// Segredo vazio, longo demais, com espaço ou caractere de controle.
    InvalidSecret,
    InvalidId,
    InvalidReference,
    /// Snapshot incoerente (referência que não é a do provedor).
    InvalidSnapshot,
    KeychainUnavailable,
    StorageUnavailable,
    /// A credencial está registrada, mas o segredo não está no cofre.
    SecretMissing,
    /// Conflito de versão que não passou depois de várias tentativas.
    Busy,
}

impl fmt::Display for CredentialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSecret => "credencial inválida",
            Self::InvalidId => "identificador inválido",
            Self::InvalidReference => "referência inválida",
            Self::InvalidSnapshot => "registro de credencial inválido",
            Self::KeychainUnavailable => "cofre do sistema indisponível",
            Self::StorageUnavailable => "armazenamento indisponível",
            Self::SecretMissing => "a credencial não está no cofre do sistema",
            Self::Busy => "tente de novo",
        })
    }
}

impl std::error::Error for CredentialError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    Conflict,
    /// Já existe uma credencial deste provedor (C1).
    AlreadyExists,
    NotFound,
    Unavailable,
}

//! Porta de persistência. O Avatar carrega uma versão; gravar só dá certo se
//! ninguém gravou depois da leitura (concorrência otimista).

use crate::{Avatar, AvatarId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou depois da leitura: releia e refaça o comando.
    Conflict,
    AlreadyExists,
    NotFound,
    Unavailable,
}

pub trait AvatarRepository {
    fn by_id(&self, id: &AvatarId) -> Result<Option<Avatar>, RepositoryError>;
    fn add(&self, avatar: &mut Avatar) -> Result<(), RepositoryError>;
    fn save(&self, avatar: &mut Avatar) -> Result<(), RepositoryError>;
}

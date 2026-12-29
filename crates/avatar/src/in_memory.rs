//! Repository em memória, com concorrência otimista: para os testes e o app
//! sem banco. O Avatar não levanta eventos (AV10), então não há outbox.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::{Avatar, AvatarId, AvatarRepository, RepositoryError};

#[derive(Default)]
pub struct InMemoryAvatarRepository {
    items: Mutex<BTreeMap<AvatarId, Avatar>>,
}

impl InMemoryAvatarRepository {
    fn lock(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, BTreeMap<AvatarId, Avatar>>, RepositoryError> {
        self.items.lock().map_err(|_| RepositoryError::Unavailable)
    }
}

impl AvatarRepository for InMemoryAvatarRepository {
    fn by_id(&self, id: &AvatarId) -> Result<Option<Avatar>, RepositoryError> {
        Ok(self.lock()?.get(id).cloned())
    }

    fn add(&self, avatar: &mut Avatar) -> Result<(), RepositoryError> {
        let mut items = self.lock()?;
        if items.contains_key(avatar.id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        avatar.set_version(1);
        items.insert(avatar.id().clone(), avatar.clone());
        Ok(())
    }

    fn save(&self, avatar: &mut Avatar) -> Result<(), RepositoryError> {
        let mut items = self.lock()?;
        let stored = items.get(avatar.id()).ok_or(RepositoryError::NotFound)?;
        if stored.version() != avatar.version() {
            return Err(RepositoryError::Conflict);
        }
        let next = avatar
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        avatar.set_version(next);
        items.insert(avatar.id().clone(), avatar.clone());
        Ok(())
    }
}

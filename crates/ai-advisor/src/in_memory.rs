//! Repository em memória, com concorrência otimista, outbox e os últimos 20:
//! para os testes e o app sem banco. Tudo acontece sob o mesmo lock, como na
//! transação do SQLite.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use crate::{
    AnalysisRequest, AnalysisRequestEvent, AnalysisRequestId, AnalysisRequestRepository,
    Conversation, ConversationEvent, ConversationId, ConversationRepository, HISTORY_LIMIT,
    RepositoryError,
};

#[derive(Default)]
struct State {
    items: BTreeMap<AnalysisRequestId, AnalysisRequest>,
    outbox: Vec<AnalysisRequestEvent>,
}

impl State {
    /// Do mais recente para o mais antigo; empate pelo id, maior primeiro.
    fn newest_first(&self) -> Vec<&AnalysisRequest> {
        let mut all: Vec<&AnalysisRequest> = self.items.values().collect();
        all.sort_by(|a, b| {
            b.requested_at()
                .cmp(&a.requested_at())
                .then_with(|| b.id().cmp(a.id()))
        });
        all
    }

    fn prune(&mut self) {
        let dropped: Vec<AnalysisRequestId> = self
            .newest_first()
            .into_iter()
            .skip(HISTORY_LIMIT)
            .map(|r| r.id().clone())
            .collect();
        for id in dropped {
            self.items.remove(&id);
        }
    }
}

#[derive(Default)]
pub struct InMemoryAnalysisRequestRepository {
    state: Mutex<State>,
}

impl InMemoryAnalysisRequestRepository {
    fn lock(&self) -> Result<MutexGuard<'_, State>, RepositoryError> {
        self.state.lock().map_err(|_| RepositoryError::Unavailable)
    }

    pub fn outbox(&self) -> Result<Vec<AnalysisRequestEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }
}

impl AnalysisRequestRepository for InMemoryAnalysisRequestRepository {
    fn by_id(&self, id: &AnalysisRequestId) -> Result<Option<AnalysisRequest>, RepositoryError> {
        Ok(self.lock()?.items.get(id).cloned())
    }

    fn add(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        if state.items.contains_key(request.id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        let mut next = request.clone();
        state.outbox.extend(next.take_events());
        next.set_version(1);
        state.items.insert(next.id().clone(), next.clone());
        state.prune();
        *request = next;
        Ok(())
    }

    fn save(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        let stored = state
            .items
            .get(request.id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != request.version() {
            return Err(RepositoryError::Conflict);
        }
        let version = request
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        let mut next = request.clone();
        state.outbox.extend(next.take_events());
        next.set_version(version);
        state.items.insert(next.id().clone(), next.clone());
        *request = next;
        Ok(())
    }

    fn recent(&self) -> Result<Vec<AnalysisRequest>, RepositoryError> {
        Ok(self.lock()?.newest_first().into_iter().cloned().collect())
    }
}

#[derive(Default)]
struct Conversations {
    items: BTreeMap<ConversationId, Conversation>,
    outbox: Vec<ConversationEvent>,
}

impl Conversations {
    fn newest_first(&self) -> Vec<&Conversation> {
        let mut all: Vec<&Conversation> = self.items.values().collect();
        all.sort_by(|a, b| {
            b.started_at()
                .cmp(&a.started_at())
                .then_with(|| b.id().cmp(a.id()))
        });
        all
    }

    fn store(&mut self, conversation: &mut Conversation, version: u64) {
        let mut next = conversation.clone();
        self.outbox.extend(next.take_events());
        next.set_version(version);
        self.items.insert(next.id().clone(), next.clone());
        *conversation = next;
    }
}

#[derive(Default)]
pub struct InMemoryConversationRepository {
    state: Mutex<Conversations>,
}

impl InMemoryConversationRepository {
    fn lock(&self) -> Result<MutexGuard<'_, Conversations>, RepositoryError> {
        self.state.lock().map_err(|_| RepositoryError::Unavailable)
    }

    pub fn outbox(&self) -> Result<Vec<ConversationEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }
}

impl ConversationRepository for InMemoryConversationRepository {
    fn by_id(&self, id: &ConversationId) -> Result<Option<Conversation>, RepositoryError> {
        Ok(self.lock()?.items.get(id).cloned())
    }

    fn add(&self, conversation: &mut Conversation) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        if state.items.contains_key(conversation.id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        state.store(conversation, 1);
        let dropped: Vec<ConversationId> = state
            .newest_first()
            .into_iter()
            .skip(HISTORY_LIMIT)
            .map(|c| c.id().clone())
            .collect();
        for id in dropped {
            state.items.remove(&id);
        }
        Ok(())
    }

    fn save(&self, conversation: &mut Conversation) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        let stored = state
            .items
            .get(conversation.id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != conversation.version() {
            return Err(RepositoryError::Conflict);
        }
        let version = conversation
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        state.store(conversation, version);
        Ok(())
    }

    fn recent(&self) -> Result<Vec<Conversation>, RepositoryError> {
        Ok(self.lock()?.newest_first().into_iter().cloned().collect())
    }
}

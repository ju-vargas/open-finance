//! Porta de persistência da Conversation, com as mesmas regras da do
//! AnalysisRequest: concorrência otimista e as últimas 20 (CC2).

use crate::{Conversation, ConversationId, RepositoryError};

pub trait ConversationRepository {
    fn by_id(&self, id: &ConversationId) -> Result<Option<Conversation>, RepositoryError>;
    /// Grava uma conversa nova e, na mesma transação, apaga as mais antigas
    /// além das últimas 20.
    fn add(&self, conversation: &mut Conversation) -> Result<(), RepositoryError>;
    fn save(&self, conversation: &mut Conversation) -> Result<(), RepositoryError>;
    /// Da mais recente para a mais antiga.
    fn recent(&self) -> Result<Vec<Conversation>, RepositoryError>;
}

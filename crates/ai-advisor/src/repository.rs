//! Porta de persistência. Cada pedido carrega uma versão; gravar só dá certo
//! se ninguém gravou depois da leitura (concorrência otimista). Os eventos
//! vão para a outbox na mesma transação.

use crate::{AnalysisRequest, AnalysisRequestId};

/// Quantos pedidos ficam guardados (AI7).
pub const HISTORY_LIMIT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou depois da leitura: releia e refaça o comando.
    Conflict,
    AlreadyExists,
    NotFound,
    Unavailable,
}

pub trait AnalysisRequestRepository {
    fn by_id(&self, id: &AnalysisRequestId) -> Result<Option<AnalysisRequest>, RepositoryError>;
    /// Grava um pedido novo e, na mesma transação, apaga os mais antigos
    /// além dos últimos 20 (AI7).
    fn add(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError>;
    fn save(&self, request: &mut AnalysisRequest) -> Result<(), RepositoryError>;
    /// Do mais recente para o mais antigo.
    fn recent(&self) -> Result<Vec<AnalysisRequest>, RepositoryError>;
}

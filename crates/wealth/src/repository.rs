//! Portas de persistência. Cada Aggregate carrega uma versão; gravar só dá certo se
//! ninguém gravou depois da leitura (concorrência otimista). Os eventos vão
//! para a outbox na mesma transação (E2).

use crate::{RetirementPlan, RetirementPlanId, Wealth, WealthId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou depois da leitura: releia e refaça o comando.
    Conflict,
    AlreadyExists,
    NotFound,
    Unavailable,
}

pub trait WealthRepository {
    fn by_id(&self, id: &WealthId) -> Result<Option<Wealth>, RepositoryError>;
    fn add(&self, wealth: &mut Wealth) -> Result<(), RepositoryError>;
    fn save(&self, wealth: &mut Wealth) -> Result<(), RepositoryError>;
}

pub trait RetirementPlanRepository {
    fn by_id(&self, id: &RetirementPlanId) -> Result<Option<RetirementPlan>, RepositoryError>;
    fn add(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError>;
    fn save(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError>;
}

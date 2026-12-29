//! Portas de persistência. Cada Aggregate carrega uma versão; gravar só dá
//! certo se ninguém gravou depois da leitura (concorrência otimista).

use crate::{FixedBill, FixedBillId, SavingsBox, SavingsBoxId, SavingsGroup, SavingsGroupId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou depois da leitura: releia e refaça o comando.
    Conflict,
    AlreadyExists,
    NotFound,
    Unavailable,
}

pub trait SavingsBoxRepository {
    fn by_id(&self, id: &SavingsBoxId) -> Result<Option<SavingsBox>, RepositoryError>;
    /// Todas, inclusive as encerradas, em ordem de id.
    fn all(&self) -> Result<Vec<SavingsBox>, RepositoryError>;
    fn add(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError>;
    fn save(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError>;
}

pub trait FixedBillRepository {
    fn by_id(&self, id: &FixedBillId) -> Result<Option<FixedBill>, RepositoryError>;
    /// Todas, inclusive as removidas, em ordem de id.
    fn all(&self) -> Result<Vec<FixedBill>, RepositoryError>;
    fn add(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError>;
    fn save(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError>;
}

pub trait SavingsGroupRepository {
    fn by_id(&self, id: &SavingsGroupId) -> Result<Option<SavingsGroup>, RepositoryError>;
    /// Todos, em ordem de id.
    fn all(&self) -> Result<Vec<SavingsGroup>, RepositoryError>;
    /// Um grupo por nome: o mesmo id de novo é `AlreadyExists` (CX7).
    fn add(&self, savings_group: &mut SavingsGroup) -> Result<(), RepositoryError>;
    fn save(&self, savings_group: &mut SavingsGroup) -> Result<(), RepositoryError>;
}

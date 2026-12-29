//! Portas de persistência. Cada Aggregate carrega uma versão; gravar só dá
//! certo se ninguém gravou depois da leitura (concorrência otimista).

use time::Date;

use crate::{BillCeiling, CardId, DailyLimit, SpendingCategory, YearMonth};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou o Aggregate depois da leitura: releia e refaça o comando.
    Conflict,
    /// Regra de unicidade: já existe (um DailyLimit por mês, uma categoria por nome).
    AlreadyExists,
    NotFound,
    Unavailable,
}

pub trait DailyLimitRepository {
    fn by_month(&self, month: YearMonth) -> Result<Option<DailyLimit>, RepositoryError>;
    /// Insere um novo; falha com `AlreadyExists` se o mês já tem DailyLimit (D9).
    fn add(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError>;
    /// Grava se a versão lida ainda é a gravada; senão, `Conflict`.
    fn save(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError>;
}

pub trait SpendingCategoryRepository {
    fn by_name(&self, name: &str) -> Result<Option<SpendingCategory>, RepositoryError>;
    fn all(&self) -> Result<Vec<SpendingCategory>, RepositoryError>;
    fn add(&self, category: &mut SpendingCategory) -> Result<(), RepositoryError>;
    fn save(&self, category: &mut SpendingCategory) -> Result<(), RepositoryError>;
}

pub trait BillCeilingRepository {
    fn by_bill(
        &self,
        card_id: &CardId,
        closing: Date,
    ) -> Result<Option<BillCeiling>, RepositoryError>;
    /// Falha com `AlreadyExists` se a fatura já tem teto (BC15).
    fn add(&self, ceiling: &mut BillCeiling) -> Result<(), RepositoryError>;
    fn save(&self, ceiling: &mut BillCeiling) -> Result<(), RepositoryError>;
}

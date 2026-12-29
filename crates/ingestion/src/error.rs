use crate::money::MoneyError;
use crate::text::InvalidText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestionError {
    InvalidCurrency,
    CurrencyMismatch,
    Overflow,
    InvalidText,
    NonPositiveAmount,
    NegativeAmount,
    DateInFuture,
    /// Entrada, saque ou transferência interna: não conta em categoria (TC1).
    NotAnExpense,
    /// Pix, transferência ou nome vazio: não identifica uma loja (RN1).
    NotAStoreName,
    /// Dia fora de 1 a 31, ou fechamento igual ao vencimento (BC1).
    InvalidBillingCycle,
    /// Saque precisa estar marcado também como transferência interna.
    InvalidClassification,
    /// Estado gravado que o domínio não aceitaria.
    InvalidSnapshot,
}

impl From<MoneyError> for IngestionError {
    fn from(e: MoneyError) -> Self {
        match e {
            MoneyError::InvalidCurrency => Self::InvalidCurrency,
            MoneyError::CurrencyMismatch => Self::CurrencyMismatch,
            MoneyError::Overflow => Self::Overflow,
        }
    }
}

impl From<InvalidText> for IngestionError {
    fn from(_: InvalidText) -> Self {
        Self::InvalidText
    }
}

/// Erros das portas de persistência. Cada Aggregate carrega uma versão; gravar
/// só dá certo se ninguém gravou depois da leitura (concorrência otimista).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryError {
    /// Outro gravou o Aggregate depois da leitura: releia e refaça.
    Conflict,
    /// Regra de unicidade (id ou hash já existe).
    AlreadyExists,
    NotFound,
    Unavailable,
}

use std::fmt;

use crate::MoneyError;

/// Recusa por regra do Goals. Sem dados financeiros.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalsError {
    /// Só BRL (I5) e a mesma moeda em toda a caixinha ou conta.
    CurrencyMismatch,
    NonPositiveGoal,
    /// Prazo num mês anterior ao atual (G11).
    DeadlineInPast,
    NegativeAmount,
    NonPositiveAmount,
    ZeroYield,
    /// O guardado ficaria negativo (G14).
    NegativeSavedAmount,
    InvalidText,
    InvalidDay,
    /// Caixinha encerrada (G9).
    Closed,
    /// Conta fixa removida (G9).
    Removed,
    /// A caixinha já foi ligada por valor e data neste mês (G12).
    AlreadyLinkedThisMonth,
    /// A conta já tem outra transação de pagamento neste mês (G4, G12).
    AlreadyPaidThisMonth,
    /// Aporte ou resgate com data anterior à criação da caixinha: já está no
    /// valor inicial (SL5).
    BeforeCreation,
    /// As partes informadas passam do total do grupo (CX7).
    SharesAboveTotal,
    /// A mesma caixinha duas vezes na divisão (CX7).
    RepeatedBox,
    /// O movimento não está sem caixinha (CX7).
    NotPending,
    /// O movimento já foi atribuído a outra parte (CX7).
    AlreadyAssigned,
    /// Partes que não somam o movimento, uma parte só ou parte sem valor (CX11).
    InvalidSplit,
    /// O resgate é maior que a parte escolhida (CX7).
    ShareTooSmall,
    /// A caixinha é de outro grupo, ou de nenhum (CX8).
    OtherGroup,
    /// A caixinha segue o banco: rendimento digitado não vale (CX8).
    LinkedToGroup,
    /// O grupo foi desligado do banco (UG1).
    GroupRemoved,
    /// Só um grupo desligado pode ser ligado de novo (UG3).
    GroupNotRemoved,
    /// Mover só entre o "fora" e uma caixinha (MV1).
    InvalidMove,
    /// Estado gravado que o domínio não aceitaria (P6).
    InvalidSnapshot,
    Overflow,
}

impl From<MoneyError> for GoalsError {
    fn from(e: MoneyError) -> Self {
        match e {
            MoneyError::InvalidCurrency | MoneyError::CurrencyMismatch => Self::CurrencyMismatch,
            MoneyError::Overflow => Self::Overflow,
        }
    }
}

impl fmt::Display for GoalsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CurrencyMismatch => "moeda diferente de BRL",
            Self::NonPositiveGoal => "a meta precisa ser maior que zero",
            Self::DeadlineInPast => "o prazo não pode ser de um mês que já passou",
            Self::NegativeAmount => "valor negativo",
            Self::NonPositiveAmount => "o valor precisa ser maior que zero",
            Self::ZeroYield => "o rendimento não pode ser zero",
            Self::NegativeSavedAmount => "o valor guardado ficaria negativo",
            Self::InvalidText => "texto vazio, longo demais ou com caractere de controle",
            Self::InvalidDay => "dia fora de 1 a 31",
            Self::Closed => "caixinha encerrada",
            Self::Removed => "conta fixa removida",
            Self::AlreadyLinkedThisMonth => {
                "a caixinha já tem um aporte ligado por valor neste mês"
            }
            Self::AlreadyPaidThisMonth => "a conta já tem um pagamento neste mês",
            Self::BeforeCreation => "a transação é de antes da criação da caixinha",
            Self::SharesAboveTotal => "as partes passam do total do banco",
            Self::RepeatedBox => "a mesma caixinha aparece duas vezes",
            Self::NotPending => "o movimento não está sem caixinha",
            Self::AlreadyAssigned => "o movimento já é de outra parte",
            Self::InvalidSplit => "as partes precisam somar o valor do movimento",
            Self::ShareTooSmall => "o resgate é maior que a parte",
            Self::OtherGroup => "a caixinha não é deste grupo",
            Self::LinkedToGroup => "a caixinha segue o banco",
            Self::GroupRemoved => "o grupo foi desligado do banco",
            Self::GroupNotRemoved => "o grupo não está desligado",
            Self::InvalidMove => "mover só entre o fora e uma caixinha",
            Self::InvalidSnapshot => "estado gravado inválido",
            Self::Overflow => "valor fora do limite",
        })
    }
}

impl std::error::Error for GoalsError {}

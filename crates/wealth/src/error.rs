use std::fmt;

/// Recusas do Wealth (WL3). Sem dados financeiros.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WealthError {
    /// O patrimônio é em reais.
    CurrencyMismatch,
    NegativeValue,
    /// Nome vazio, longo demais ou com caractere de controle.
    InvalidAssetName,
    /// Ticker longo demais ou com caractere de controle.
    InvalidTicker,
    Overflow,
    /// Estado gravado que não passa nas regras.
    InvalidSnapshot,
}

impl fmt::Display for WealthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CurrencyMismatch => "moeda diferente da do patrimônio",
            Self::NegativeValue => "valor negativo",
            Self::InvalidAssetName => "nome do ativo inválido",
            Self::InvalidTicker => "ticker inválido",
            Self::Overflow => "valor fora do limite",
            Self::InvalidSnapshot => "estado gravado inválido",
        })
    }
}

impl std::error::Error for WealthError {}

/// Recusas do RetirementPlan (RP3, RP4, RP8). Sem dados financeiros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetirementPlanError {
    /// Idade fora de 0 a 120.
    InvalidAge,
    RetirementAgeNotAfterCurrent,
    /// Renda mensal desejada zero, negativa ou com mais de 2 casas.
    InvalidIncome,
    /// Aporte mensal negativo ou com mais de 2 casas.
    InvalidContribution,
    /// Rentabilidade real fora de (−100, 100] ou com mais de 4 casas.
    InvalidReturn,
    /// Taxa de retirada fora de (0, 100] ou com mais de 4 casas.
    InvalidWithdrawalRate,
    /// Patrimônio usado em outra moeda ou negativo.
    InvalidWealth,
    Overflow,
    /// Estado gravado que não passa nas regras.
    InvalidSnapshot,
}

impl fmt::Display for RetirementPlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidAge => "idade fora de 0 a 120",
            Self::RetirementAgeNotAfterCurrent => {
                "a idade da aposentadoria precisa ser maior que a atual"
            }
            Self::InvalidIncome => "renda mensal desejada inválida",
            Self::InvalidContribution => "aporte mensal inválido",
            Self::InvalidReturn => "rentabilidade real anual inválida",
            Self::InvalidWithdrawalRate => "taxa de retirada inválida",
            Self::InvalidWealth => "patrimônio inválido",
            Self::Overflow => "valor fora do limite",
            Self::InvalidSnapshot => "estado gravado inválido",
        })
    }
}

impl std::error::Error for RetirementPlanError {}

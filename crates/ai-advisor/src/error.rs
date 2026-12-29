use std::fmt;

/// Recusas do AnalysisRequest (AI1, AI4, AI5). Sem dados financeiros.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisRequestError {
    /// Não há o que analisar no tipo pedido (AI4).
    NothingToAnalyze,
    /// O texto montado tem algo com cara de identificador (AI1).
    IdentifierInText,
    /// Nomes da legenda que não batem com os números ou inválidos (AI9).
    InvalidLegend,
    /// Resposta vazia, longa demais ou com caractere de controle (AI5).
    InvalidResponse,
    Overflow,
    /// Estado gravado que não passa nas regras.
    InvalidSnapshot,
}

impl fmt::Display for AnalysisRequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NothingToAnalyze => "não há dados para esse pedido",
            Self::IdentifierInText => "o texto do pedido tem um identificador",
            Self::InvalidLegend => "legenda inválida",
            Self::InvalidResponse => "resposta inválida",
            Self::Overflow => "valor fora do limite",
            Self::InvalidSnapshot => "estado gravado inválido",
        })
    }
}

impl std::error::Error for AnalysisRequestError {}

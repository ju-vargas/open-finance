//! Aggregate **AnalysisRequest**: o pedido do usuário, o texto montado e a
//! resposta que ele colar de volta, mantidos juntos (IA1).

use time::OffsetDateTime;

use crate::{
    AnalysisData, AnalysisRequestError, AnalysisRequestEvent, AnalysisRequestId, LegendEntry,
    LocalNames, contains_identifier,
};

const MAX_RESPONSE_CHARS: usize = 100_000;

/// Tipo de um pedido à IA (Value Object). Os nomes vão para o banco.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "snake_case")
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnalysisType {
    LongTermPlans,
    SavingsBoxBudget,
    StockResearch,
}

impl AnalysisType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LongTermPlans => "long_term_plans",
            Self::SavingsBoxBudget => "savings_box_budget",
            Self::StockResearch => "stock_research",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::LongTermPlans,
            Self::SavingsBoxBudget,
            Self::StockResearch,
        ]
        .into_iter()
        .find(|t| t.as_str() == text)
    }
}

/// Não vazia, até 100.000 caracteres, sem controle fora de \n e \t (AI5).
fn valid_response(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_RESPONSE_CHARS
        && !text
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
}

/// O estado do AnalysisRequest, só dados.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisRequestSnapshot {
    pub id: AnalysisRequestId,
    #[cfg_attr(feature = "serde", serde(rename = "type"))]
    pub analysis_type: AnalysisType,
    pub requested_at: OffsetDateTime,
    pub aggregated_data: String,
    pub legend: Vec<LegendEntry>,
    pub response: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AnalysisRequest {
    id: AnalysisRequestId,
    analysis_type: AnalysisType,
    requested_at: OffsetDateTime,
    /// Sempre passou pela conferência do AI1 (invariante).
    aggregated_data: String,
    /// Só no app, nunca no texto (AI9).
    legend: Vec<LegendEntry>,
    response: Option<String>,
    version: u64,
    events: Vec<AnalysisRequestEvent>,
}

impl AnalysisRequest {
    /// RequestAnalysis: monta o texto a partir dos dados já agregados e a
    /// legenda a partir dos nomes. Numa recusa, o pedido não nasce (AI4, AI9).
    pub fn request(
        id: AnalysisRequestId,
        data: &AnalysisData,
        names: &LocalNames,
        requested_at: OffsetDateTime,
    ) -> Result<Self, AnalysisRequestError> {
        let analysis_type = data.analysis_type();
        let aggregated_data = data.render()?;
        let legend = data.legend(names)?;
        Ok(Self {
            events: vec![AnalysisRequestEvent::AnalysisRequested {
                analysis_request_id: id.clone(),
                occurred_on: requested_at,
                analysis_type,
            }],
            id,
            analysis_type,
            requested_at,
            aggregated_data,
            legend,
            response: None,
            version: 0,
        })
    }

    /// Guarda a resposta colada, trocando a anterior (AI5).
    pub fn answer(
        &mut self,
        response: &str,
        now: OffsetDateTime,
    ) -> Result<(), AnalysisRequestError> {
        if !valid_response(response) {
            return Err(AnalysisRequestError::InvalidResponse);
        }
        self.response = Some(response.to_owned());
        self.events.push(AnalysisRequestEvent::AnalysisAnswered {
            analysis_request_id: self.id.clone(),
            occurred_on: now,
            response: response.to_owned(),
        });
        Ok(())
    }

    /// Reconstrói pelas mesmas regras, sem levantar evento.
    pub fn restore(s: AnalysisRequestSnapshot) -> Result<Self, AnalysisRequestError> {
        let invalid = AnalysisRequestError::InvalidSnapshot;
        if s.aggregated_data.trim().is_empty() || contains_identifier(&s.aggregated_data) {
            return Err(invalid);
        }
        if s.response.as_deref().is_some_and(|r| !valid_response(r)) {
            return Err(invalid);
        }
        Ok(Self {
            id: s.id,
            analysis_type: s.analysis_type,
            requested_at: s.requested_at,
            aggregated_data: s.aggregated_data,
            legend: s.legend,
            response: s.response,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn snapshot(&self) -> AnalysisRequestSnapshot {
        AnalysisRequestSnapshot {
            id: self.id.clone(),
            analysis_type: self.analysis_type,
            requested_at: self.requested_at,
            aggregated_data: self.aggregated_data.clone(),
            legend: self.legend.clone(),
            response: self.response.clone(),
        }
    }

    pub fn id(&self) -> &AnalysisRequestId {
        &self.id
    }

    pub fn analysis_type(&self) -> AnalysisType {
        self.analysis_type
    }

    pub fn requested_at(&self) -> OffsetDateTime {
        self.requested_at
    }

    /// O texto que o usuário leva ao Claude.
    pub fn aggregated_data(&self) -> &str {
        &self.aggregated_data
    }

    pub fn legend(&self) -> &[LegendEntry] {
        &self.legend
    }

    pub fn response(&self) -> Option<&str> {
        self.response.as_deref()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<AnalysisRequestEvent> {
        std::mem::take(&mut self.events)
    }
}

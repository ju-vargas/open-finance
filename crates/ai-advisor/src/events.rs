//! Domain Events do AnalysisRequest.

use time::OffsetDateTime;

use crate::{AnalysisRequestId, AnalysisType};

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisRequestEvent {
    /// O pedido foi montado e entregue ao usuário (IA1).
    AnalysisRequested {
        analysis_request_id: AnalysisRequestId,
        occurred_on: OffsetDateTime,
        #[cfg_attr(feature = "serde", serde(rename = "type"))]
        analysis_type: AnalysisType,
    },
    /// O usuário colou a resposta do Claude, que foi guardada (AI5).
    AnalysisAnswered {
        analysis_request_id: AnalysisRequestId,
        occurred_on: OffsetDateTime,
        response: String,
    },
}

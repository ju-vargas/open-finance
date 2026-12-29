//! Bounded Context **On-Demand AI** (Generic).
//!
//! Monta, a pedido do usuário, o texto que ele leva ao Claude, só com dados
//! agregados e anonimizados, e guarda a resposta que ele colar de volta
//! (IA1), com a legenda local dos rótulos (AI9). Também guarda a conversa com o
//! Claude (CC2). Domínio puro: não lê o relógio, não acessa banco, rede nem
//! cofre, e não chama o Claude.
#![forbid(unsafe_code)]

mod analysis_request;
mod anonymized_data;
mod conversation;
mod conversation_repository;
mod error;
mod events;
mod financial_summary;
mod ids;
pub mod in_memory;
mod known_categories;
mod labels;
mod legend;
mod personal_data;
mod repository;

pub use analysis_request::{AnalysisRequest, AnalysisRequestSnapshot, AnalysisType};
pub use anonymized_data::{
    AnalysisData, FixedBillFigures, PositionFigures, RetirementFigures, SavingsBoxFigures,
    contains_identifier,
};
pub use conversation::{
    Conversation, ConversationError, ConversationEvent, ConversationSnapshot, MAX_QUESTION_CHARS,
    MAX_QUESTIONS, PreparedQuestion, Turn, TurnSnapshot,
};
pub use conversation_repository::ConversationRepository;
pub use error::AnalysisRequestError;
pub use events::AnalysisRequestEvent;
pub use financial_summary::{CategoryFigures, FinancialSummary, LimitFigures, SummaryNames};
pub use ids::{AnalysisRequestId, ConversationId, InvalidId};
pub use legend::{InvalidLegendEntry, LegendEntry, LocalNames};
pub use repository::{AnalysisRequestRepository, HISTORY_LIMIT, RepositoryError};

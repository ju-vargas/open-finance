//! Bounded Context **Wealth and Retirement** (Supporting).
//!
//! Consolida as posições de investimento e de ações vindas do Open Finance e
//! gera o plano de aposentadoria a partir do questionário.
//! Domínio puro: não lê o relógio, não acessa banco, rede nem cofre.
#![forbid(unsafe_code)]

mod error;
mod events;
mod ids;
pub mod in_memory;
mod money;
mod repository;
mod retirement_plan;
mod wealth;

pub use error::{RetirementPlanError, WealthError};
pub use events::{RetirementPlanEvent, WealthEvent};
pub use ids::{InvalidId, InvestmentPositionId, RetirementPlanId, WealthId};
pub use money::{Currency, Money, MoneyError};
pub use repository::{RepositoryError, RetirementPlanRepository, WealthRepository};
pub use retirement_plan::{
    Questionnaire, QuestionnaireAnswer, QuestionnaireInput, RetirementPlan, RetirementPlanSnapshot,
    RetirementProjection,
};
pub use wealth::{
    AssetClass, CURRENCY, ConsolidatedPosition, PositionReading, Wealth, WealthSnapshot,
};

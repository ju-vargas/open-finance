//! Domain Events do Wealth e do RetirementPlan.

use time::OffsetDateTime;

use crate::{Money, RetirementPlanId, RetirementProjection, WealthId};

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WealthEvent {
    /// O patrimônio foi consolidado com o total igual à soma das posições.
    WealthConsolidated {
        wealth_id: WealthId,
        occurred_on: OffsetDateTime,
        total: Money,
    },
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetirementPlanEvent {
    /// O usuário respondeu o questionário e o plano foi gerado (RP10).
    RetirementPlanGenerated {
        retirement_plan_id: RetirementPlanId,
        occurred_on: OffsetDateTime,
        result: RetirementProjection,
    },
}

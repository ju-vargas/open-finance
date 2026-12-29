//! Bounded Context **Avatar** (Supporting).
//!
//! Mostra a saúde financeira de relance: interpreta o cumprimento do limite
//! do dia e das metas e contas do mês, sem calcular nenhum deles. Domínio
//! puro: não lê o relógio, não acessa banco, rede nem cofre (AV1).
#![forbid(unsafe_code)]

mod avatar;
mod ids;
pub mod in_memory;
mod repository;
mod year_month;

pub use avatar::{Avatar, AvatarSnapshot, AvatarState};
pub use ids::{AvatarId, FixedBillId, InvalidId, SavingsBoxId};
pub use repository::{AvatarRepository, RepositoryError};
pub use year_month::YearMonth;

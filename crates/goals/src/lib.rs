//! Bounded Context **Goals** (Supporting).
//!
//! Caixinhas com meta e prazo, o aporte mensal de cada uma, e as contas fixas
//! do mês. Domínio puro: não lê o relógio, não acessa banco, rede nem cofre.
//! "Hoje" e "agora" chegam como parâmetro (G8).
#![forbid(unsafe_code)]

mod error;
mod events;
mod fixed_bill;
mod ids;
pub mod in_memory;
mod money;
mod recognition;
mod repository;
mod savings_box;
mod savings_group;
mod suggestion;
mod text;
mod year_month;

pub use error::GoalsError;
pub use events::GoalsEvent;
pub use fixed_bill::{BillState, FixedBill, FixedBillDetails, FixedBillSnapshot, FixedBillStatus};
pub use ids::{FixedBillId, InvalidId, SavingsBoxId, SavingsGroupId, TransactionId};
pub use money::{Currency, Money, MoneyError};
pub use recognition::{Candidate, Recognition, TransactionToMatch, recognize};
pub use repository::{
    FixedBillRepository, RepositoryError, SavingsBoxRepository, SavingsGroupRepository,
};
pub use savings_box::{
    Contribution, MatchKind, MovementKind, SavingsBox, SavingsBoxDetails, SavingsBoxMovement,
    SavingsBoxSnapshot, SavingsBoxStatus, Withdrawal, group_movement_id,
};
pub use savings_group::{
    AssignedMovement, AssignedShare, BoxShare, GroupMovement, GroupMovementKind, Holder, Holding,
    PositionReading, SavingsGroup, SavingsGroupSnapshot,
};
pub use suggestion::{SuggestedFixedBill, suggest_fixed_bills, suggestion_window_start};
pub use year_month::YearMonth;

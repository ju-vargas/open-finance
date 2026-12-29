//! Domain Events do Goals.

use time::{Date, OffsetDateTime};

use crate::{
    AssignedShare, BoxShare, FixedBillId, FixedBillStatus, GroupMovement, Holder, Money,
    SavingsBoxId, SavingsBoxMovement, SavingsGroupId, TransactionId, YearMonth,
};

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoalsEvent {
    SavingsBoxCreated {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        goal: Money,
        deadline: Date,
        monthly_contribution: Money,
    },
    ContributionRecorded {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        amount: Money,
        transaction_id: TransactionId,
        /// O mês da transação do aporte (G16).
        month: YearMonth,
    },
    MonthlyContributionRecalculated {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        monthly_contribution: Money,
    },
    /// G7, G9.
    SavingsBoxUpdated {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        monthly_contribution: Money,
    },
    /// G7, G9.
    SavingsBoxClosed {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
    },
    /// G2, G14: resgate ou rendimento.
    SavingsBoxBalanceUpdated {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        movement: SavingsBoxMovement,
        saved_amount: Money,
    },
    FixedBillRegistered {
        fixed_bill_id: FixedBillId,
        occurred_on: OffsetDateTime,
        amount: Money,
        due_day: u8,
    },
    /// Com `transactionId` (D5).
    FixedBillPaid {
        fixed_bill_id: FixedBillId,
        occurred_on: OffsetDateTime,
        amount: Money,
        month_status: FixedBillStatus,
        transaction_id: TransactionId,
    },
    /// G7, G9.
    FixedBillUpdated {
        fixed_bill_id: FixedBillId,
        occurred_on: OffsetDateTime,
        amount: Money,
        due_day: u8,
    },
    /// G7, G9.
    FixedBillRemoved {
        fixed_bill_id: FixedBillId,
        occurred_on: OffsetDateTime,
    },
    /// G5, OV1: não paga 2 dias depois do vencimento.
    FixedBillOverdue {
        fixed_bill_id: FixedBillId,
        occurred_on: OffsetDateTime,
        month: YearMonth,
    },
    /// G5, OV2: o dia do aporte passou sem o aporte do mês.
    ContributionMissed {
        savings_box_id: SavingsBoxId,
        occurred_on: OffsetDateTime,
        month: YearMonth,
    },
    /// CX7.
    SavingsGroupCreated {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
    },
    /// CX7: o banco mostrou uma aplicação ou um resgate sem caixinha.
    GroupMovementDetected {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        movement: GroupMovement,
    },
    /// CX7: a caixinha que fica com o movimento reage (CX8).
    GroupMovementAssigned {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        movement: GroupMovement,
        holder: Holder,
        /// Com caixinha: a parte dela depois do movimento, com a versão.
        assigned: Option<AssignedShare>,
    },
    /// CX11: o movimento virou partes sem caixinha.
    GroupMovementSplit {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        number: u64,
        parts: Vec<GroupMovement>,
    },
    /// CX7: devolução; o movimento voltou a ficar sem caixinha.
    GroupMovementReturned {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        number: u64,
    },
    /// CX7: as partes de todas as caixinhas, com versão crescente (CX8).
    SavingsGroupShared {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        version: u64,
        shares: Vec<BoxShare>,
    },
    /// MV1: um valor mudou de dono entre o "fora" e uma caixinha; a caixinha
    /// fica com a parte nova como numa edição (MV2).
    GroupShareMoved {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        from: Holder,
        to: Holder,
        amount: Money,
        assigned: AssignedShare,
    },
    /// UG1: o grupo foi desligado; as caixinhas que tinham parte se soltam (UG2).
    SavingsGroupRemoved {
        savings_group_id: SavingsGroupId,
        occurred_on: OffsetDateTime,
        savings_box_ids: Vec<SavingsBoxId>,
    },
}

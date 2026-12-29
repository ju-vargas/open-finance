//! Bounded Context **Ingestion** (Supporting).
//!
//! Traz do Open Finance contas, cartões, transações e posições, recebe os
//! gastos em dinheiro físico, deduplica por hash e marca as transferências
//! internas. Domínio puro: a fonte de dados entra por uma porta.
#![forbid(unsafe_code)]

mod account;
mod billing_cycle;
mod card;
mod card_bills;
mod cash_expense;
mod category_rule;
mod error;
mod events;
mod ids;
pub mod in_memory;
mod installment_schedule;
mod internal_transfer;
mod investment_position;
mod money;
mod repository;
mod sync;
mod text;
mod transaction;

pub use account::{Account, AccountKind, AccountSnapshot};
pub use billing_cycle::{BillDates, BillingCycle};
pub use card::{BillingCycleSnapshot, Card, CardSnapshot, FutureInstallment};
pub use card_bills::{
    CardBills, ClosedBill, DatedBill, LaterBill, OpenBill, card_transactions, charged_installments,
    update_card_bills,
};
pub use cash_expense::{
    CashExpense, CashExpenseSnapshot, NewCashExpense, RecordCashExpenseError, RecordOutcome,
    record_cash_expense,
};
pub use category_rule::{
    CategoryRule, CategoryRuleSnapshot, CategoryRules, SetCategoryRuleError, apply_category_rules,
    category_rule_name, set_category_rule,
};
pub use error::{IngestionError, RepositoryError};
pub use events::{ExpenseId, IngestionEvent};
pub use ids::{
    AccountId, CardId, CashExpenseId, CategoryRuleId, InvalidId, InvestmentPositionId,
    TransactionId,
};
pub use installment_schedule::{
    InstallmentPurchase, InstallmentSchedule, ScheduledBill, ScheduledInstallment,
    installment_schedule,
};
pub use internal_transfer::{
    AccountMovement, ClassificationInput, PairCandidate, classify, find_internal_pair,
};
pub use investment_position::{
    AssetClass, FetchedPosition, InvestmentPosition, InvestmentPositionSnapshot,
};
pub use money::{Currency, Money, MoneyError};
pub use repository::{
    AccountRepository, CardRepository, CashExpenseRepository, CategoryRuleRepository,
    InvestmentPositionRepository, TransactionRepository,
};
pub use sync::{
    OpenFinanceSource, SourceAccount, SourceCard, SourceError, SourceInstallment, SourcePosition,
    SourceSnapshot, SourceTransaction, SyncError, SyncReport, sync_open_finance,
};
pub use text::InvalidText;
pub use transaction::{
    Classification, CounterpartyName, NewTransaction, Transaction, TransactionHash,
    TransactionSnapshot, TransactionSource,
};

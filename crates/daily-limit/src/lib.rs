//! Bounded Context **Daily Limit** (Core Domain).
//!
//! Responde quanto o usuário pode gastar hoje. Domínio puro: não lê o relógio,
//! não acessa banco, rede nem cofre. "Hoje" e "agora" chegam como parâmetro.
#![forbid(unsafe_code)]

mod bill_ceiling;
mod card_budget;
mod daily_limit;
mod ids;
pub mod in_memory;
pub mod inbound;
mod income_search;
mod money;
mod repository;
mod spending_category;
mod year_month;

pub use bill_ceiling::{
    BillCeiling, BillCeilingError, BillCeilingEvent, BillCeilingSnapshot, CeilingStatus,
};
pub use card_budget::{CardBudget, split_purchase};
pub use daily_limit::{
    AccountKind, DailyLimit, DailyLimitError, DailyLimitEvent, DailyLimitId, DailyLimitSnapshot,
    DatedBill, DayLimit, ExpectedIncome, ExpectedIncomeSnapshot, ExpenseSnapshot,
    FixedBillSnapshot, ForecastIncome, GoalContributionSnapshot, LimitBreakdown, MarkingSnapshot,
    NextMonthForecast,
};
pub use ids::{
    AccountId, CardId, CashExpenseId, ExpectedIncomeId, FixedBillId, InvalidId, SavingsBoxId,
    SpendingCategoryId, TransactionId,
};
pub use income_search::income_deposits;
pub use money::{Currency, Money, MoneyError};
pub use repository::{
    BillCeilingRepository, DailyLimitRepository, RepositoryError, SpendingCategoryRepository,
};
pub use spending_category::{
    CountedExpense, Deviation, DeviationSnapshot, MonthlySpending, SpendingCategory,
    SpendingCategoryError, SpendingCategoryEvent, SpendingCategorySnapshot,
};
pub use year_month::YearMonth;

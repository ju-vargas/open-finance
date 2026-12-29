//! Serviços de aplicação: a única porta que a interface usa (DECISIONS S1).
//!
//! Liga Ingestion, Goals, Daily Limit, Avatar e Wealth pela outbox (E2, GW1,
//! AV4, WL6), dá ao plano de aposentadoria o patrimônio de agora (RP8) e
//! monta os pedidos à IA com os dados de agora (AI11).
//! Os contextos não dependem um do outro: a tradução dos eventos acontece aqui.
#![forbid(unsafe_code)]

mod analysis;
mod app;
mod avatar_link;
mod bill_ceilings;
mod calendar;
mod card_budget;
mod cards;
mod categories;
mod category_change;
mod category_rules;
mod clock;
mod conversation;
mod credentials;
mod delivery;
mod distribution;
mod entries;
mod goals_link;
mod goals_services;
mod months;
mod open_finance;
mod query;
mod reactions;
mod retirement;
mod salary;
mod savings_group_services;
mod statement;
mod suggestions;
mod translate;
mod wealth_link;

pub use ::ai_advisor::{AnalysisType, MAX_QUESTION_CHARS, PreparedQuestion};
pub use ::avatar::AvatarState;
pub use ::credentials::CredentialProvider;
pub use analysis::{AnalysisLegendView, AnalysisRequestView};
pub use app::{App, AppError, IngestionStorage, SyncSummary};
pub use avatar_link::{AvatarView, DailyLimitEventLog};
pub use bill_ceilings::BillCeilingView;
pub use calendar::{
    AccountFlowView, CalendarDayView, CalendarEventKind, CalendarEventView, CalendarView,
    CardLeftView, CardPurchasesView, DayPhase, LimitPeriodView, MonthForecastView,
    MonthSummaryView, PerDayView, PurchasePeriodView, SpendableView,
};
pub use card_budget::{
    BudgetBillView, BudgetCardView, CardBudgetView, MAX_PURCHASE_INSTALLMENTS, OffCardExpenseView,
    SimulatedInstallmentView,
};
pub use cards::{
    CardBillsView, CardView, ClosedBillView, InstallmentPurchaseView, InstallmentScheduleView,
    InstallmentView, LaterBillView, OpenBillView, ScheduledBillView,
};
pub use categories::{
    CategoryExpenseView, CategoryHistoryView, CategorySpendingView, PaidWithView,
    SpendingHistoryView,
};
pub use category_change::ExpenseKey;
pub use category_rules::CategoryRuleView;
pub use clock::Clock;
pub use conversation::{Assistant, AssistantError, ConversationTurnView, ConversationView};
pub use credentials::CredentialStatusView;
pub use daily_limit::CeilingStatus;
pub use delivery::{
    Consumer, DeliveryError, DeliveryStore, DispatchReport, Dispatcher, EventLog,
    InMemoryDeliveryStore, Refusal, Targets,
};
pub use distribution::{
    WealthClassView, WealthDistributionView, WealthGroupPartView, WealthPartView, WealthShareView,
};
pub use entries::{
    BeforeIncomeView, CashExpenseOutcome, ExpectedIncomeView, LimitBreakdownView, TwoMonthsView,
};
pub use goals_link::{
    DEFAULT_CONTRIBUTION_DAY, GoalsEventLog, GoalsSettings, GoalsStorage, InMemoryGoalsSettings,
    InMemoryTieStore, PendingTie, TieStore, TieStoreError,
};
pub use goals_services::{
    FixedBillInput, FixedBillView, GoalCandidateKind, GoalCandidateView, GoalTieView,
    SavingsBoxInput, SavingsBoxStatusView, SavingsBoxView,
};
pub use months::{current_daily_limit, spending_category_named};
pub use open_finance::{
    ConnectionId, ConnectionSettings, InMemoryConnectionSettings, InvalidConnectionId,
    MAX_CONNECTIONS, OpenFinanceConnector, SettingsError,
};
pub use query::TodayLimitView;
pub use reactions::{Failure, RefusalReason};
pub use retirement::{RetirementPlanView, RetirementQuestionnaireInput};
pub use salary::{SalaryDepositView, SalaryPart};
pub use savings_group_services::{
    BankGroupOption, BankPlaceView, BoxPlacement, GroupMovementKindView, GroupMovementPart,
    GroupMovementView, GroupShareView, GroupSplit, SavingsGroupView, ShareDirection,
};
pub use statement::{StatementEntryView, StatementMark, StatementSourceView, StatementView};
pub use suggestions::{
    DismissedSuggestions, InMemoryDismissedSuggestions, SuggestedFixedBillView,
    SuggestionStoreError,
};
pub use translate::{DailyLimitInbound, TranslationError, translate};
pub use wealth_link::{AssetClassView, WealthPositionView, WealthView};

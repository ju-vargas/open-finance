//! Os repositórios de cada contexto sobre o SQLite. O estado vai em JSON e
//! volta pelo `restore` do domínio, que valida tudo de novo (P1).

use ai_advisor::{
    AnalysisRequest, AnalysisRequestId, AnalysisRequestRepository, AnalysisRequestSnapshot,
    Conversation, ConversationId, ConversationRepository, ConversationSnapshot, HISTORY_LIMIT,
};
use app::{
    Consumer, DailyLimitEventLog, DeliveryError, DeliveryStore, DismissedSuggestions, EventLog,
    GoalsEventLog, PendingTie, Refusal, RefusalReason, SuggestionStoreError, TieStore,
    TieStoreError,
};
use avatar::{Avatar, AvatarId, AvatarRepository, AvatarSnapshot};
use credentials::{Credential, CredentialProvider, CredentialRepository, CredentialSnapshot};
use daily_limit::{
    BillCeiling, BillCeilingRepository, BillCeilingSnapshot, DailyLimit, DailyLimitEvent,
    DailyLimitRepository, DailyLimitSnapshot, SpendingCategory, SpendingCategoryRepository,
    SpendingCategorySnapshot, YearMonth,
};
use goals::{
    Candidate, FixedBill, FixedBillId, FixedBillRepository, FixedBillSnapshot, GoalsEvent,
    MatchKind, SavingsBox, SavingsBoxId, SavingsBoxRepository, SavingsBoxSnapshot, SavingsGroup,
    SavingsGroupId, SavingsGroupRepository, SavingsGroupSnapshot,
};
use ingestion::{
    Account, AccountId, AccountRepository, AccountSnapshot, Card, CardId, CardRepository,
    CardSnapshot, CashExpense, CashExpenseId, CashExpenseRepository, CashExpenseSnapshot,
    CategoryRule, CategoryRuleId, CategoryRuleRepository, CategoryRuleSnapshot, IngestionEvent,
    InvestmentPosition, InvestmentPositionId, InvestmentPositionRepository,
    InvestmentPositionSnapshot, Transaction, TransactionHash, TransactionId, TransactionRepository,
    TransactionSnapshot,
};
use std::collections::BTreeSet;
use wealth::{
    RetirementPlan, RetirementPlanId, RetirementPlanRepository, RetirementPlanSnapshot, Wealth,
    WealthId, WealthRepository, WealthSnapshot,
};

use rusqlite::OptionalExtension;
use serde::de::DeserializeOwned;
use time::Date;

use super::{Fail, SqliteStore, StoredRow, to_json, unavailable};

const INGESTION: &str = "ingestion";
const DAILY_LIMIT: &str = "daily_limit";
const SPENDING_CATEGORY: &str = "spending_category";
/// Os eventos do teto não têm consumidor: saem depois de 30 dias (P5).
const BILL_CEILING: &str = "bill_ceiling";
const CREDENTIALS: &str = "credentials";
const GOALS: &str = "goals";
/// O Avatar não levanta eventos (AV10): nada é gravado com esta origem.
const AVATAR: &str = "avatar";
/// O WealthConsolidated ainda não tem consumidor: sai depois de 30 dias (P5).
const WEALTH: &str = "wealth";
/// O RetirementPlanGenerated ainda não tem consumidor: sai depois de 30 dias
/// (P5, RP10).
const RETIREMENT: &str = "retirement";
/// Os eventos dos pedidos à IA não têm consumidor: saem depois de 30 dias
/// (P5, AI12).
const ANALYSIS: &str = "analysis";
const CONVERSATION: &str = "conversation";

/// JSON do banco -> snapshot -> Aggregate validado, com a versão gravada.
fn restore<S: DeserializeOwned, A, E>(
    (state, version): (String, u64),
    restore: impl FnOnce(S) -> Result<A, E>,
    set_version: impl FnOnce(&mut A, u64),
) -> Result<A, Fail> {
    let snapshot: S = serde_json::from_str(&state).map_err(unavailable)?;
    let mut aggregate = restore(snapshot).map_err(unavailable)?;
    set_version(&mut aggregate, version);
    Ok(aggregate)
}

fn date_key(date: Date) -> String {
    date.to_string()
}

// ---------- Ingestion ----------

fn restore_transaction(row: (String, u64)) -> Result<Transaction, Fail> {
    restore::<TransactionSnapshot, _, _>(row, Transaction::restore, Transaction::set_version)
}

impl TransactionRepository for SqliteStore {
    fn transaction_by_id(
        &self,
        id: &TransactionId,
    ) -> Result<Option<Transaction>, ingestion::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM transactions WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row.map(restore_transaction).transpose()?)
    }

    fn contains_hash(&self, hash: &TransactionHash) -> Result<bool, ingestion::RepositoryError> {
        let conn = self.lock()?;
        let found = conn
            .query_row(
                "SELECT 1 FROM transactions WHERE hash = ?1",
                [hash.as_str()],
                |_| Ok(()),
            )
            .optional()
            .map_err(unavailable)?;
        Ok(found.is_some())
    }

    fn transactions_between(
        &self,
        from: Date,
        to: Date,
    ) -> Result<Vec<Transaction>, ingestion::RepositoryError> {
        let rows = self.load_rows(
            "SELECT state, version FROM transactions \
             WHERE date BETWEEN ?1 AND ?2 ORDER BY date, id",
            [date_key(from), date_key(to)],
        )?;
        Ok(rows
            .into_iter()
            .map(restore_transaction)
            .collect::<Result<_, _>>()?)
    }

    fn add(&self, transaction: &mut Transaction) -> Result<(), ingestion::RepositoryError> {
        let state = to_json(&transaction.snapshot())?;
        let id = transaction.transaction_id().as_str().to_owned();
        let hash = transaction.hash().as_str().to_owned();
        let date = date_key(transaction.date());
        Ok(self.insert(
            transaction,
            INGESTION,
            Transaction::take_events,
            Transaction::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO transactions (id, version, hash, date, state) \
                     VALUES (?1, 1, ?2, ?3, ?4)",
                    [&id, &hash, &date, &state],
                )
            },
        )?)
    }

    fn save(&self, transaction: &mut Transaction) -> Result<(), ingestion::RepositoryError> {
        let state = to_json(&transaction.snapshot())?;
        let id = transaction.transaction_id().as_str().to_owned();
        let hash = transaction.hash().as_str().to_owned();
        let date = date_key(transaction.date());
        let version = transaction.version();
        Ok(self.update(
            transaction,
            INGESTION,
            Transaction::take_events,
            Transaction::set_version,
            &StoredRow {
                table: "transactions",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[("hash", &hash), ("date", &date)],
            },
        )?)
    }
}

impl CashExpenseRepository for SqliteStore {
    fn cash_expense_by_id(
        &self,
        id: &CashExpenseId,
    ) -> Result<Option<CashExpense>, ingestion::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM cash_expenses WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row
            .map(|r| {
                restore::<CashExpenseSnapshot, _, _>(
                    r,
                    CashExpense::restore,
                    CashExpense::set_version,
                )
            })
            .transpose()?)
    }

    fn add(&self, cash_expense: &mut CashExpense) -> Result<(), ingestion::RepositoryError> {
        let snapshot = cash_expense.snapshot();
        let state = to_json(&snapshot)?;
        let id = snapshot.cash_expense_id.as_str().to_owned();
        Ok(self.insert(
            cash_expense,
            INGESTION,
            CashExpense::take_events,
            CashExpense::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO cash_expenses (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            },
        )?)
    }

    fn save(&self, cash_expense: &mut CashExpense) -> Result<(), ingestion::RepositoryError> {
        let snapshot = cash_expense.snapshot();
        let state = to_json(&snapshot)?;
        let id = snapshot.cash_expense_id.as_str().to_owned();
        let version = cash_expense.version();
        Ok(self.update(
            cash_expense,
            INGESTION,
            CashExpense::take_events,
            CashExpense::set_version,
            &StoredRow {
                table: "cash_expenses",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

fn restore_category_rule(row: (String, u64)) -> Result<CategoryRule, Fail> {
    restore::<CategoryRuleSnapshot, _, _>(row, CategoryRule::restore, CategoryRule::set_version)
}

/// Uma regra não levanta eventos (RN1).
fn no_rule_events(_: &mut CategoryRule) -> Vec<IngestionEvent> {
    Vec::new()
}

impl CategoryRuleRepository for SqliteStore {
    fn category_rule_by_id(
        &self,
        id: &CategoryRuleId,
    ) -> Result<Option<CategoryRule>, ingestion::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM category_rules WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row.map(restore_category_rule).transpose()?)
    }

    fn all_category_rules(&self) -> Result<Vec<CategoryRule>, ingestion::RepositoryError> {
        let rows = self.load_rows("SELECT state, version FROM category_rules ORDER BY id", [])?;
        Ok(rows
            .into_iter()
            .map(restore_category_rule)
            .collect::<Result<_, _>>()?)
    }

    fn add(&self, rule: &mut CategoryRule) -> Result<(), ingestion::RepositoryError> {
        let state = to_json(&rule.snapshot())?;
        let id = rule.category_rule_id().as_str().to_owned();
        Ok(self.insert(
            rule,
            INGESTION,
            no_rule_events,
            CategoryRule::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO category_rules (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            },
        )?)
    }

    fn save(&self, rule: &mut CategoryRule) -> Result<(), ingestion::RepositoryError> {
        let state = to_json(&rule.snapshot())?;
        let id = rule.category_rule_id().as_str().to_owned();
        let version = rule.version();
        Ok(self.update(
            rule,
            INGESTION,
            no_rule_events,
            CategoryRule::set_version,
            &StoredRow {
                table: "category_rules",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }

    fn remove(&self, id: &CategoryRuleId) -> Result<(), ingestion::RepositoryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM category_rules WHERE id = ?1", [id.as_str()])
            .map_err(unavailable)?;
        Ok(())
    }
}

/// Repositórios simples: id, versão e estado.
macro_rules! simple_repository {
    ($trait:ident, $by_id:ident, $id:ty, $aggregate:ty, $snapshot:ty, $table:literal, $id_of:expr $(, all = $all:ident)?) => {
        impl $trait for SqliteStore {
            fn $by_id(&self, id: &$id) -> Result<Option<$aggregate>, ingestion::RepositoryError> {
                let row = self.load_row(
                    concat!("SELECT state, version FROM ", $table, " WHERE id = ?1"),
                    id.as_str(),
                )?;
                Ok(row
                    .map(|r| {
                        restore::<$snapshot, _, _>(
                            r,
                            <$aggregate>::restore,
                            <$aggregate>::set_version,
                        )
                    })
                    .transpose()?)
            }

            $(fn $all(&self) -> Result<Vec<$aggregate>, ingestion::RepositoryError> {
                let rows = self.load_rows(
                    concat!("SELECT state, version FROM ", $table, " ORDER BY id"),
                    [],
                )?;
                Ok(rows
                    .into_iter()
                    .map(|r| {
                        restore::<$snapshot, _, _>(
                            r,
                            <$aggregate>::restore,
                            <$aggregate>::set_version,
                        )
                    })
                    .collect::<Result<_, _>>()?)
            })?

            fn add(&self, aggregate: &mut $aggregate) -> Result<(), ingestion::RepositoryError> {
                let snapshot = aggregate.snapshot();
                let state = to_json(&snapshot)?;
                let id: String = $id_of(&snapshot);
                Ok(self.insert(
                    aggregate,
                    INGESTION,
                    <$aggregate>::take_events,
                    <$aggregate>::set_version,
                    |tx| {
                        tx.execute(
                            concat!(
                                "INSERT INTO ",
                                $table,
                                " (id, version, state) VALUES (?1, 1, ?2)"
                            ),
                            [&id, &state],
                        )
                    },
                )?)
            }

            fn save(&self, aggregate: &mut $aggregate) -> Result<(), ingestion::RepositoryError> {
                let snapshot = aggregate.snapshot();
                let state = to_json(&snapshot)?;
                let id: String = $id_of(&snapshot);
                let version = aggregate.version();
                Ok(self.update(
                    aggregate,
                    INGESTION,
                    <$aggregate>::take_events,
                    <$aggregate>::set_version,
                    &StoredRow {
                        table: $table,
                        key_column: "id",
                        key: &id,
                        version,
                        state: &state,
                        columns: &[],
                    },
                )?)
            }
        }
    };
}

simple_repository!(
    AccountRepository,
    account_by_id,
    AccountId,
    Account,
    AccountSnapshot,
    "accounts",
    |s: &AccountSnapshot| s.account_id.as_str().to_owned()
);
simple_repository!(
    CardRepository,
    card_by_id,
    CardId,
    Card,
    CardSnapshot,
    "cards",
    |s: &CardSnapshot| s.card_id.as_str().to_owned(),
    all = all_cards
);

impl InvestmentPositionRepository for SqliteStore {
    fn position_by_id(
        &self,
        id: &InvestmentPositionId,
    ) -> Result<Option<InvestmentPosition>, ingestion::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM investment_positions WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row.map(restore_position).transpose()?)
    }

    fn all_positions(&self) -> Result<Vec<InvestmentPosition>, ingestion::RepositoryError> {
        let rows = self.load_rows(
            "SELECT state, version FROM investment_positions ORDER BY id",
            [],
        )?;
        Ok(rows
            .into_iter()
            .map(restore_position)
            .collect::<Result<_, _>>()?)
    }

    fn add(&self, position: &mut InvestmentPosition) -> Result<(), ingestion::RepositoryError> {
        let snapshot = position.snapshot();
        let state = to_json(&snapshot)?;
        let id = snapshot.investment_position_id.as_str().to_owned();
        Ok(self.insert(
            position,
            INGESTION,
            InvestmentPosition::take_events,
            InvestmentPosition::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO investment_positions (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            },
        )?)
    }

    fn save(&self, position: &mut InvestmentPosition) -> Result<(), ingestion::RepositoryError> {
        let snapshot = position.snapshot();
        let state = to_json(&snapshot)?;
        let id = snapshot.investment_position_id.as_str().to_owned();
        let version = position.version();
        Ok(self.update(
            position,
            INGESTION,
            InvestmentPosition::take_events,
            InvestmentPosition::set_version,
            &StoredRow {
                table: "investment_positions",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

fn restore_position(row: (String, u64)) -> Result<InvestmentPosition, Fail> {
    restore::<InvestmentPositionSnapshot, _, _>(
        row,
        InvestmentPosition::restore,
        InvestmentPosition::set_version,
    )
}

impl SqliteStore {
    /// Até `max` eventos de uma origem da outbox com número maior que `after`.
    fn read_outbox<E: DeserializeOwned>(
        &self,
        context: &str,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, E)>, Fail> {
        let after = i64::try_from(after).map_err(unavailable)?;
        let max = i64::try_from(max).map_err(unavailable)?;
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT seq, payload FROM outbox WHERE context = ?1 AND seq > ?2 \
                 ORDER BY seq LIMIT ?3",
            )
            .map_err(unavailable)?;
        let rows = stmt
            .query_map(rusqlite::params![context, after, max], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(unavailable)?;
        rows.map(|row| {
            let (seq, payload) = row.map_err(unavailable)?;
            let event: E = serde_json::from_str(&payload).map_err(unavailable)?;
            Ok((u64::try_from(seq).map_err(unavailable)?, event))
        })
        .collect()
    }
}

impl EventLog for SqliteStore {
    fn read_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, IngestionEvent)>, ingestion::RepositoryError> {
        Ok(self.read_outbox(INGESTION, after, max)?)
    }

    fn last_sequence(&self) -> Result<u64, ingestion::RepositoryError> {
        let conn = self.lock()?;
        let last: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(seq), 0) FROM outbox WHERE context = ?1",
                [INGESTION],
                |r| r.get(0),
            )
            .map_err(unavailable)?;
        Ok(u64::try_from(last).map_err(unavailable)?)
    }
}

impl GoalsEventLog for SqliteStore {
    fn read_goals_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, GoalsEvent)>, goals::RepositoryError> {
        Ok(self.read_outbox(GOALS, after, max)?)
    }
}

impl DailyLimitEventLog for SqliteStore {
    fn read_daily_limit_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, DailyLimitEvent)>, daily_limit::RepositoryError> {
        Ok(self.read_outbox(DAILY_LIMIT, after, max)?)
    }
}

// ---------- Daily Limit ----------

impl DailyLimitRepository for SqliteStore {
    fn by_month(
        &self,
        month: YearMonth,
    ) -> Result<Option<DailyLimit>, daily_limit::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM daily_limits WHERE month = ?1",
            &String::from(month),
        )?;
        Ok(row
            .map(|r| {
                restore::<DailyLimitSnapshot, _, _>(r, DailyLimit::restore, DailyLimit::set_version)
            })
            .transpose()?)
    }

    fn add(&self, daily_limit: &mut DailyLimit) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&daily_limit.snapshot())?;
        let month = String::from(daily_limit.month());
        Ok(self.insert(
            daily_limit,
            DAILY_LIMIT,
            DailyLimit::take_events,
            DailyLimit::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO daily_limits (month, version, state) VALUES (?1, 1, ?2)",
                    [&month, &state],
                )
            },
        )?)
    }

    fn save(&self, daily_limit: &mut DailyLimit) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&daily_limit.snapshot())?;
        let month = String::from(daily_limit.month());
        let version = daily_limit.version();
        Ok(self.update(
            daily_limit,
            DAILY_LIMIT,
            DailyLimit::take_events,
            DailyLimit::set_version,
            &StoredRow {
                table: "daily_limits",
                key_column: "month",
                key: &month,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

/// Nome normalizado como o domínio o compara (com acentos). Calculado aqui,
/// não no SQLite, que só ignora maiúsculas em letras sem acento (P3).
fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl SpendingCategoryRepository for SqliteStore {
    fn by_name(
        &self,
        name: &str,
    ) -> Result<Option<SpendingCategory>, daily_limit::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM spending_categories WHERE name_key = ?1",
            &name_key(name),
        )?;
        Ok(row
            .map(|r| {
                restore::<SpendingCategorySnapshot, _, _>(
                    r,
                    SpendingCategory::restore,
                    SpendingCategory::set_version,
                )
            })
            .transpose()?)
    }

    fn all(&self) -> Result<Vec<SpendingCategory>, daily_limit::RepositoryError> {
        let rows = self.load_rows(
            "SELECT state, version FROM spending_categories ORDER BY name_key",
            [],
        )?;
        Ok(rows
            .into_iter()
            .map(|r| {
                restore::<SpendingCategorySnapshot, _, _>(
                    r,
                    SpendingCategory::restore,
                    SpendingCategory::set_version,
                )
            })
            .collect::<Result<Vec<_>, Fail>>()?)
    }

    fn add(&self, category: &mut SpendingCategory) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&category.snapshot())?;
        let key = category.normalized_name();
        Ok(self.insert(
            category,
            SPENDING_CATEGORY,
            SpendingCategory::take_events,
            SpendingCategory::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO spending_categories (name_key, version, state) VALUES (?1, 1, ?2)",
                    [&key, &state],
                )
            },
        )?)
    }

    fn save(&self, category: &mut SpendingCategory) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&category.snapshot())?;
        let key = category.normalized_name();
        let version = category.version();
        Ok(self.update(
            category,
            SPENDING_CATEGORY,
            SpendingCategory::take_events,
            SpendingCategory::set_version,
            &StoredRow {
                table: "spending_categories",
                key_column: "name_key",
                key: &key,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

fn bill_key(card_id: &daily_limit::CardId, closing: Date) -> String {
    format!("{} {}", date_key(closing), card_id.as_str())
}

impl BillCeilingRepository for SqliteStore {
    fn by_bill(
        &self,
        card_id: &daily_limit::CardId,
        closing: Date,
    ) -> Result<Option<BillCeiling>, daily_limit::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM bill_ceilings WHERE id = ?1",
            &bill_key(card_id, closing),
        )?;
        Ok(row
            .map(|r| {
                restore::<BillCeilingSnapshot, _, _>(
                    r,
                    BillCeiling::restore,
                    BillCeiling::set_version,
                )
            })
            .transpose()?)
    }

    fn add(&self, ceiling: &mut BillCeiling) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&ceiling.snapshot())?;
        let key = bill_key(ceiling.card_id(), ceiling.closing());
        Ok(self.insert(
            ceiling,
            BILL_CEILING,
            BillCeiling::take_events,
            BillCeiling::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO bill_ceilings (id, version, state) VALUES (?1, 1, ?2)",
                    [&key, &state],
                )
            },
        )?)
    }

    fn save(&self, ceiling: &mut BillCeiling) -> Result<(), daily_limit::RepositoryError> {
        let state = to_json(&ceiling.snapshot())?;
        let key = bill_key(ceiling.card_id(), ceiling.closing());
        let version = ceiling.version();
        Ok(self.update(
            ceiling,
            BILL_CEILING,
            BillCeiling::take_events,
            BillCeiling::set_version,
            &StoredRow {
                table: "bill_ceilings",
                key_column: "id",
                key: &key,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

// ---------- cursores e recusas do despachante ----------

fn consumer_key(consumer: Consumer) -> &'static str {
    match consumer {
        Consumer::DailyLimit => "daily_limit",
        Consumer::SpendingCategory => "spending_category",
        Consumer::Goals => "goals",
        Consumer::DailyLimitFromGoals => "daily_limit_from_goals",
        Consumer::GoalsCatchUp => "goals_catch_up",
        Consumer::AvatarFromDailyLimit => "avatar_from_daily_limit",
        Consumer::AvatarFromGoals => "avatar_from_goals",
        Consumer::Wealth => "wealth",
    }
}

fn consumer_of(key: &str) -> Result<Consumer, DeliveryError> {
    match key {
        "daily_limit" => Ok(Consumer::DailyLimit),
        "spending_category" => Ok(Consumer::SpendingCategory),
        "goals" => Ok(Consumer::Goals),
        "daily_limit_from_goals" => Ok(Consumer::DailyLimitFromGoals),
        "goals_catch_up" => Ok(Consumer::GoalsCatchUp),
        "avatar_from_daily_limit" => Ok(Consumer::AvatarFromDailyLimit),
        "avatar_from_goals" => Ok(Consumer::AvatarFromGoals),
        "wealth" => Ok(Consumer::Wealth),
        _ => Err(DeliveryError),
    }
}

impl From<Fail> for DeliveryError {
    fn from(_: Fail) -> Self {
        DeliveryError
    }
}

impl DeliveryStore for SqliteStore {
    fn cursor(&self, consumer: Consumer) -> Result<u64, DeliveryError> {
        let conn = self.lock()?;
        let last: Option<i64> = conn
            .query_row(
                "SELECT last_seq FROM delivery_cursors WHERE consumer = ?1",
                [consumer_key(consumer)],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| DeliveryError)?;
        u64::try_from(last.unwrap_or(0)).map_err(|_| DeliveryError)
    }

    fn advance(&self, consumer: Consumer, to: u64) -> Result<(), DeliveryError> {
        let to = i64::try_from(to).map_err(|_| DeliveryError)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO delivery_cursors (consumer, last_seq) VALUES (?1, ?2) \
             ON CONFLICT (consumer) DO UPDATE SET last_seq = excluded.last_seq",
            rusqlite::params![consumer_key(consumer), to],
        )
        .map_err(|_| DeliveryError)?;
        Ok(())
    }

    fn record_refusal(&self, refusal: &Refusal) -> Result<(), DeliveryError> {
        let seq = i64::try_from(refusal.sequence).map_err(|_| DeliveryError)?;
        let reason = serde_json::to_string(&refusal.reason).map_err(|_| DeliveryError)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT OR IGNORE INTO delivery_refusals (consumer, seq, reason) VALUES (?1, ?2, ?3)",
            rusqlite::params![consumer_key(refusal.consumer), seq, reason],
        )
        .map_err(|_| DeliveryError)?;
        Ok(())
    }

    fn refusals(&self) -> Result<Vec<Refusal>, DeliveryError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT consumer, seq, reason FROM delivery_refusals ORDER BY rowid")
            .map_err(|_| DeliveryError)?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(|_| DeliveryError)?;
        rows.map(|row| {
            let (consumer, seq, reason) = row.map_err(|_| DeliveryError)?;
            let reason: RefusalReason = serde_json::from_str(&reason).map_err(|_| DeliveryError)?;
            Ok(Refusal {
                consumer: consumer_of(&consumer)?,
                sequence: u64::try_from(seq).map_err(|_| DeliveryError)?,
                reason,
            })
        })
        .collect()
    }

    /// Tira da fila os eventos que todos os consumidores da mesma origem já
    /// receberam (GW3, AV4) e os eventos sem consumidor com mais de 30 dias
    /// (P5).
    fn prune(&self, now: time::OffsetDateTime) -> Result<(), DeliveryError> {
        let delivered = |consumers: &[Consumer]| -> Result<i64, DeliveryError> {
            let mut lowest = i64::MAX;
            for consumer in consumers {
                let cursor = i64::try_from(self.cursor(*consumer)?).map_err(|_| DeliveryError)?;
                lowest = lowest.min(cursor);
            }
            Ok(lowest)
        };
        let origins = [
            (INGESTION, delivered(&Consumer::OF_INGESTION)?),
            (GOALS, delivered(&Consumer::OF_GOALS)?),
            (DAILY_LIMIT, delivered(&Consumer::OF_DAILY_LIMIT)?),
        ];
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|_| DeliveryError)?;
        for (context, upto) in origins {
            tx.execute(
                "DELETE FROM outbox WHERE context = ?1 AND seq <= ?2",
                rusqlite::params![context, upto],
            )
            .map_err(|_| DeliveryError)?;
        }
        tx.execute(
            "DELETE FROM outbox WHERE context NOT IN (?1, ?3, ?4) \
             AND recorded_at < datetime(?2, 'unixepoch', '-30 days')",
            rusqlite::params![INGESTION, now.unix_timestamp(), GOALS, DAILY_LIMIT],
        )
        .map_err(|_| DeliveryError)?;
        tx.commit().map_err(|_| DeliveryError)
    }
}

// ---------- Goals ----------

macro_rules! goals_repository {
    ($trait:ident, $aggregate:ident, $snapshot:ident, $id:ident, $table:literal) => {
        impl $trait for SqliteStore {
            fn by_id(&self, id: &$id) -> Result<Option<$aggregate>, goals::RepositoryError> {
                let row = self.load_row(
                    concat!("SELECT state, version FROM ", $table, " WHERE id = ?1"),
                    id.as_str(),
                )?;
                Ok(row
                    .map(|r| {
                        restore::<$snapshot, _, _>(r, $aggregate::restore, $aggregate::set_version)
                    })
                    .transpose()?)
            }

            fn all(&self) -> Result<Vec<$aggregate>, goals::RepositoryError> {
                let rows = self.load_rows(
                    concat!("SELECT state, version FROM ", $table, " ORDER BY id"),
                    [],
                )?;
                Ok(rows
                    .into_iter()
                    .map(|r| {
                        restore::<$snapshot, _, _>(r, $aggregate::restore, $aggregate::set_version)
                    })
                    .collect::<Result<Vec<_>, Fail>>()?)
            }

            fn add(&self, aggregate: &mut $aggregate) -> Result<(), goals::RepositoryError> {
                let state = to_json(&aggregate.snapshot())?;
                let id = aggregate.id().as_str().to_owned();
                Ok(self.insert(
                    aggregate,
                    GOALS,
                    $aggregate::take_events,
                    $aggregate::set_version,
                    |tx| {
                        tx.execute(
                            concat!(
                                "INSERT INTO ",
                                $table,
                                " (id, version, state) VALUES (?1, 1, ?2)"
                            ),
                            [&id, &state],
                        )
                    },
                )?)
            }

            fn save(&self, aggregate: &mut $aggregate) -> Result<(), goals::RepositoryError> {
                let state = to_json(&aggregate.snapshot())?;
                let id = aggregate.id().as_str().to_owned();
                let version = aggregate.version();
                Ok(self.update(
                    aggregate,
                    GOALS,
                    $aggregate::take_events,
                    $aggregate::set_version,
                    &StoredRow {
                        table: $table,
                        key_column: "id",
                        key: &id,
                        version,
                        state: &state,
                        columns: &[],
                    },
                )?)
            }
        }
    };
}

goals_repository!(
    SavingsBoxRepository,
    SavingsBox,
    SavingsBoxSnapshot,
    SavingsBoxId,
    "savings_boxes"
);
goals_repository!(
    SavingsGroupRepository,
    SavingsGroup,
    SavingsGroupSnapshot,
    SavingsGroupId,
    "savings_groups"
);
goals_repository!(
    FixedBillRepository,
    FixedBill,
    FixedBillSnapshot,
    FixedBillId,
    "fixed_bills"
);

// ---------- Avatar (AV5) ----------

fn restore_avatar(row: (String, u64)) -> Result<Avatar, Fail> {
    restore::<AvatarSnapshot, _, _>(
        row,
        |s| Ok::<_, Fail>(Avatar::restore(s)),
        Avatar::set_version,
    )
}

fn no_events(_: &mut Avatar) -> Vec<()> {
    Vec::new()
}

impl AvatarRepository for SqliteStore {
    fn by_id(&self, id: &AvatarId) -> Result<Option<Avatar>, avatar::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM avatars WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row.map(restore_avatar).transpose()?)
    }

    fn add(&self, avatar: &mut Avatar) -> Result<(), avatar::RepositoryError> {
        let state = to_json(&avatar.snapshot())?;
        let id = avatar.id().as_str().to_owned();
        Ok(
            self.insert(avatar, AVATAR, no_events, Avatar::set_version, |tx| {
                tx.execute(
                    "INSERT INTO avatars (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            })?,
        )
    }

    fn save(&self, avatar: &mut Avatar) -> Result<(), avatar::RepositoryError> {
        let state = to_json(&avatar.snapshot())?;
        let id = avatar.id().as_str().to_owned();
        let version = avatar.version();
        Ok(self.update(
            avatar,
            AVATAR,
            no_events,
            Avatar::set_version,
            &StoredRow {
                table: "avatars",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

// ---------- Empates do reconhecimento (GW5) ----------

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TieRow {
    how: MatchKind,
    candidates: Vec<Candidate>,
}

fn tie_of(transaction_id: &str, state: &str) -> Result<PendingTie, TieStoreError> {
    let row: TieRow = serde_json::from_str(state).map_err(|_| TieStoreError)?;
    if row.candidates.len() < 2 {
        return Err(TieStoreError);
    }
    Ok(PendingTie {
        transaction_id: goals::TransactionId::new(transaction_id).map_err(|_| TieStoreError)?,
        how: row.how,
        candidates: row.candidates,
    })
}

impl TieStore for SqliteStore {
    fn add_tie(&self, tie: &PendingTie) -> Result<(), TieStoreError> {
        let state = serde_json::to_string(&TieRow {
            how: tie.how,
            candidates: tie.candidates.clone(),
        })
        .map_err(|_| TieStoreError)?;
        let conn = self.lock().map_err(|_| TieStoreError)?;
        conn.execute(
            "INSERT OR IGNORE INTO goal_ties (transaction_id, state) VALUES (?1, ?2)",
            [tie.transaction_id.as_str(), &state],
        )
        .map_err(|_| TieStoreError)?;
        Ok(())
    }

    fn ties(&self) -> Result<Vec<PendingTie>, TieStoreError> {
        let conn = self.lock().map_err(|_| TieStoreError)?;
        let mut stmt = conn
            .prepare("SELECT transaction_id, state FROM goal_ties ORDER BY transaction_id")
            .map_err(|_| TieStoreError)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|_| TieStoreError)?;
        rows.map(|row| {
            let (id, state) = row.map_err(|_| TieStoreError)?;
            tie_of(&id, &state)
        })
        .collect()
    }

    fn take_tie(
        &self,
        transaction_id: &goals::TransactionId,
    ) -> Result<Option<PendingTie>, TieStoreError> {
        let conn = self.lock().map_err(|_| TieStoreError)?;
        let state: Option<String> = conn
            .query_row(
                "DELETE FROM goal_ties WHERE transaction_id = ?1 RETURNING state",
                [transaction_id.as_str()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| TieStoreError)?;
        state
            .map(|s| tie_of(transaction_id.as_str(), &s))
            .transpose()
    }
}

// ---------- Sugestões de conta fixa descartadas (SG8) ----------

impl DismissedSuggestions for SqliteStore {
    fn dismiss_suggestion(&self, key: &str) -> Result<(), SuggestionStoreError> {
        let conn = self.lock().map_err(|_| SuggestionStoreError)?;
        conn.execute(
            "INSERT OR IGNORE INTO dismissed_bill_suggestions (key) VALUES (?1)",
            [key],
        )
        .map_err(|_| SuggestionStoreError)?;
        Ok(())
    }

    fn dismissed_suggestions(&self) -> Result<BTreeSet<String>, SuggestionStoreError> {
        let conn = self.lock().map_err(|_| SuggestionStoreError)?;
        let mut stmt = conn
            .prepare("SELECT key FROM dismissed_bill_suggestions")
            .map_err(|_| SuggestionStoreError)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|_| SuggestionStoreError)?;
        rows.map(|row| row.map_err(|_| SuggestionStoreError))
            .collect()
    }
}

// ---------- Credentials ----------

impl CredentialRepository for SqliteStore {
    fn by_provider(
        &self,
        provider: CredentialProvider,
    ) -> Result<Option<Credential>, credentials::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM credentials WHERE provider = ?1",
            provider.as_str(),
        )?;
        Ok(row
            .map(|r| {
                restore::<CredentialSnapshot, _, _>(r, Credential::restore, Credential::set_version)
            })
            .transpose()?)
    }

    fn add(&self, credential: &mut Credential) -> Result<(), credentials::RepositoryError> {
        let state = to_json(&credential.snapshot())?;
        let provider = credential.provider().as_str();
        Ok(self.insert(
            credential,
            CREDENTIALS,
            Credential::take_events,
            Credential::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO credentials (provider, version, state) VALUES (?1, 1, ?2)",
                    [provider, &state],
                )
            },
        )?)
    }

    fn save(&self, credential: &mut Credential) -> Result<(), credentials::RepositoryError> {
        let state = to_json(&credential.snapshot())?;
        let provider = credential.provider().as_str();
        let version = credential.version();
        Ok(self.update(
            credential,
            CREDENTIALS,
            Credential::take_events,
            Credential::set_version,
            &StoredRow {
                table: "credentials",
                key_column: "provider",
                key: provider,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }

    fn remove(&self, provider: CredentialProvider) -> Result<(), credentials::RepositoryError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM credentials WHERE provider = ?1",
            [provider.as_str()],
        )
        .map_err(unavailable)?;
        Ok(())
    }
}

// ---------- Wealth (WL8) ----------

impl WealthRepository for SqliteStore {
    fn by_id(&self, id: &WealthId) -> Result<Option<Wealth>, wealth::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM wealth WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row
            .map(|r| restore::<WealthSnapshot, _, _>(r, Wealth::restore, Wealth::set_version))
            .transpose()?)
    }

    fn add(&self, wealth: &mut Wealth) -> Result<(), wealth::RepositoryError> {
        let state = to_json(&wealth.snapshot())?;
        let id = wealth.id().as_str().to_owned();
        Ok(self.insert(
            wealth,
            WEALTH,
            Wealth::take_events,
            Wealth::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO wealth (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            },
        )?)
    }

    fn save(&self, wealth: &mut Wealth) -> Result<(), wealth::RepositoryError> {
        let state = to_json(&wealth.snapshot())?;
        let id = wealth.id().as_str().to_owned();
        let version = wealth.version();
        Ok(self.update(
            wealth,
            WEALTH,
            Wealth::take_events,
            Wealth::set_version,
            &StoredRow {
                table: "wealth",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

// ---------- RetirementPlan (RP12) ----------

impl RetirementPlanRepository for SqliteStore {
    fn by_id(
        &self,
        id: &RetirementPlanId,
    ) -> Result<Option<RetirementPlan>, wealth::RepositoryError> {
        let row = self.load_row(
            "SELECT state, version FROM retirement_plans WHERE id = ?1",
            id.as_str(),
        )?;
        Ok(row
            .map(|r| {
                restore::<RetirementPlanSnapshot, _, _>(
                    r,
                    RetirementPlan::restore,
                    RetirementPlan::set_version,
                )
            })
            .transpose()?)
    }

    fn add(&self, plan: &mut RetirementPlan) -> Result<(), wealth::RepositoryError> {
        let state = to_json(&plan.snapshot())?;
        let id = plan.id().as_str().to_owned();
        Ok(self.insert(
            plan,
            RETIREMENT,
            RetirementPlan::take_events,
            RetirementPlan::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO retirement_plans (id, version, state) VALUES (?1, 1, ?2)",
                    [&id, &state],
                )
            },
        )?)
    }

    fn save(&self, plan: &mut RetirementPlan) -> Result<(), wealth::RepositoryError> {
        let state = to_json(&plan.snapshot())?;
        let id = plan.id().as_str().to_owned();
        let version = plan.version();
        Ok(self.update(
            plan,
            RETIREMENT,
            RetirementPlan::take_events,
            RetirementPlan::set_version,
            &StoredRow {
                table: "retirement_plans",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }
}

// ---------- AnalysisRequest (AI12) ----------

fn analysis_restore(row: (String, u64)) -> Result<AnalysisRequest, ai_advisor::RepositoryError> {
    Ok(restore::<AnalysisRequestSnapshot, _, _>(
        row,
        AnalysisRequest::restore,
        AnalysisRequest::set_version,
    )?)
}

impl AnalysisRequestRepository for SqliteStore {
    fn by_id(
        &self,
        id: &AnalysisRequestId,
    ) -> Result<Option<AnalysisRequest>, ai_advisor::RepositoryError> {
        self.load_row(
            "SELECT state, version FROM analysis_requests WHERE id = ?1",
            id.as_str(),
        )?
        .map(analysis_restore)
        .transpose()
    }

    /// Insere e, na mesma transação, apaga o que passa dos 20 mais recentes
    /// (AI7).
    fn add(&self, request: &mut AnalysisRequest) -> Result<(), ai_advisor::RepositoryError> {
        let state = to_json(&request.snapshot())?;
        let id = request.id().as_str().to_owned();
        let at = i64::try_from(request.requested_at().unix_timestamp_nanos())
            .map_err(|_| ai_advisor::RepositoryError::Unavailable)?;
        let keep =
            i64::try_from(HISTORY_LIMIT).map_err(|_| ai_advisor::RepositoryError::Unavailable)?;
        Ok(self.insert(
            request,
            ANALYSIS,
            AnalysisRequest::take_events,
            AnalysisRequest::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO analysis_requests (id, version, requested_at, state) \
                     VALUES (?1, 1, ?2, ?3)",
                    rusqlite::params![id, at, state],
                )?;
                tx.execute(
                    "DELETE FROM analysis_requests WHERE id NOT IN (\
                     SELECT id FROM analysis_requests \
                     ORDER BY requested_at DESC, id DESC LIMIT ?1)",
                    [keep],
                )
            },
        )?)
    }

    fn save(&self, request: &mut AnalysisRequest) -> Result<(), ai_advisor::RepositoryError> {
        let state = to_json(&request.snapshot())?;
        let id = request.id().as_str().to_owned();
        let version = request.version();
        Ok(self.update(
            request,
            ANALYSIS,
            AnalysisRequest::take_events,
            AnalysisRequest::set_version,
            &StoredRow {
                table: "analysis_requests",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }

    fn recent(&self) -> Result<Vec<AnalysisRequest>, ai_advisor::RepositoryError> {
        self.load_rows(
            "SELECT state, version FROM analysis_requests ORDER BY requested_at DESC, id DESC",
            [],
        )?
        .into_iter()
        .map(analysis_restore)
        .collect()
    }
}

// ---------- Conversation (CC6) ----------

fn conversation_restore(row: (String, u64)) -> Result<Conversation, ai_advisor::RepositoryError> {
    Ok(restore::<ConversationSnapshot, _, _>(
        row,
        Conversation::restore,
        Conversation::set_version,
    )?)
}

impl ConversationRepository for SqliteStore {
    fn by_id(
        &self,
        id: &ConversationId,
    ) -> Result<Option<Conversation>, ai_advisor::RepositoryError> {
        self.load_row(
            "SELECT state, version FROM conversations WHERE id = ?1",
            id.as_str(),
        )?
        .map(conversation_restore)
        .transpose()
    }

    /// Insere e, na mesma transação, apaga o que passa dos 20 mais recentes
    /// (CC2).
    fn add(&self, conversation: &mut Conversation) -> Result<(), ai_advisor::RepositoryError> {
        let state = to_json(&conversation.snapshot())?;
        let id = conversation.id().as_str().to_owned();
        let at = i64::try_from(conversation.started_at().unix_timestamp_nanos())
            .map_err(|_| ai_advisor::RepositoryError::Unavailable)?;
        let keep =
            i64::try_from(HISTORY_LIMIT).map_err(|_| ai_advisor::RepositoryError::Unavailable)?;
        Ok(self.insert(
            conversation,
            CONVERSATION,
            Conversation::take_events,
            Conversation::set_version,
            |tx| {
                tx.execute(
                    "INSERT INTO conversations (id, version, started_at, state) \
                     VALUES (?1, 1, ?2, ?3)",
                    rusqlite::params![id, at, state],
                )?;
                tx.execute(
                    "DELETE FROM conversations WHERE id NOT IN (\
                     SELECT id FROM conversations \
                     ORDER BY started_at DESC, id DESC LIMIT ?1)",
                    [keep],
                )
            },
        )?)
    }

    fn save(&self, conversation: &mut Conversation) -> Result<(), ai_advisor::RepositoryError> {
        let state = to_json(&conversation.snapshot())?;
        let id = conversation.id().as_str().to_owned();
        let version = conversation.version();
        Ok(self.update(
            conversation,
            CONVERSATION,
            Conversation::take_events,
            Conversation::set_version,
            &StoredRow {
                table: "conversations",
                key_column: "id",
                key: &id,
                version,
                state: &state,
                columns: &[],
            },
        )?)
    }

    fn recent(&self) -> Result<Vec<Conversation>, ai_advisor::RepositoryError> {
        self.load_rows(
            "SELECT state, version FROM conversations ORDER BY started_at DESC, id DESC",
            [],
        )?
        .into_iter()
        .map(conversation_restore)
        .collect()
    }
}

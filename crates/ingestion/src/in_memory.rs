//! Armazenamento em memória de Ingestion, com concorrência otimista e uma
//! outbox única e ordenada (E2, I1). Serve aos testes e ao app até o SQLite.
//!
//! Cada gravação altera um só Aggregate e põe os eventos dele na outbox sob o
//! mesmo lock, como fará uma transação do SQLite.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use time::Date;

use crate::account::Account;
use crate::card::Card;
use crate::cash_expense::CashExpense;
use crate::category_rule::CategoryRule;
use crate::error::RepositoryError;
use crate::events::IngestionEvent;
use crate::investment_position::InvestmentPosition;
use crate::repository::{
    AccountRepository, CardRepository, CashExpenseRepository, CategoryRuleRepository,
    InvestmentPositionRepository, TransactionRepository,
};
use crate::transaction::{Transaction, TransactionHash};
use crate::{
    AccountId, CardId, CashExpenseId, CategoryRuleId, InvestmentPositionId, TransactionId,
};

#[derive(Default)]
struct Inner {
    transactions: BTreeMap<TransactionId, Transaction>,
    hashes: BTreeMap<TransactionHash, TransactionId>,
    cash_expenses: BTreeMap<CashExpenseId, CashExpense>,
    category_rules: BTreeMap<CategoryRuleId, CategoryRule>,
    accounts: BTreeMap<AccountId, Account>,
    cards: BTreeMap<CardId, Card>,
    positions: BTreeMap<InvestmentPositionId, InvestmentPosition>,
    outbox: Vec<IngestionEvent>,
}

#[derive(Default)]
pub struct InMemoryIngestionStore {
    inner: Mutex<Inner>,
}

fn next_version(v: u64) -> Result<u64, RepositoryError> {
    v.checked_add(1).ok_or(RepositoryError::Unavailable)
}

impl InMemoryIngestionStore {
    fn lock(&self) -> Result<MutexGuard<'_, Inner>, RepositoryError> {
        self.inner.lock().map_err(|_| RepositoryError::Unavailable)
    }

    /// Eventos gravados, na ordem em que foram gravados.
    pub fn outbox(&self) -> Result<Vec<IngestionEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }
}

impl TransactionRepository for InMemoryIngestionStore {
    fn transaction_by_id(
        &self,
        id: &TransactionId,
    ) -> Result<Option<Transaction>, RepositoryError> {
        Ok(self.lock()?.transactions.get(id).cloned())
    }

    fn contains_hash(&self, hash: &TransactionHash) -> Result<bool, RepositoryError> {
        Ok(self.lock()?.hashes.contains_key(hash))
    }

    fn transactions_between(
        &self,
        from: Date,
        to: Date,
    ) -> Result<Vec<Transaction>, RepositoryError> {
        Ok(self
            .lock()?
            .transactions
            .values()
            .filter(|t| t.date() >= from && t.date() <= to)
            .cloned()
            .collect())
    }

    fn add(&self, transaction: &mut Transaction) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner
            .transactions
            .contains_key(transaction.transaction_id())
            || inner.hashes.contains_key(transaction.hash())
        {
            return Err(RepositoryError::AlreadyExists);
        }
        transaction.set_version(next_version(0)?);
        inner.outbox.extend(transaction.take_events());
        inner.hashes.insert(
            transaction.hash().clone(),
            transaction.transaction_id().clone(),
        );
        inner
            .transactions
            .insert(transaction.transaction_id().clone(), transaction.clone());
        Ok(())
    }

    fn save(&self, transaction: &mut Transaction) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .transactions
            .get(transaction.transaction_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != transaction.version() {
            return Err(RepositoryError::Conflict);
        }
        let old_hash = stored.hash().clone();
        if old_hash != *transaction.hash() && inner.hashes.contains_key(transaction.hash()) {
            return Err(RepositoryError::AlreadyExists);
        }
        transaction.set_version(next_version(transaction.version())?);
        inner.hashes.remove(&old_hash);
        inner.hashes.insert(
            transaction.hash().clone(),
            transaction.transaction_id().clone(),
        );
        inner.outbox.extend(transaction.take_events());
        inner
            .transactions
            .insert(transaction.transaction_id().clone(), transaction.clone());
        Ok(())
    }
}

impl CashExpenseRepository for InMemoryIngestionStore {
    fn cash_expense_by_id(
        &self,
        id: &CashExpenseId,
    ) -> Result<Option<CashExpense>, RepositoryError> {
        Ok(self.lock()?.cash_expenses.get(id).cloned())
    }

    fn add(&self, cash_expense: &mut CashExpense) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner
            .cash_expenses
            .contains_key(cash_expense.cash_expense_id())
        {
            return Err(RepositoryError::AlreadyExists);
        }
        cash_expense.set_version(next_version(0)?);
        inner.outbox.extend(cash_expense.take_events());
        inner
            .cash_expenses
            .insert(cash_expense.cash_expense_id().clone(), cash_expense.clone());
        Ok(())
    }

    fn save(&self, cash_expense: &mut CashExpense) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .cash_expenses
            .get(cash_expense.cash_expense_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != cash_expense.version() {
            return Err(RepositoryError::Conflict);
        }
        cash_expense.set_version(next_version(cash_expense.version())?);
        inner.outbox.extend(cash_expense.take_events());
        inner
            .cash_expenses
            .insert(cash_expense.cash_expense_id().clone(), cash_expense.clone());
        Ok(())
    }
}

impl CategoryRuleRepository for InMemoryIngestionStore {
    fn category_rule_by_id(
        &self,
        id: &CategoryRuleId,
    ) -> Result<Option<CategoryRule>, RepositoryError> {
        Ok(self.lock()?.category_rules.get(id).cloned())
    }

    fn all_category_rules(&self) -> Result<Vec<CategoryRule>, RepositoryError> {
        Ok(self.lock()?.category_rules.values().cloned().collect())
    }

    fn add(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner.category_rules.contains_key(rule.category_rule_id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        rule.set_version(next_version(0)?);
        inner
            .category_rules
            .insert(rule.category_rule_id().clone(), rule.clone());
        Ok(())
    }

    fn save(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .category_rules
            .get(rule.category_rule_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != rule.version() {
            return Err(RepositoryError::Conflict);
        }
        rule.set_version(next_version(rule.version())?);
        inner
            .category_rules
            .insert(rule.category_rule_id().clone(), rule.clone());
        Ok(())
    }

    fn remove(&self, id: &CategoryRuleId) -> Result<(), RepositoryError> {
        self.lock()?.category_rules.remove(id);
        Ok(())
    }
}

impl AccountRepository for InMemoryIngestionStore {
    fn account_by_id(&self, id: &AccountId) -> Result<Option<Account>, RepositoryError> {
        Ok(self.lock()?.accounts.get(id).cloned())
    }

    fn add(&self, item: &mut Account) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner.accounts.contains_key(item.account_id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        item.set_version(next_version(0)?);
        inner.outbox.extend(item.take_events());
        inner
            .accounts
            .insert(item.account_id().clone(), item.clone());
        Ok(())
    }

    fn save(&self, item: &mut Account) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .accounts
            .get(item.account_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != item.version() {
            return Err(RepositoryError::Conflict);
        }
        item.set_version(next_version(item.version())?);
        inner.outbox.extend(item.take_events());
        inner
            .accounts
            .insert(item.account_id().clone(), item.clone());
        Ok(())
    }
}

impl CardRepository for InMemoryIngestionStore {
    fn card_by_id(&self, id: &CardId) -> Result<Option<Card>, RepositoryError> {
        Ok(self.lock()?.cards.get(id).cloned())
    }

    fn all_cards(&self) -> Result<Vec<Card>, RepositoryError> {
        Ok(self.lock()?.cards.values().cloned().collect())
    }

    fn add(&self, item: &mut Card) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner.cards.contains_key(item.card_id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        item.set_version(next_version(0)?);
        inner.outbox.extend(item.take_events());
        inner.cards.insert(item.card_id().clone(), item.clone());
        Ok(())
    }

    fn save(&self, item: &mut Card) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .cards
            .get(item.card_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != item.version() {
            return Err(RepositoryError::Conflict);
        }
        item.set_version(next_version(item.version())?);
        inner.outbox.extend(item.take_events());
        inner.cards.insert(item.card_id().clone(), item.clone());
        Ok(())
    }
}

impl InvestmentPositionRepository for InMemoryIngestionStore {
    fn position_by_id(
        &self,
        id: &InvestmentPositionId,
    ) -> Result<Option<InvestmentPosition>, RepositoryError> {
        Ok(self.lock()?.positions.get(id).cloned())
    }

    fn all_positions(&self) -> Result<Vec<InvestmentPosition>, RepositoryError> {
        Ok(self.lock()?.positions.values().cloned().collect())
    }

    fn add(&self, item: &mut InvestmentPosition) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        if inner.positions.contains_key(item.investment_position_id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        item.set_version(next_version(0)?);
        inner.outbox.extend(item.take_events());
        inner
            .positions
            .insert(item.investment_position_id().clone(), item.clone());
        Ok(())
    }

    fn save(&self, item: &mut InvestmentPosition) -> Result<(), RepositoryError> {
        let mut inner = self.lock()?;
        let stored = inner
            .positions
            .get(item.investment_position_id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != item.version() {
            return Err(RepositoryError::Conflict);
        }
        item.set_version(next_version(item.version())?);
        inner.outbox.extend(item.take_events());
        inner
            .positions
            .insert(item.investment_position_id().clone(), item.clone());
        Ok(())
    }
}

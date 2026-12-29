//! Repositórios em memória, com concorrência otimista e outbox (E2).
//! Servem aos testes e ao app até o adaptador SQLite existir.
//!
//! Ao gravar, os eventos pendentes do Aggregate vão para a outbox na mesma
//! operação atômica (o mesmo lock), como fará a transação do SQLite.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::spending_category::normalize;
use time::Date;

use crate::{
    BillCeiling, BillCeilingEvent, BillCeilingRepository, CardId, DailyLimit, DailyLimitEvent,
    DailyLimitRepository, RepositoryError, SpendingCategory, SpendingCategoryEvent,
    SpendingCategoryRepository, YearMonth,
};

struct Store<K, A, E> {
    items: BTreeMap<K, A>,
    outbox: Vec<E>,
}

impl<K, A, E> Default for Store<K, A, E> {
    fn default() -> Self {
        Self {
            items: BTreeMap::new(),
            outbox: Vec::new(),
        }
    }
}

fn next_version(v: u64) -> Result<u64, RepositoryError> {
    v.checked_add(1).ok_or(RepositoryError::Unavailable)
}

#[derive(Default)]
pub struct InMemoryDailyLimitRepository {
    store: Mutex<Store<YearMonth, DailyLimit, DailyLimitEvent>>,
}

impl InMemoryDailyLimitRepository {
    pub fn outbox(&self) -> Result<Vec<DailyLimitEvent>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.outbox.clone())
    }
}

impl DailyLimitRepository for InMemoryDailyLimitRepository {
    fn by_month(&self, month: YearMonth) -> Result<Option<DailyLimit>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.items.get(&month).cloned())
    }

    fn add(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        if store.items.contains_key(&daily_limit.month()) {
            return Err(RepositoryError::AlreadyExists);
        }
        daily_limit.set_version(next_version(0)?);
        store.outbox.extend(daily_limit.take_events());
        store.items.insert(daily_limit.month(), daily_limit.clone());
        Ok(())
    }

    fn save(&self, daily_limit: &mut DailyLimit) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        let stored = store
            .items
            .get(&daily_limit.month())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != daily_limit.version() {
            return Err(RepositoryError::Conflict);
        }
        daily_limit.set_version(next_version(daily_limit.version())?);
        store.outbox.extend(daily_limit.take_events());
        store.items.insert(daily_limit.month(), daily_limit.clone());
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemorySpendingCategoryRepository {
    store: Mutex<Store<String, SpendingCategory, SpendingCategoryEvent>>,
}

impl InMemorySpendingCategoryRepository {
    pub fn outbox(&self) -> Result<Vec<SpendingCategoryEvent>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.outbox.clone())
    }
}

impl SpendingCategoryRepository for InMemorySpendingCategoryRepository {
    fn by_name(&self, name: &str) -> Result<Option<SpendingCategory>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.items.get(&normalize(name)).cloned())
    }

    fn all(&self) -> Result<Vec<SpendingCategory>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.items.values().cloned().collect())
    }

    fn add(&self, category: &mut SpendingCategory) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        let key = category.normalized_name();
        if store.items.contains_key(&key) {
            return Err(RepositoryError::AlreadyExists);
        }
        category.set_version(next_version(0)?);
        store.outbox.extend(category.take_events());
        store.items.insert(key, category.clone());
        Ok(())
    }

    fn save(&self, category: &mut SpendingCategory) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        let key = category.normalized_name();
        let stored = store.items.get(&key).ok_or(RepositoryError::NotFound)?;
        if stored.version() != category.version() {
            return Err(RepositoryError::Conflict);
        }
        category.set_version(next_version(category.version())?);
        store.outbox.extend(category.take_events());
        store.items.insert(key, category.clone());
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemoryBillCeilingRepository {
    store: Mutex<Store<(CardId, Date), BillCeiling, BillCeilingEvent>>,
}

fn bill_key(ceiling: &BillCeiling) -> (CardId, Date) {
    (ceiling.card_id().clone(), ceiling.closing())
}

impl BillCeilingRepository for InMemoryBillCeilingRepository {
    fn by_bill(
        &self,
        card_id: &CardId,
        closing: Date,
    ) -> Result<Option<BillCeiling>, RepositoryError> {
        let store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        Ok(store.items.get(&(card_id.clone(), closing)).cloned())
    }

    fn add(&self, ceiling: &mut BillCeiling) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        let key = bill_key(ceiling);
        if store.items.contains_key(&key) {
            return Err(RepositoryError::AlreadyExists);
        }
        ceiling.set_version(next_version(0)?);
        store.outbox.extend(ceiling.take_events());
        store.items.insert(key, ceiling.clone());
        Ok(())
    }

    fn save(&self, ceiling: &mut BillCeiling) -> Result<(), RepositoryError> {
        let mut store = self
            .store
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        let key = bill_key(ceiling);
        let stored = store.items.get(&key).ok_or(RepositoryError::NotFound)?;
        if stored.version() != ceiling.version() {
            return Err(RepositoryError::Conflict);
        }
        ceiling.set_version(next_version(ceiling.version())?);
        store.outbox.extend(ceiling.take_events());
        store.items.insert(key, ceiling.clone());
        Ok(())
    }
}

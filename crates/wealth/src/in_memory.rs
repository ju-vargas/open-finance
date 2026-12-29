//! Repository em memória, com concorrência otimista e outbox: para os testes
//! e o app sem banco. Os eventos vão para a outbox sob o mesmo lock, como na
//! transação do SQLite.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use crate::{
    RepositoryError, RetirementPlan, RetirementPlanEvent, RetirementPlanId,
    RetirementPlanRepository, Wealth, WealthEvent, WealthId, WealthRepository,
};

#[derive(Default)]
struct State {
    items: BTreeMap<WealthId, Wealth>,
    outbox: Vec<WealthEvent>,
}

#[derive(Default)]
pub struct InMemoryWealthRepository {
    state: Mutex<State>,
}

impl InMemoryWealthRepository {
    fn lock(&self) -> Result<MutexGuard<'_, State>, RepositoryError> {
        self.state.lock().map_err(|_| RepositoryError::Unavailable)
    }

    pub fn outbox(&self) -> Result<Vec<WealthEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }
}

impl WealthRepository for InMemoryWealthRepository {
    fn by_id(&self, id: &WealthId) -> Result<Option<Wealth>, RepositoryError> {
        Ok(self.lock()?.items.get(id).cloned())
    }

    fn add(&self, wealth: &mut Wealth) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        if state.items.contains_key(wealth.id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        let mut next = wealth.clone();
        state.outbox.extend(next.take_events());
        next.set_version(1);
        state.items.insert(next.id().clone(), next.clone());
        *wealth = next;
        Ok(())
    }

    fn save(&self, wealth: &mut Wealth) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        let stored = state
            .items
            .get(wealth.id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != wealth.version() {
            return Err(RepositoryError::Conflict);
        }
        let version = wealth
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        let mut next = wealth.clone();
        state.outbox.extend(next.take_events());
        next.set_version(version);
        state.items.insert(next.id().clone(), next.clone());
        *wealth = next;
        Ok(())
    }
}

#[derive(Default)]
struct PlanState {
    items: BTreeMap<RetirementPlanId, RetirementPlan>,
    outbox: Vec<RetirementPlanEvent>,
}

#[derive(Default)]
pub struct InMemoryRetirementPlanRepository {
    state: Mutex<PlanState>,
}

impl InMemoryRetirementPlanRepository {
    fn lock(&self) -> Result<MutexGuard<'_, PlanState>, RepositoryError> {
        self.state.lock().map_err(|_| RepositoryError::Unavailable)
    }

    pub fn outbox(&self) -> Result<Vec<RetirementPlanEvent>, RepositoryError> {
        Ok(self.lock()?.outbox.clone())
    }
}

impl RetirementPlanRepository for InMemoryRetirementPlanRepository {
    fn by_id(&self, id: &RetirementPlanId) -> Result<Option<RetirementPlan>, RepositoryError> {
        Ok(self.lock()?.items.get(id).cloned())
    }

    fn add(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        if state.items.contains_key(plan.id()) {
            return Err(RepositoryError::AlreadyExists);
        }
        let mut next = plan.clone();
        state.outbox.extend(next.take_events());
        next.set_version(1);
        state.items.insert(next.id().clone(), next.clone());
        *plan = next;
        Ok(())
    }

    fn save(&self, plan: &mut RetirementPlan) -> Result<(), RepositoryError> {
        let mut state = self.lock()?;
        let stored = state
            .items
            .get(plan.id())
            .ok_or(RepositoryError::NotFound)?;
        if stored.version() != plan.version() {
            return Err(RepositoryError::Conflict);
        }
        let version = plan
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        let mut next = plan.clone();
        state.outbox.extend(next.take_events());
        next.set_version(version);
        state.items.insert(next.id().clone(), next.clone());
        *plan = next;
        Ok(())
    }
}

//! Repositórios em memória, com concorrência otimista e outbox (E2).
//! Ao gravar, os eventos pendentes vão para a outbox na mesma operação
//! atômica (o mesmo lock), como fará a transação do SQLite.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::{
    FixedBill, FixedBillId, FixedBillRepository, GoalsEvent, RepositoryError, SavingsBox,
    SavingsBoxId, SavingsBoxRepository, SavingsGroup, SavingsGroupId, SavingsGroupRepository,
};

trait Versioned: Clone {
    type Id: Ord + Clone;
    fn key(&self) -> &Self::Id;
    fn version(&self) -> u64;
    fn set_version(&mut self, version: u64);
    fn take_events(&mut self) -> Vec<GoalsEvent>;
}

impl Versioned for SavingsBox {
    type Id = SavingsBoxId;
    fn key(&self) -> &SavingsBoxId {
        self.id()
    }
    fn version(&self) -> u64 {
        SavingsBox::version(self)
    }
    fn set_version(&mut self, version: u64) {
        SavingsBox::set_version(self, version);
    }
    fn take_events(&mut self) -> Vec<GoalsEvent> {
        SavingsBox::take_events(self)
    }
}

impl Versioned for FixedBill {
    type Id = FixedBillId;
    fn key(&self) -> &FixedBillId {
        self.id()
    }
    fn version(&self) -> u64 {
        FixedBill::version(self)
    }
    fn set_version(&mut self, version: u64) {
        FixedBill::set_version(self, version);
    }
    fn take_events(&mut self) -> Vec<GoalsEvent> {
        FixedBill::take_events(self)
    }
}

impl Versioned for SavingsGroup {
    type Id = SavingsGroupId;
    fn key(&self) -> &SavingsGroupId {
        self.id()
    }
    fn version(&self) -> u64 {
        SavingsGroup::version(self)
    }
    fn set_version(&mut self, version: u64) {
        SavingsGroup::set_version(self, version);
    }
    fn take_events(&mut self) -> Vec<GoalsEvent> {
        SavingsGroup::take_events(self)
    }
}

type Outbox = Arc<Mutex<Vec<GoalsEvent>>>;

struct Repo<A: Versioned> {
    items: Mutex<BTreeMap<A::Id, A>>,
    outbox: Outbox,
}

impl<A: Versioned> Default for Repo<A> {
    fn default() -> Self {
        Self::sharing(Outbox::default())
    }
}

impl<A: Versioned> Repo<A> {
    fn sharing(outbox: Outbox) -> Self {
        Self {
            items: Mutex::new(BTreeMap::new()),
            outbox,
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, BTreeMap<A::Id, A>>, RepositoryError> {
        self.items.lock().map_err(|_| RepositoryError::Unavailable)
    }

    fn by_id(&self, id: &A::Id) -> Result<Option<A>, RepositoryError> {
        Ok(self.lock()?.get(id).cloned())
    }

    fn all(&self) -> Result<Vec<A>, RepositoryError> {
        Ok(self.lock()?.values().cloned().collect())
    }

    /// Grava o item e os eventos com o lock dos itens preso, para que
    /// ninguém leia um sem o outro.
    fn store(
        &self,
        items: &mut BTreeMap<A::Id, A>,
        item: &mut A,
        version: u64,
    ) -> Result<(), RepositoryError> {
        let mut outbox = self
            .outbox
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?;
        item.set_version(version);
        outbox.extend(item.take_events());
        items.insert(item.key().clone(), item.clone());
        Ok(())
    }

    fn add(&self, item: &mut A) -> Result<(), RepositoryError> {
        let mut items = self.lock()?;
        if items.contains_key(item.key()) {
            return Err(RepositoryError::AlreadyExists);
        }
        self.store(&mut items, item, 1)
    }

    fn save(&self, item: &mut A) -> Result<(), RepositoryError> {
        let mut items = self.lock()?;
        let stored = items.get(item.key()).ok_or(RepositoryError::NotFound)?;
        if stored.version() != item.version() {
            return Err(RepositoryError::Conflict);
        }
        let next = item
            .version()
            .checked_add(1)
            .ok_or(RepositoryError::Unavailable)?;
        self.store(&mut items, item, next)
    }

    fn outbox(&self) -> Result<Vec<GoalsEvent>, RepositoryError> {
        Ok(self
            .outbox
            .lock()
            .map_err(|_| RepositoryError::Unavailable)?
            .clone())
    }
}

#[derive(Default)]
pub struct InMemorySavingsBoxRepository(Repo<SavingsBox>);

impl InMemorySavingsBoxRepository {
    pub fn outbox(&self) -> Result<Vec<GoalsEvent>, RepositoryError> {
        self.0.outbox()
    }
}

impl SavingsBoxRepository for InMemorySavingsBoxRepository {
    fn by_id(&self, id: &SavingsBoxId) -> Result<Option<SavingsBox>, RepositoryError> {
        self.0.by_id(id)
    }
    fn all(&self) -> Result<Vec<SavingsBox>, RepositoryError> {
        self.0.all()
    }
    fn add(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError> {
        self.0.add(savings_box)
    }
    fn save(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError> {
        self.0.save(savings_box)
    }
}

#[derive(Default)]
pub struct InMemoryFixedBillRepository(Repo<FixedBill>);

impl InMemoryFixedBillRepository {
    pub fn outbox(&self) -> Result<Vec<GoalsEvent>, RepositoryError> {
        self.0.outbox()
    }
}

impl FixedBillRepository for InMemoryFixedBillRepository {
    fn by_id(&self, id: &FixedBillId) -> Result<Option<FixedBill>, RepositoryError> {
        self.0.by_id(id)
    }
    fn all(&self) -> Result<Vec<FixedBill>, RepositoryError> {
        self.0.all()
    }
    fn add(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError> {
        self.0.add(fixed_bill)
    }
    fn save(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError> {
        self.0.save(fixed_bill)
    }
}

/// Caixinhas e contas fixas com uma outbox só, em ordem de gravação: a fila
/// que o despachante do app lê (GW1).
pub struct InMemoryGoalsStore {
    boxes: Repo<SavingsBox>,
    bills: Repo<FixedBill>,
    groups: Repo<SavingsGroup>,
}

impl Default for InMemoryGoalsStore {
    fn default() -> Self {
        let outbox = Outbox::default();
        Self {
            boxes: Repo::sharing(outbox.clone()),
            bills: Repo::sharing(outbox.clone()),
            groups: Repo::sharing(outbox),
        }
    }
}

impl SavingsGroupRepository for InMemoryGoalsStore {
    fn by_id(&self, id: &SavingsGroupId) -> Result<Option<SavingsGroup>, RepositoryError> {
        self.groups.by_id(id)
    }
    fn all(&self) -> Result<Vec<SavingsGroup>, RepositoryError> {
        self.groups.all()
    }
    fn add(&self, savings_group: &mut SavingsGroup) -> Result<(), RepositoryError> {
        self.groups.add(savings_group)
    }
    fn save(&self, savings_group: &mut SavingsGroup) -> Result<(), RepositoryError> {
        self.groups.save(savings_group)
    }
}

impl InMemoryGoalsStore {
    pub fn outbox(&self) -> Result<Vec<GoalsEvent>, RepositoryError> {
        self.boxes.outbox()
    }
}

impl SavingsBoxRepository for InMemoryGoalsStore {
    fn by_id(&self, id: &SavingsBoxId) -> Result<Option<SavingsBox>, RepositoryError> {
        self.boxes.by_id(id)
    }
    fn all(&self) -> Result<Vec<SavingsBox>, RepositoryError> {
        self.boxes.all()
    }
    fn add(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError> {
        self.boxes.add(savings_box)
    }
    fn save(&self, savings_box: &mut SavingsBox) -> Result<(), RepositoryError> {
        self.boxes.save(savings_box)
    }
}

impl FixedBillRepository for InMemoryGoalsStore {
    fn by_id(&self, id: &FixedBillId) -> Result<Option<FixedBill>, RepositoryError> {
        self.bills.by_id(id)
    }
    fn all(&self) -> Result<Vec<FixedBill>, RepositoryError> {
        self.bills.all()
    }
    fn add(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError> {
        self.bills.add(fixed_bill)
    }
    fn save(&self, fixed_bill: &mut FixedBill) -> Result<(), RepositoryError> {
        self.bills.save(fixed_bill)
    }
}

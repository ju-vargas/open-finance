//! Aggregate **CategoryRule**: compras com este nome vão para esta categoria
//! (RN1–RN3).

use std::collections::BTreeMap;
use std::fmt;

use time::macros::date;
use time::{Date, OffsetDateTime};

use crate::CategoryRuleId;
use crate::error::{IngestionError, RepositoryError};
use crate::repository::{CategoryRuleRepository, TransactionRepository};
use crate::text;
use crate::transaction::{MAX_CATEGORY_LEN, MAX_DESCRIPTION_LEN, Transaction};

const MAX_ATTEMPTS: usize = 5;
/// Todas as transações: o banco compara datas como texto de 4 dígitos no ano.
const FIRST_DAY: Date = date!(1900 - 01 - 01);
const LAST_DAY: Date = date!(9999 - 12 - 31);

/// "02/03": o número da parcela, de 1 até o total.
fn installment_of(word: &str) -> Option<(u8, u8)> {
    let number = |s: &str| {
        (1..=2)
            .contains(&s.len())
            .then(|| s.parse::<u8>().ok())
            .flatten()
    };
    word.split_once('/')
        .and_then(|(at, of)| Some((number(at)?, number(of)?)))
        .filter(|(at, of)| *at >= 1 && at <= of)
}

/// O nome da loja numa descrição: sem espaços repetidos, sem a parcela no fim
/// e sem a forma de pagamento que o banco põe antes ("Compra no débito|LOJA").
pub(crate) fn shown_name(description: &str) -> String {
    let store = description
        .split_once('|')
        .map(|(_, store)| store)
        .filter(|store| !store.trim().is_empty())
        .unwrap_or(description);
    let mut words: Vec<&str> = store.split_whitespace().collect();
    if words.last().is_some_and(|w| installment_of(w).is_some()) {
        words.pop();
        while words
            .last()
            .is_some_and(|w| ["-", "PARC", "PARC.", "PARCELA"].contains(&w.to_uppercase().as_str()))
        {
            words.pop();
        }
    }
    words.join(" ")
}

/// O número da parcela e o total, no fim da descrição ("LOJA 02/10", BC12).
pub(crate) fn installment_number(description: &str) -> Option<(u8, u8)> {
    description
        .split_whitespace()
        .last()
        .and_then(installment_of)
}

/// Pix e transferências: gastos diferentes com a mesma descrição (RN1).
fn is_generic(key: &str) -> bool {
    key.split(|c: char| !c.is_alphanumeric())
        .any(|w| ["PIX", "TED", "DOC"].contains(&w) || w.starts_with("TRANSF"))
}

/// O nome e a identidade da regra que alcança esta descrição. `None`: a
/// descrição não identifica uma loja (RN1).
fn identify(description: &str) -> Option<(String, CategoryRuleId)> {
    // Na descrição inteira: o banco pode pôr "Transferência" antes do nome.
    if is_generic(&text::for_matching(description)) {
        return None;
    }
    let name = shown_name(description);
    CategoryRuleId::new(&text::for_matching(&name))
        .ok()
        .map(|id| (name, id))
}

/// O nome que a regra desta descrição teria. `None`: não pode ter regra (RN1).
pub fn category_rule_name(description: &str) -> Option<String> {
    identify(description).map(|(name, _)| name)
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Clone, PartialEq, Eq)]
pub struct CategoryRuleSnapshot {
    pub category_rule_id: CategoryRuleId,
    pub name: String,
    pub category: String,
}

/// Sem `Debug` do nome: diz onde o usuário compra (C3).
#[derive(Clone)]
pub struct CategoryRule {
    id: CategoryRuleId,
    name: String,
    category: String,
    version: u64,
}

impl fmt::Debug for CategoryRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryRule").finish_non_exhaustive()
    }
}

impl CategoryRule {
    /// SetCategoryRule para um nome ainda sem regra.
    pub fn new(description: &str, category: &str) -> Result<Self, IngestionError> {
        let description = text::required(description, MAX_DESCRIPTION_LEN)?;
        let category = text::required(category, MAX_CATEGORY_LEN)?;
        let (name, id) = identify(&description).ok_or(IngestionError::NotAStoreName)?;
        Ok(Self {
            id,
            name,
            category,
            version: 0,
        })
    }

    pub fn snapshot(&self) -> CategoryRuleSnapshot {
        CategoryRuleSnapshot {
            category_rule_id: self.id.clone(),
            name: self.name.clone(),
            category: self.category.clone(),
        }
    }

    pub fn restore(s: CategoryRuleSnapshot) -> Result<Self, IngestionError> {
        Ok(Self {
            id: s.category_rule_id,
            name: text::required(&s.name, MAX_DESCRIPTION_LEN)?,
            category: text::required(&s.category, MAX_CATEGORY_LEN)?,
            version: 0,
        })
    }

    /// SetCategoryRule para um nome que já tem regra.
    pub fn change_category(&mut self, category: &str) -> Result<(), IngestionError> {
        self.category = text::required(category, MAX_CATEGORY_LEN)?;
        Ok(())
    }

    pub fn category_rule_id(&self) -> &CategoryRuleId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }
}

/// As regras de agora, para consultar por descrição.
pub struct CategoryRules(BTreeMap<CategoryRuleId, String>);

impl CategoryRules {
    pub fn load<R: CategoryRuleRepository + ?Sized>(store: &R) -> Result<Self, RepositoryError> {
        Ok(Self(
            store
                .all_category_rules()?
                .into_iter()
                .map(|r| (r.id, r.category))
                .collect(),
        ))
    }

    /// A categoria que a regra dá a esta descrição.
    pub fn category_for(&self, description: &str) -> Option<&str> {
        if self.0.is_empty() {
            return None;
        }
        let (_, id) = identify(description)?;
        self.0.get(&id).map(String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetCategoryRuleError {
    Invalid(IngestionError),
    Repository(RepositoryError),
}

/// Comando SetCategoryRule: cria a regra do nome ou troca a categoria dela.
/// Se outra gravação chegou antes, relê e refaz.
pub fn set_category_rule<R: CategoryRuleRepository + ?Sized>(
    store: &R,
    description: &str,
    category: &str,
) -> Result<(), SetCategoryRuleError> {
    let new = CategoryRule::new(description, category).map_err(SetCategoryRuleError::Invalid)?;
    for _ in 0..MAX_ATTEMPTS {
        let saved = match store
            .category_rule_by_id(new.category_rule_id())
            .map_err(SetCategoryRuleError::Repository)?
        {
            Some(mut rule) => {
                rule.change_category(category)
                    .map_err(SetCategoryRuleError::Invalid)?;
                CategoryRuleRepository::save(store, &mut rule)
            }
            None => CategoryRuleRepository::add(store, &mut new.clone()),
        };
        match saved {
            Ok(()) => return Ok(()),
            Err(
                RepositoryError::Conflict
                | RepositoryError::AlreadyExists
                | RepositoryError::NotFound,
            ) => {}
            Err(e) => return Err(SetCategoryRuleError::Repository(e)),
        }
    }
    Err(SetCategoryRuleError::Repository(RepositoryError::Conflict))
}

/// Aplica as regras aos gastos já importados (RN2), um por gravação. Repetir
/// não muda nada. Devolve quantos mudaram.
pub fn apply_category_rules<R>(store: &R, now: OffsetDateTime) -> Result<usize, RepositoryError>
where
    R: TransactionRepository + CategoryRuleRepository + ?Sized,
{
    let rules = CategoryRules::load(store)?;
    if rules.0.is_empty() {
        return Ok(0);
    }
    let mut changed: usize = 0;
    for tx in store.transactions_between(FIRST_DAY, LAST_DAY)? {
        if apply_to(store, &rules, tx, now)? {
            changed = changed.saturating_add(1);
        }
    }
    Ok(changed)
}

fn apply_to<R: TransactionRepository + ?Sized>(
    store: &R,
    rules: &CategoryRules,
    mut tx: Transaction,
    now: OffsetDateTime,
) -> Result<bool, RepositoryError> {
    for _ in 0..MAX_ATTEMPTS {
        let Some(category) = rules.category_for(tx.description()) else {
            return Ok(false);
        };
        let skipped = !tx.is_expense() || tx.has_own_category();
        if skipped || text::same_category(category, tx.category()) {
            return Ok(false);
        }
        // A categoria da regra já foi conferida, e é um gasto.
        if tx.change_category(category, now).is_err() {
            return Ok(false);
        }
        match TransactionRepository::save(store, &mut tx) {
            Ok(()) => return Ok(true),
            Err(RepositoryError::Conflict) => match store.transaction_by_id(tx.transaction_id())? {
                Some(newer) => tx = newer,
                None => return Ok(false),
            },
            Err(e) => return Err(e),
        }
    }
    Err(RepositoryError::Conflict)
}

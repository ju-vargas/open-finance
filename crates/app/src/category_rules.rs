//! As regras de categoria por nome (RN1–RN4).

use ingestion::{
    CategoryRule, CategoryRuleRepository, SetCategoryRuleError, apply_category_rules,
    set_category_rule,
};

use crate::app::{App, AppError};
use crate::clock::Clock;

/// Uma regra. Sem `Debug`: diz onde o usuário compra (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct CategoryRuleView {
    pub name: String,
    pub category: String,
}

impl<C: Clock> App<C> {
    /// As regras, por nome.
    pub fn category_rules(&self) -> Result<Vec<CategoryRuleView>, AppError> {
        Ok(self
            .ingestion
            .all_category_rules()
            .map_err(|_| AppError::StorageUnavailable)?
            .into_iter()
            .map(|r| CategoryRuleView {
                name: r.name().to_owned(),
                category: r.category().to_owned(),
            })
            .collect())
    }

    /// SetCategoryRule: cria a regra do nome ou troca a categoria dela, e a
    /// aplica às compras já importadas (RN2).
    pub fn set_category_rule(&self, name: &str, category: &str) -> Result<(), AppError> {
        // Antes de olhar a categoria: um nome que não serve é o erro principal.
        CategoryRule::new(name, "-").map_err(|_| AppError::InvalidCategoryRule)?;
        self.save_category_rule(name, &self.category_or_new(category)?)
    }

    pub(crate) fn save_category_rule(&self, name: &str, category: &str) -> Result<(), AppError> {
        set_category_rule(&*self.ingestion, name, category).map_err(|e| match e {
            SetCategoryRuleError::Invalid(_) => AppError::InvalidCategoryRule,
            SetCategoryRuleError::Repository(_) => AppError::StorageUnavailable,
        })?;
        apply_category_rules(&*self.ingestion, self.clock.now())
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(())
    }

    /// RemoveCategoryRule: os gastos já categorizados ficam como estão (RN2).
    pub fn remove_category_rule(&self, name: &str) -> Result<(), AppError> {
        // A identidade sai do nome; a categoria não importa.
        let rule = CategoryRule::new(name, "-").map_err(|_| AppError::InvalidCategoryRule)?;
        CategoryRuleRepository::remove(&*self.ingestion, rule.category_rule_id())
            .map_err(|_| AppError::StorageUnavailable)
    }
}

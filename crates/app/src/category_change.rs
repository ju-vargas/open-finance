//! Trocar a categoria de um gasto e anotá-lo (TC1–TC3, NC1, NG1, NG2).

use std::collections::BTreeMap;

use ingestion::{
    CashExpense, CashExpenseId, CashExpenseRepository, IngestionError, RepositoryError,
    Transaction, TransactionId, TransactionRepository,
};
use serde::Serialize;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::reactions::MAX_ATTEMPTS;

/// Para o nome caber nas telas (NC2).
const MAX_NEW_CATEGORY_LEN: usize = 40;

/// Qual gasto, para a tela devolver ao trocar a categoria.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ExpenseKey {
    Transaction(String),
    CashExpense(String),
}

enum Failed {
    Unknown,
    Refused(IngestionError),
    Storage,
}

fn refused(failed: Failed, invalid: AppError) -> AppError {
    match failed {
        Failed::Unknown | Failed::Refused(IngestionError::NotAnExpense) => AppError::UnknownExpense,
        Failed::Refused(_) => invalid,
        Failed::Storage => AppError::StorageUnavailable,
    }
}

impl<C: Clock> App<C> {
    /// As categorias com algum gasto ou regra, por nome (TC3, NC2). Entrega
    /// antes o que estiver pendente.
    pub fn category_names(&self) -> Result<Vec<String>, AppError> {
        let mut names: BTreeMap<String, String> = self
            .all_categories()?
            .iter()
            .map(|c| (c.name().to_lowercase(), c.name().to_owned()))
            .collect();
        for rule in self.category_rules()? {
            names
                .entry(rule.category.to_lowercase())
                .or_insert(rule.category);
        }
        Ok(names.into_values().collect())
    }

    /// Não grava nada: uma categoria nova nasce com o primeiro gasto (NC1).
    pub(crate) fn category_or_new(&self, category: &str) -> Result<String, AppError> {
        let typed = category.trim();
        let name = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        let same = |n: &String| {
            let n = n.to_lowercase();
            n == name.to_lowercase() || n == typed.to_lowercase()
        };
        if let Some(existing) = self.category_names()?.into_iter().find(same) {
            return Ok(existing);
        }
        if name.is_empty()
            || name.chars().count() > MAX_NEW_CATEGORY_LEN
            || typed.chars().any(char::is_control)
        {
            return Err(AppError::InvalidCategory);
        }
        Ok(name)
    }

    /// ChangeCategory (TC1). Vale para todas as compras com o mesmo nome (RN2); num Pix ou num gasto
    /// em dinheiro, só para este. A entrega ao Daily Limit acontece na próxima
    /// leitura.
    pub fn change_expense_category(
        &self,
        expense: &ExpenseKey,
        category: &str,
    ) -> Result<(), AppError> {
        let name = &self.category_or_new(category)?;
        let now = self.clock.now();
        let store_name = self.change_expense(
            expense,
            |t| {
                t.change_category(name, now)?;
                t.follow_category_rules();
                Ok(ingestion::category_rule_name(t.description()))
            },
            |c| c.change_category(name, now).map(|()| None),
        );
        match store_name.map_err(|e| refused(e, AppError::InvalidCategory))? {
            Some(store_name) => self.save_category_rule(&store_name, name),
            None => Ok(()),
        }
    }

    /// ChangeCategory sem criar regra: nenhuma muda esta compra depois (NG2).
    pub fn change_only_this_expense(
        &self,
        expense: &ExpenseKey,
        category: &str,
    ) -> Result<(), AppError> {
        let name = &self.category_or_new(category)?;
        let now = self.clock.now();
        self.change_expense(
            expense,
            |t| t.change_own_category(name, now),
            |c| c.change_category(name, now),
        )
        .map_err(|e| refused(e, AppError::InvalidCategory))
    }

    /// AnnotateExpense (NG1). Um texto vazio apaga a nota.
    pub fn annotate_expense(&self, expense: &ExpenseKey, note: &str) -> Result<(), AppError> {
        self.change_expense(expense, |t| t.annotate(note), |c| c.annotate(note))
            .map_err(|e| refused(e, AppError::InvalidNote))
    }

    /// MarkOneOff (OF1). Só uma transação: um gasto em dinheiro não tem a marca.
    pub fn mark_one_off_expense(
        &self,
        transaction_id: &str,
        is_one_off: bool,
    ) -> Result<(), AppError> {
        self.change_expense(
            &ExpenseKey::Transaction(transaction_id.to_owned()),
            |t| t.mark_one_off(is_one_off),
            |_| Err(IngestionError::NotAnExpense),
        )
        .map_err(|e| refused(e, AppError::UnknownExpense))
    }

    fn change_expense<T>(
        &self,
        expense: &ExpenseKey,
        on_transaction: impl Fn(&mut Transaction) -> Result<T, IngestionError>,
        on_cash: impl Fn(&mut CashExpense) -> Result<T, IngestionError>,
    ) -> Result<T, Failed> {
        let storage = |_| Failed::Storage;
        for _ in 0..MAX_ATTEMPTS {
            let (done, saved) = match expense {
                ExpenseKey::Transaction(id) => {
                    let id = TransactionId::new(id).map_err(|_| Failed::Unknown)?;
                    let mut transaction = self
                        .ingestion
                        .transaction_by_id(&id)
                        .map_err(storage)?
                        .ok_or(Failed::Unknown)?;
                    let done = on_transaction(&mut transaction).map_err(Failed::Refused)?;
                    let saved = TransactionRepository::save(&*self.ingestion, &mut transaction);
                    (done, saved)
                }
                ExpenseKey::CashExpense(id) => {
                    let id = CashExpenseId::new(id).map_err(|_| Failed::Unknown)?;
                    let mut cash = self
                        .ingestion
                        .cash_expense_by_id(&id)
                        .map_err(storage)?
                        .ok_or(Failed::Unknown)?;
                    let done = on_cash(&mut cash).map_err(Failed::Refused)?;
                    let saved = CashExpenseRepository::save(&*self.ingestion, &mut cash);
                    (done, saved)
                }
            };
            match saved {
                Ok(()) => return Ok(done),
                Err(RepositoryError::Conflict) => {}
                Err(_) => return Err(Failed::Storage),
            }
        }
        Err(Failed::Storage)
    }
}

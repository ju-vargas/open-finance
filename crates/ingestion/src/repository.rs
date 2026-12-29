//! Portas de persistência de Ingestion.

use time::Date;

use crate::account::Account;
use crate::card::Card;
use crate::cash_expense::CashExpense;
use crate::category_rule::CategoryRule;
use crate::error::RepositoryError;
use crate::investment_position::InvestmentPosition;
use crate::transaction::{Transaction, TransactionHash};
use crate::{
    AccountId, CardId, CashExpenseId, CategoryRuleId, InvestmentPositionId, TransactionId,
};

pub trait TransactionRepository {
    fn transaction_by_id(&self, id: &TransactionId)
    -> Result<Option<Transaction>, RepositoryError>;
    fn contains_hash(&self, hash: &TransactionHash) -> Result<bool, RepositoryError>;
    /// Transações com data entre `from` e `to`, inclusive.
    fn transactions_between(
        &self,
        from: Date,
        to: Date,
    ) -> Result<Vec<Transaction>, RepositoryError>;
    /// Insere; `AlreadyExists` se o id ou o hash já existem (deduplicação).
    fn add(&self, transaction: &mut Transaction) -> Result<(), RepositoryError>;
    /// Grava se a versão lida ainda é a gravada; senão, `Conflict`.
    fn save(&self, transaction: &mut Transaction) -> Result<(), RepositoryError>;
}

pub trait CashExpenseRepository {
    fn cash_expense_by_id(
        &self,
        id: &CashExpenseId,
    ) -> Result<Option<CashExpense>, RepositoryError>;
    /// Insere; `AlreadyExists` se o id já existe (o mesmo envio repetido).
    fn add(&self, cash_expense: &mut CashExpense) -> Result<(), RepositoryError>;
    /// Grava se a versão lida ainda é a gravada; senão, `Conflict`.
    fn save(&self, cash_expense: &mut CashExpense) -> Result<(), RepositoryError>;
}

pub trait CategoryRuleRepository {
    fn category_rule_by_id(
        &self,
        id: &CategoryRuleId,
    ) -> Result<Option<CategoryRule>, RepositoryError>;
    /// Pelo id, em ordem alfabética.
    fn all_category_rules(&self) -> Result<Vec<CategoryRule>, RepositoryError>;
    /// Insere; `AlreadyExists` se o nome já tem regra.
    fn add(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError>;
    /// Grava se a versão lida ainda é a gravada; senão, `Conflict`.
    fn save(&self, rule: &mut CategoryRule) -> Result<(), RepositoryError>;
    /// Apagar uma que não existe não é erro.
    fn remove(&self, id: &CategoryRuleId) -> Result<(), RepositoryError>;
}

pub trait AccountRepository {
    fn account_by_id(&self, id: &AccountId) -> Result<Option<Account>, RepositoryError>;
    fn add(&self, account: &mut Account) -> Result<(), RepositoryError>;
    fn save(&self, account: &mut Account) -> Result<(), RepositoryError>;
}

pub trait CardRepository {
    fn card_by_id(&self, id: &CardId) -> Result<Option<Card>, RepositoryError>;
    fn all_cards(&self) -> Result<Vec<Card>, RepositoryError>;
    fn add(&self, card: &mut Card) -> Result<(), RepositoryError>;
    fn save(&self, card: &mut Card) -> Result<(), RepositoryError>;
}

pub trait InvestmentPositionRepository {
    fn position_by_id(
        &self,
        id: &InvestmentPositionId,
    ) -> Result<Option<InvestmentPosition>, RepositoryError>;
    fn all_positions(&self) -> Result<Vec<InvestmentPosition>, RepositoryError>;
    fn add(&self, position: &mut InvestmentPosition) -> Result<(), RepositoryError>;
    fn save(&self, position: &mut InvestmentPosition) -> Result<(), RepositoryError>;
}

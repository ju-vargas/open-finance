//! Domain Events de Ingestion como o Daily Limit os recebe (Customer/Supplier).
//!
//! O `Debug` não mostra descrição nem valor: são dados financeiros pessoais e
//! não devem parar em log.

use std::fmt;

use time::Date;

use crate::{CardId, CashExpenseId, Money, TransactionId};

/// O que o limite precisa saber de uma compra no cartão (BC8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardPurchase {
    pub card_id: CardId,
    /// Já estava nas parcelas futuras de uma fatura com vencimento conhecido:
    /// o limite já a reservava (BC10).
    pub was_future_installment: bool,
}

/// Transação nova, já deduplicada por hash em Ingestion.
/// Saída de dinheiro tem valor negativo; entrada, positivo (D4).
#[derive(Clone)]
pub struct TransactionImported {
    pub transaction_id: TransactionId,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
    pub is_internal_transfer: bool,
    /// Saque no caixa: transferência interna que leva o dinheiro à carteira (I3, D16).
    pub is_cash_withdrawal: bool,
    /// Quem pagou (numa entrada) ou recebeu (numa saída), se a fonte informa (CP1).
    pub counterparty_name: Option<String>,
    /// `None`: não foi no cartão, ou o evento é de antes do BC8.
    pub card_purchase: Option<CardPurchase>,
}

impl TransactionImported {
    /// A palavra-chave, já em maiúsculas, aparece na descrição ou no nome da
    /// contraparte? Os dois são comparados separadamente (CP3).
    pub fn mentions(&self, keyword: &str) -> bool {
        self.description.to_uppercase().contains(keyword)
            || self
                .counterparty_name
                .as_deref()
                .is_some_and(|n| n.to_uppercase().contains(keyword))
    }
}

impl fmt::Debug for TransactionImported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionImported")
            .field("transaction_id", &self.transaction_id)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// A marca de transferência interna (ou de saque) de uma transação mudou
/// depois da importação (I3, D17). Traz data, valor e categoria: é a versão
/// mais nova da transação.
#[derive(Clone)]
pub struct TransactionReclassified {
    pub transaction_id: TransactionId,
    pub date: Date,
    pub amount: Money,
    pub category: String,
    pub is_internal_transfer: bool,
    pub is_cash_withdrawal: bool,
}

impl fmt::Debug for TransactionReclassified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionReclassified")
            .field("transaction_id", &self.transaction_id)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// O dia de uma transação já importada foi corrigido (HR4). Traz a versão mais
/// nova da transação (D17).
#[derive(Clone)]
pub struct TransactionDateCorrected {
    pub transaction_id: TransactionId,
    pub date: Date,
    pub amount: Money,
    pub category: String,
    pub is_internal_transfer: bool,
    pub is_cash_withdrawal: bool,
    pub card_id: Option<CardId>,
}

impl fmt::Debug for TransactionDateCorrected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionDateCorrected")
            .field("transaction_id", &self.transaction_id)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// A fonte passou a informar o nome da contraparte de uma transação já
/// importada (CP2). Traz a versão mais nova da transação (D17).
#[derive(Clone)]
pub struct CounterpartyIdentified {
    pub transaction_id: TransactionId,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
    pub counterparty_name: String,
    pub is_internal_transfer: bool,
    pub is_cash_withdrawal: bool,
}

impl fmt::Debug for CounterpartyIdentified {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CounterpartyIdentified")
            .field("transaction_id", &self.transaction_id)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// Gasto em dinheiro físico registrado à mão. O valor é positivo.
#[derive(Clone)]
pub struct CashExpenseRecorded {
    pub cash_expense_id: CashExpenseId,
    pub date: Date,
    pub amount: Money,
    pub category: String,
}

impl fmt::Debug for CashExpenseRecorded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CashExpenseRecorded")
            .field("cash_expense_id", &self.cash_expense_id)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// O usuário trocou a categoria de um gasto (TC2). O valor é positivo.
#[derive(Clone)]
pub struct CategoryChanged {
    pub expense: ExpenseRef,
    pub date: Date,
    pub amount: Money,
    pub previous_category: String,
    pub category: String,
}

impl fmt::Debug for CategoryChanged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CategoryChanged")
            .field("expense", &self.expense)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

/// Origem de um gasto, para a idempotência.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpenseRef {
    Transaction(TransactionId),
    CashExpense(CashExpenseId),
}

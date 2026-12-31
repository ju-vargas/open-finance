//! Domain Events publicados por Ingestion.
//!
//! Atenção (C3): os eventos levam valores e descrições. Nunca registre um
//! evento em log com `{:?}`; registre só o tipo e o id.

use time::{Date, OffsetDateTime};

use crate::transaction::CounterpartyName;
use crate::{
    AccountId, AccountKind, AssetClass, CardId, CashExpenseId, DatedBill, InvestmentPositionId,
    Money, TransactionId,
};

/// Qual gasto: uma transação ou um gasto em dinheiro (TC1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpenseId {
    Transaction(TransactionId),
    CashExpense(CashExpenseId),
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestionEvent {
    /// A busca no Open Finance trouxe a conta e o saldo mudou (I2).
    AccountBalanceUpdated {
        account_id: AccountId,
        occurred_on: OffsetDateTime,
        balance: Money,
        kind: AccountKind,
    },
    /// A busca trouxe o cartão, novo ou com mudança (D11).
    CardFetched {
        card_id: CardId,
        occurred_on: OffsetDateTime,
        name: String,
        open_bill: Money,
    },
    /// As faturas de um cartão com datas mudaram: quanto vence em cada dia
    /// (BC8). A soma do que é devido é a fatura em aberto do CardFetched.
    CardBillsUpdated {
        card_id: CardId,
        occurred_on: OffsetDateTime,
        bills: Vec<DatedBill>,
    },
    /// Transação nova, de hash ainda inexistente.
    TransactionImported {
        transaction_id: TransactionId,
        occurred_on: OffsetDateTime,
        date: Date,
        amount: Money,
        description: String,
        category: String,
        is_internal_transfer: bool,
        is_cash_withdrawal: bool,
        /// O nome de quem pagou ou recebeu (CP1). Eventos gravados antes vêm sem.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        counterparty_name: Option<CounterpartyName>,
        /// O cartão, se foi nele (BC8). Eventos gravados antes vêm sem.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        card_id: Option<CardId>,
        /// Estava nas parcelas futuras já publicadas do cartão (BC10).
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "std::ops::Not::not")
        )]
        was_future_installment: bool,
    },
    /// A marca de transferência interna mudou depois da importação (I3).
    /// Leva data, valor e categoria para os consumidores não precisarem
    /// guardar cópias das transações (D17).
    TransactionReclassified {
        transaction_id: TransactionId,
        occurred_on: OffsetDateTime,
        date: Date,
        amount: Money,
        category: String,
        is_internal_transfer: bool,
        is_cash_withdrawal: bool,
    },
    /// O dia de uma transação já importada foi corrigido (HR4). Leva a versão
    /// mais nova da transação (D17).
    TransactionDateCorrected {
        transaction_id: TransactionId,
        occurred_on: OffsetDateTime,
        previous_date: Date,
        date: Date,
        amount: Money,
        category: String,
        is_internal_transfer: bool,
        is_cash_withdrawal: bool,
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        card_id: Option<CardId>,
    },
    /// A fonte passou a informar o nome da contraparte de uma transação já
    /// importada (CP2). Leva a versão mais nova da transação (D17).
    CounterpartyIdentified {
        transaction_id: TransactionId,
        occurred_on: OffsetDateTime,
        date: Date,
        amount: Money,
        description: String,
        category: String,
        counterparty_name: CounterpartyName,
        is_internal_transfer: bool,
        is_cash_withdrawal: bool,
    },
    /// O usuário registrou à mão um gasto em dinheiro físico.
    CashExpenseRecorded {
        cash_expense_id: CashExpenseId,
        occurred_on: OffsetDateTime,
        date: Date,
        amount: Money,
        category: String,
    },
    /// O usuário trocou a categoria de um gasto (TC1).
    CategoryChanged {
        expense_id: ExpenseId,
        occurred_on: OffsetDateTime,
        date: Date,
        /// Quanto foi gasto: sempre positivo.
        amount: Money,
        previous_category: String,
        category: String,
    },
    /// A busca trouxe uma posição nova ou com mudança; posição que sumiu vem com valor zero (I7).
    InvestmentPositionUpdated {
        investment_position_id: InvestmentPositionId,
        occurred_on: OffsetDateTime,
        asset_name: String,
        ticker: String,
        value: Money,
        /// O valor aplicado (CX6). Eventos gravados antes dele vêm sem.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        applied: Option<Money>,
        /// A classe (AC4). Eventos gravados antes dela vêm sem.
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        asset_class: Option<AssetClass>,
    },
}

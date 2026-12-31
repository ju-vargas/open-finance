//! Aggregate **Transaction**: transação bruta do Open Finance, com o hash de
//! deduplicação e a marca de transferência interna.

use std::fmt;

use rust_decimal::RoundingStrategy;
use time::{Date, OffsetDateTime};

use crate::error::IngestionError;
use crate::events::{ExpenseId, IngestionEvent};
use crate::text::{self, InvalidText};
use crate::{AccountId, CardId, Money, TransactionId};

pub(crate) const MAX_DESCRIPTION_LEN: usize = 500;
pub(crate) const MAX_CATEGORY_LEN: usize = 100;
const MAX_COUNTERPARTY_NAME_LEN: usize = 200;
/// I6: transação sem categoria.
const DEFAULT_CATEGORY: &str = "Outros";

/// A categoria conferida; vazia, vira "Outros" (I6).
pub(crate) fn category_or_default(category: &str) -> Result<String, InvalidText> {
    let category = text::clean(category, MAX_CATEGORY_LEN)?;
    Ok(if category.is_empty() {
        DEFAULT_CATEGORY.to_owned()
    } else {
        category
    })
}

/// De onde veio a transação: uma conta ou um cartão, nunca os dois.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionSource {
    Account(AccountId),
    Card(CardId),
}

impl TransactionSource {
    fn card_id(&self) -> Option<&CardId> {
        match self {
            Self::Card(id) => Some(id),
            Self::Account(_) => None,
        }
    }
}

/// Transaction Hash: data + valor + descrição, normalizados (I4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionHash(String);

impl TransactionHash {
    pub fn of(date: Date, amount: &Money, description: &str) -> Self {
        let mut value = amount
            .amount()
            .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
        value.rescale(2);
        Self(format!(
            "{:04}-{:02}-{:02}|{}|{}",
            date.year(),
            date.month() as u8,
            date.day(),
            value,
            text::for_hash(description)
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// O nome de quem pagou (numa entrada) ou de quem recebeu (numa saída),
/// como a fonte o informa (CP1). Dado pessoal: o `Debug` não o mostra.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
#[derive(Clone, PartialEq, Eq)]
pub struct CounterpartyName(String);

impl CounterpartyName {
    /// `None` se o nome é vazio, longo demais ou tem caractere de controle:
    /// um nome inválido não impede a importação.
    pub fn new(name: &str) -> Option<Self> {
        text::required(name, MAX_COUNTERPARTY_NAME_LEN)
            .ok()
            .map(Self)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for CounterpartyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CounterpartyName(..)")
    }
}

/// Marca de transferência interna (I3). Um saque é sempre também interno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Classification {
    pub is_internal_transfer: bool,
    pub is_cash_withdrawal: bool,
}

/// Dados de uma transação a importar, já com o sinal do domínio:
/// saída negativa, entrada positiva (I4b).
#[derive(Clone)]
pub struct NewTransaction {
    pub transaction_id: TransactionId,
    pub source: TransactionSource,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
    /// O que a fonte disse da contraparte: `Some(true)` é o próprio usuário,
    /// `Some(false)` é outra pessoa (I3). Guardado para os pares futuros.
    pub counterparty_is_self: Option<bool>,
    /// O nome da contraparte, ainda sem conferência (CP1).
    pub counterparty_name: Option<String>,
}

impl fmt::Debug for NewTransaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewTransaction")
            .field("transaction_id", &self.transaction_id)
            .finish_non_exhaustive()
    }
}

/// O estado de uma Transaction, só dados (P1). O hash não entra: é recalculado.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionSnapshot {
    pub transaction_id: TransactionId,
    pub source: TransactionSource,
    pub date: Date,
    pub amount: Money,
    pub description: String,
    pub category: String,
    pub is_internal_transfer: bool,
    pub is_cash_withdrawal: bool,
    pub counterparty_is_self: Option<bool>,
    /// Linhas gravadas antes do CP1 vêm sem.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub counterparty_name: Option<CounterpartyName>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub note: Option<String>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "std::ops::Not::not")
    )]
    pub has_own_category: bool,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "std::ops::Not::not")
    )]
    pub is_one_off: bool,
}

#[derive(Debug, Clone)]
pub struct Transaction {
    id: TransactionId,
    source: TransactionSource,
    date: Date,
    amount: Money,
    description: String,
    category: String,
    hash: TransactionHash,
    is_internal_transfer: bool,
    is_cash_withdrawal: bool,
    counterparty_is_self: Option<bool>,
    counterparty_name: Option<CounterpartyName>,
    note: Option<String>,
    has_own_category: bool,
    is_one_off: bool,
    version: u64,
    events: Vec<IngestionEvent>,
}

impl Transaction {
    pub fn snapshot(&self) -> TransactionSnapshot {
        TransactionSnapshot {
            transaction_id: self.id.clone(),
            source: self.source.clone(),
            date: self.date,
            amount: self.amount,
            description: self.description.clone(),
            category: self.category.clone(),
            is_internal_transfer: self.is_internal_transfer,
            is_cash_withdrawal: self.is_cash_withdrawal,
            counterparty_is_self: self.counterparty_is_self,
            counterparty_name: self.counterparty_name.clone(),
            note: self.note.clone(),
            has_own_category: self.has_own_category,
            is_one_off: self.is_one_off,
        }
    }

    /// Reconstrói pelas mesmas validações da importação, sem levantar evento.
    pub fn restore(s: TransactionSnapshot) -> Result<Self, IngestionError> {
        let new = NewTransaction {
            transaction_id: s.transaction_id,
            source: s.source,
            date: s.date,
            amount: s.amount,
            description: s.description,
            category: s.category,
            counterparty_is_self: s.counterparty_is_self,
            counterparty_name: s.counterparty_name.map(|n| n.0),
        };
        let classification = Classification {
            is_internal_transfer: s.is_internal_transfer,
            is_cash_withdrawal: s.is_cash_withdrawal,
        };
        let note = s.note.as_deref().map(text::note).transpose()?.flatten();
        let mut tx = Self::import(new, classification, OffsetDateTime::UNIX_EPOCH)?;
        tx.note = note;
        tx.has_own_category = s.has_own_category;
        tx.is_one_off = s.is_one_off;
        tx.events.clear();
        Ok(tx)
    }

    /// Registra uma transação importada. A deduplicação por hash é conferida
    /// antes, pela importação, e garantida pelo Repository.
    pub fn import(
        new: NewTransaction,
        classification: Classification,
        now: OffsetDateTime,
    ) -> Result<Self, IngestionError> {
        if classification.is_cash_withdrawal && !classification.is_internal_transfer {
            return Err(IngestionError::InvalidClassification);
        }
        let description = text::clean(&new.description, MAX_DESCRIPTION_LEN)?;
        let category = category_or_default(&new.category)?;
        let hash = TransactionHash::of(new.date, &new.amount, &description);
        let mut tx = Self {
            id: new.transaction_id,
            source: new.source,
            date: new.date,
            amount: new.amount,
            description,
            category,
            hash,
            is_internal_transfer: classification.is_internal_transfer,
            is_cash_withdrawal: classification.is_cash_withdrawal,
            counterparty_is_self: new.counterparty_is_self,
            counterparty_name: new
                .counterparty_name
                .as_deref()
                .and_then(CounterpartyName::new),
            note: None,
            has_own_category: false,
            is_one_off: false,
            version: 0,
            events: Vec::new(),
        };
        tx.events.push(IngestionEvent::TransactionImported {
            transaction_id: tx.id.clone(),
            occurred_on: now,
            date: tx.date,
            amount: tx.amount,
            description: tx.description.clone(),
            category: tx.category.clone(),
            is_internal_transfer: tx.is_internal_transfer,
            is_cash_withdrawal: tx.is_cash_withdrawal,
            counterparty_name: tx.counterparty_name.clone(),
            card_id: tx.source.card_id().cloned(),
            was_future_installment: false,
        });
        Ok(tx)
    }

    /// Diz, na importação ainda não gravada, que o cartão já publicava esta
    /// parcela (BC10).
    pub(crate) fn arrives_from_future_installments(&mut self) {
        for event in &mut self.events {
            if let IngestionEvent::TransactionImported {
                was_future_installment,
                ..
            } = event
            {
                *was_future_installment = true;
            }
        }
    }

    pub fn transaction_id(&self) -> &TransactionId {
        &self.id
    }

    pub fn source(&self) -> &TransactionSource {
        &self.source
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn amount(&self) -> Money {
        self.amount
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn hash(&self) -> &TransactionHash {
        &self.hash
    }

    pub fn is_internal_transfer(&self) -> bool {
        self.is_internal_transfer
    }

    pub fn is_cash_withdrawal(&self) -> bool {
        self.is_cash_withdrawal
    }

    pub fn counterparty_is_self(&self) -> Option<bool> {
        self.counterparty_is_self
    }

    pub fn counterparty_name(&self) -> Option<&CounterpartyName> {
        self.counterparty_name.as_ref()
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Nenhuma regra por nome muda a categoria desta compra (NG2).
    pub fn has_own_category(&self) -> bool {
        self.has_own_category
    }

    /// O usuário disse que este gasto não vai se repetir (OF1).
    pub fn is_one_off(&self) -> bool {
        self.is_one_off
    }

    /// Invariante: transferência interna não entra no cálculo de despesa.
    /// Entrada de dinheiro também não é despesa.
    pub fn is_expense(&self) -> bool {
        self.amount.is_negative() && !self.is_internal_transfer
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<IngestionEvent> {
        std::mem::take(&mut self.events)
    }

    /// CorrectInternalTransfer (I3): corrige a marca, à mão ou ao formar um
    /// par com uma transação importada depois. Desmarcar tira também a marca
    /// de saque. Só levanta evento se algo mudou.
    pub fn correct_internal_transfer(
        &mut self,
        is_internal_transfer: bool,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        if self.is_internal_transfer == is_internal_transfer {
            return Ok(());
        }
        self.is_internal_transfer = is_internal_transfer;
        if !is_internal_transfer {
            self.is_cash_withdrawal = false;
        }
        self.events.push(IngestionEvent::TransactionReclassified {
            transaction_id: self.id.clone(),
            occurred_on: now,
            date: self.date,
            amount: self.amount,
            category: self.category.clone(),
            is_internal_transfer: self.is_internal_transfer,
            is_cash_withdrawal: self.is_cash_withdrawal,
        });
        Ok(())
    }

    /// CorrectTransactionDate (HR4): o hash acompanha a data. Só levanta
    /// evento se o dia mudou.
    pub fn correct_date(&mut self, date: Date, now: OffsetDateTime) {
        if self.date == date {
            return;
        }
        let previous_date = std::mem::replace(&mut self.date, date);
        self.hash = TransactionHash::of(date, &self.amount, &self.description);
        self.events.push(IngestionEvent::TransactionDateCorrected {
            transaction_id: self.id.clone(),
            occurred_on: now,
            previous_date,
            date,
            amount: self.amount,
            category: self.category.clone(),
            is_internal_transfer: self.is_internal_transfer,
            is_cash_withdrawal: self.is_cash_withdrawal,
            card_id: self.source.card_id().cloned(),
        });
    }

    /// ChangeCategory (TC1): só de um gasto. Só levanta evento se a categoria
    /// mudou.
    pub fn change_category(
        &mut self,
        category: &str,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        if !self.is_expense() {
            return Err(IngestionError::NotAnExpense);
        }
        let category = text::required(category, MAX_CATEGORY_LEN)?;
        if text::same_category(&category, &self.category) {
            return Ok(());
        }
        let previous_category = std::mem::replace(&mut self.category, category.clone());
        self.events.push(IngestionEvent::CategoryChanged {
            expense_id: ExpenseId::Transaction(self.id.clone()),
            occurred_on: now,
            date: self.date,
            amount: self.amount.negated(),
            previous_category,
            category,
        });
        Ok(())
    }

    /// ChangeCategory de "só esta compra" (NG2): as regras por nome deixam de
    /// alcançá-la, mesmo que a categoria seja a que já tinha.
    pub fn change_own_category(
        &mut self,
        category: &str,
        now: OffsetDateTime,
    ) -> Result<(), IngestionError> {
        self.change_category(category, now)?;
        self.has_own_category = true;
        Ok(())
    }

    pub fn follow_category_rules(&mut self) {
        self.has_own_category = false;
    }

    /// AnnotateExpense (NG1). Sem evento: ninguém reage à nota.
    pub fn annotate(&mut self, note: &str) -> Result<(), IngestionError> {
        if !self.is_expense() {
            return Err(IngestionError::NotAnExpense);
        }
        self.note = text::note(note)?;
        Ok(())
    }

    /// MarkOneOff (OF1). Sem evento: só a média do orçamento do cartão a lê.
    pub fn mark_one_off(&mut self, is_one_off: bool) -> Result<(), IngestionError> {
        if !self.is_expense() {
            return Err(IngestionError::NotAnExpense);
        }
        self.is_one_off = is_one_off;
        Ok(())
    }

    /// IdentifyCounterparty (CP2): a fonte passou a informar o nome de uma
    /// transação já gravada. Só preenche um nome vazio, com um nome válido;
    /// o evento leva a versão mais nova da transação (D17).
    pub fn identify_counterparty(&mut self, name: &str, now: OffsetDateTime) {
        if self.counterparty_name.is_some() {
            return;
        }
        let Some(name) = CounterpartyName::new(name) else {
            return;
        };
        self.counterparty_name = Some(name.clone());
        self.events.push(IngestionEvent::CounterpartyIdentified {
            transaction_id: self.id.clone(),
            occurred_on: now,
            date: self.date,
            amount: self.amount,
            description: self.description.clone(),
            category: self.category.clone(),
            counterparty_name: name,
            is_internal_transfer: self.is_internal_transfer,
            is_cash_withdrawal: self.is_cash_withdrawal,
        });
    }
}

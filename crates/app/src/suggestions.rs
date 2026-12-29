//! Sugestões de contas fixas para a tela (G6, SG1–SG8). Só lê: a conta nasce
//! quando o usuário a cadastra pelo `register_fixed_bill`.

use std::collections::BTreeSet;
use std::sync::Mutex;

use goals::{FixedBillRepository, TransactionId, TransactionToMatch, suggest_fixed_bills};
use serde::Serialize;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::months::CURRENCY;

/// O tamanho máximo da chave, o mesmo que o Goals usa ao normalizar (SG4).
const MAX_KEY_LEN: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuggestionStoreError;

pub trait DismissedSuggestions: Send + Sync {
    /// Guarda a chave; se já está guardada, não faz nada.
    fn dismiss_suggestion(&self, key: &str) -> Result<(), SuggestionStoreError>;
    fn dismissed_suggestions(&self) -> Result<BTreeSet<String>, SuggestionStoreError>;
}

#[derive(Default)]
pub struct InMemoryDismissedSuggestions(Mutex<BTreeSet<String>>);

impl DismissedSuggestions for InMemoryDismissedSuggestions {
    fn dismiss_suggestion(&self, key: &str) -> Result<(), SuggestionStoreError> {
        self.0
            .lock()
            .map_err(|_| SuggestionStoreError)?
            .insert(key.to_owned());
        Ok(())
    }

    fn dismissed_suggestions(&self) -> Result<BTreeSet<String>, SuggestionStoreError> {
        Ok(self.0.lock().map_err(|_| SuggestionStoreError)?.clone())
    }
}

/// Uma sugestão como a interface a vê. Sem `Debug`: dados pessoais.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SuggestedFixedBillView {
    /// O que `dismiss_fixed_bill_suggestion` recebe.
    pub key: String,
    pub description: String,
    /// Em reais, sem sinal, com 2 casas.
    pub amount: String,
    pub day: u8,
    pub match_keyword: Option<String>,
    pub months: u8,
}

/// Não vazia, sem caractere de controle e com até 200 caracteres (SG8).
fn valid_key(key: &str) -> bool {
    !key.trim().is_empty()
        && key.chars().count() <= MAX_KEY_LEN
        && !key.chars().any(char::is_control)
}

/// Uma saída que pode entrar na sugestão (SG3), como o Goals a lê.
struct Outflow {
    id: TransactionId,
    date: time::Date,
    amount: goals::Money,
    description: String,
}

impl<C: Clock> App<C> {
    /// As sugestões ainda não cobertas por uma conta nem descartadas, da
    /// maior para a menor.
    pub fn fixed_bill_suggestions(&self) -> Result<Vec<SuggestedFixedBillView>, AppError> {
        let today = self.clock.today();
        let Some(from) = goals::suggestion_window_start(today) else {
            return Ok(Vec::new());
        };
        let outflows: Vec<Outflow> = self
            .ingestion
            .transactions_between(from, today)
            .map_err(|_| AppError::StorageUnavailable)?
            .iter()
            // Saque é sempre transferência interna no Ingestion (SG3).
            .filter(|t| t.is_expense())
            .filter_map(|t| {
                Some(Outflow {
                    id: TransactionId::new(t.transaction_id().as_str()).ok()?,
                    date: t.date(),
                    amount: goals::Money::new(t.amount().amount(), CURRENCY).ok()?,
                    description: t.description().to_owned(),
                })
            })
            .collect();
        let transactions: Vec<TransactionToMatch<'_>> = outflows
            .iter()
            .map(|o| TransactionToMatch {
                transaction_id: &o.id,
                date: o.date,
                amount: o.amount,
                description: &o.description,
            })
            .collect();
        let bills =
            FixedBillRepository::all(&*self.goals).map_err(|_| AppError::StorageUnavailable)?;
        let dismissed = self
            .dismissed
            .dismissed_suggestions()
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(suggest_fixed_bills(&transactions, &bills, today)
            .into_iter()
            .filter(|s| !dismissed.contains(&s.key))
            .map(|s| SuggestedFixedBillView {
                amount: format!("{:.2}", s.amount.amount()),
                key: s.key,
                description: s.description,
                day: s.day,
                match_keyword: s.match_keyword,
                months: s.months,
            })
            .collect())
    }

    /// "Não é conta fixa": a sugestão não volta mais (SG8).
    pub fn dismiss_fixed_bill_suggestion(&self, key: &str) -> Result<(), AppError> {
        if !valid_key(key) {
            return Err(AppError::InvalidSuggestion);
        }
        self.dismissed
            .dismiss_suggestion(key)
            .map_err(|_| AppError::StorageUnavailable)
    }
}

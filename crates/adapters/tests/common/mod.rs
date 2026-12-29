#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use adapters::{DatabaseKey, SqliteStore};
use daily_limit::{DailyLimit, DailyLimitId, YearMonth};
use ingestion::{
    AccountId, Classification, NewTransaction, Transaction, TransactionId, TransactionSource,
};
use rust_decimal::Decimal;
use time::{Date, OffsetDateTime, macros::date, macros::datetime};

pub const NOW: OffsetDateTime = datetime!(2026-12-17 13:00 UTC);
pub const TODAY: Date = date!(2026 - 12 - 17);

pub fn key() -> DatabaseKey {
    DatabaseKey::from_bytes([7u8; 32])
}

pub fn other_key() -> DatabaseKey {
    DatabaseKey::from_bytes([9u8; 32])
}

/// Diretório temporário apagado no fim do teste, e o caminho do banco nele.
pub fn temp_db() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("financas.db");
    (dir, path)
}

pub fn open(path: &std::path::Path) -> SqliteStore {
    SqliteStore::open(path, &key()).unwrap()
}

pub fn ing_brl(amount: Decimal) -> ingestion::Money {
    ingestion::Money::new(amount, "BRL").unwrap()
}

pub fn transaction(id: &str, date: Date, amount: Decimal, description: &str) -> Transaction {
    Transaction::import(
        NewTransaction {
            transaction_id: TransactionId::new(id).unwrap(),
            source: TransactionSource::Account(AccountId::new("c").unwrap()),
            date,
            amount: ing_brl(amount),
            description: description.into(),
            category: "Mercado".into(),
            counterparty_is_self: None,
            counterparty_name: None,
        },
        Classification::default(),
        NOW,
    )
    .unwrap()
}

pub fn december() -> YearMonth {
    YearMonth::of(TODAY)
}

pub fn daily_limit(today: Date) -> DailyLimit {
    let month = YearMonth::of(today);
    DailyLimit::start(DailyLimitId::for_month(month), month, today, "BRL", NOW).unwrap()
}

// ---------- cofre falso (C3) ----------

/// Cofre em memória com falhas programáveis, no lugar do cofre do sistema.
#[derive(Default)]
pub struct FakeKeychain {
    secrets: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>>,
    unavailable: std::sync::Mutex<bool>,
    fail_store: std::sync::Mutex<Option<String>>,
    read_delay: std::sync::Mutex<Option<std::time::Duration>>,
}

impl FakeKeychain {
    pub fn raw(&self, reference: &str) -> Option<Vec<u8>> {
        self.secrets.lock().unwrap().get(reference).cloned()
    }
    pub fn put(&self, reference: &str, secret: &[u8]) {
        self.secrets
            .lock()
            .unwrap()
            .insert(reference.to_owned(), secret.to_vec());
    }
    pub fn remove(&self, reference: &str) {
        self.secrets.lock().unwrap().remove(reference);
    }
    pub fn set_unavailable(&self, value: bool) {
        *self.unavailable.lock().unwrap() = value;
    }
    /// A próxima gravação nesta referência falha.
    pub fn fail_next_store(&self, reference: &str) {
        *self.fail_store.lock().unwrap() = Some(reference.to_owned());
    }
    /// Cada leitura demora: abre a janela de corrida entre duas cópias.
    pub fn slow_reads(&self, delay: std::time::Duration) {
        *self.read_delay.lock().unwrap() = Some(delay);
    }
    fn check(&self) -> Result<(), credentials::KeychainError> {
        if *self.unavailable.lock().unwrap() {
            Err(credentials::KeychainError::Unavailable)
        } else {
            Ok(())
        }
    }
}

impl credentials::Keychain for FakeKeychain {
    fn store(
        &self,
        reference: &credentials::SecretReference,
        secret: &[u8],
    ) -> Result<(), credentials::KeychainError> {
        self.check()?;
        let mut fail = self.fail_store.lock().unwrap();
        if fail.as_deref() == Some(reference.as_str()) {
            *fail = None;
            return Err(credentials::KeychainError::Unavailable);
        }
        self.put(reference.as_str(), secret);
        Ok(())
    }
    fn read(
        &self,
        reference: &credentials::SecretReference,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, credentials::KeychainError> {
        self.check()?;
        let delay = *self.read_delay.lock().unwrap();
        if let Some(delay) = delay {
            std::thread::sleep(delay);
        }
        Ok(self.raw(reference.as_str()).map(zeroize::Zeroizing::new))
    }
    fn delete(
        &self,
        reference: &credentials::SecretReference,
    ) -> Result<(), credentials::KeychainError> {
        self.check()?;
        self.remove(reference.as_str());
        Ok(())
    }
}

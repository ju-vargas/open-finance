//! Adaptadores: o banco local (SQLite criptografado com SQLCipher), o cofre
//! do sistema, o cliente do Pluggy e a chamada ao Claude Code. A interface nunca os chama direto: passa pelos serviços de
//! `app` (S1); só o código de inicialização do executável abre o banco.
#![forbid(unsafe_code)]

mod claude_code;
mod clock;
mod database;
mod key;
mod location;
mod os_keychain;
mod pluggy;
mod recovery;
mod sqlite;

pub use claude_code::ClaudeCode;
pub use clock::{ClockError, SystemClock};
pub use database::{
    DATABASE_KEY, DATABASE_KEY_PENDING, LocalDatabase, Opened, StartupError, open_app, recover_app,
};
pub use key::{DatabaseKey, KeyGenerationError};
pub use location::{
    DATA_DIR_VARIABLE, DataLocation, LocationError, data_location, data_location_in,
    keychain_service,
};
pub use os_keychain::OsKeychain;
pub use pluggy::{
    BillMatch, BillingCycleDiagnosis, BoxNameMatch, CardDiagnosis, InflowShape, InvalidBaseUrl,
    PluggyConnector, PositionDiagnosis, TimeDiagnosis, TimeShape, TransferDiagnosis,
    TransferFields,
};
pub use recovery::RecoveryCode;
pub use sqlite::{SqliteStore, StoreError};

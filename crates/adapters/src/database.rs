//! Abrir o banco pela chave do cofre do sistema, recuperar pelo código e
//! trocar a chave (K1, K2).

use std::ffi::OsString;
use std::fmt;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use app::{App, Clock};
use credentials::{Keychain, SecretReference};

use crate::key::DatabaseKey;
use crate::recovery::RecoveryCode;
use crate::sqlite::{SqliteStore, StoreError};

/// Onde a chave do banco fica no cofre.
pub const DATABASE_KEY: &str = "database/key";
/// Vaga da chave nova durante a troca: se o app cair no meio, ela abre o banco.
pub const DATABASE_KEY_PENDING: &str = "database/key-pending";

/// Erros ao abrir o banco. Nenhum carrega a chave nem o código.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupError {
    Store(StoreError),
    /// O cofre do sistema não respondeu: o app não abre sem ele.
    KeychainUnavailable,
    /// O banco existe, mas a chave não está no cofre: digite o código.
    RecoveryNeeded,
    InvalidRecoveryCode,
    /// Não há banco para recuperar.
    NoDatabase,
    /// O gerador aleatório do sistema não respondeu.
    RandomUnavailable,
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(e) => e.fmt(f),
            Self::KeychainUnavailable => f.write_str("cofre do sistema indisponível"),
            Self::RecoveryNeeded => f.write_str("digite o código de recuperação"),
            Self::InvalidRecoveryCode => f.write_str("código de recuperação inválido"),
            Self::NoDatabase => f.write_str("não há banco para recuperar"),
            Self::RandomUnavailable => f.write_str("gerador aleatório indisponível"),
        }
    }
}

impl std::error::Error for StartupError {}

impl From<StoreError> for StartupError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

impl From<crate::sqlite::Fail> for StartupError {
    fn from(_: crate::sqlite::Fail) -> Self {
        Self::Store(StoreError::Storage)
    }
}

fn reference(name: &str) -> Result<SecretReference, StartupError> {
    SecretReference::new(name).map_err(|_| StartupError::KeychainUnavailable)
}

type SharedKeychain = Arc<dyn Keychain + Send + Sync>;

fn read_key(keychain: &SharedKeychain, name: &str) -> Result<Option<DatabaseKey>, StartupError> {
    let bytes = keychain
        .read(&reference(name)?)
        .map_err(|_| StartupError::KeychainUnavailable)?;
    // Algo que não tem 32 bytes não é uma chave deste app: conta como ausente.
    Ok(bytes.and_then(|b| DatabaseKey::from_slice(&b)))
}

fn store_key(keychain: &SharedKeychain, name: &str, key: &DatabaseKey) -> Result<(), StartupError> {
    keychain
        .store(&reference(name)?, key.as_bytes())
        .map_err(|_| StartupError::KeychainUnavailable)
}

/// Melhor esforço: uma vaga pendente que sobrou é descartada na próxima abertura.
fn forget_pending(keychain: &SharedKeychain) {
    if let Ok(r) = reference(DATABASE_KEY_PENDING) {
        let _ = keychain.delete(&r);
    }
}

/// Um arquivo vazio (o app caiu logo depois de criá-lo) conta como banco novo.
fn database_exists(path: &Path) -> Result<bool, StartupError> {
    match std::fs::metadata(path) {
        Ok(meta) => Ok(meta.len() > 0),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(StartupError::Store(StoreError::Io)),
    }
}

/// Trava exclusiva em `<banco>.lock`, pega antes de ler o cofre: uma
/// segunda cópia do app recebe "banco em uso" sem tocar na chave (K4).
fn lock_instance(path: &Path) -> Result<File, StartupError> {
    let mut name = OsString::from(path.as_os_str());
    name.push(".lock");
    let lock_path = PathBuf::from(name);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let io = |_| StartupError::Store(StoreError::Io);
    let file = options.open(&lock_path).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&lock_path, std::fs::Permissions::from_mode(0o600)).map_err(io)?;
    }
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(StartupError::Store(StoreError::InUse)),
        Err(TryLockError::Error(_)) => Err(StartupError::Store(StoreError::Io)),
    }
}

/// O app aberto e o controle do banco local. Só o código de inicialização do
/// executável usa `database`, para mostrar e confirmar o código (S1, K2).
pub struct Opened<C: Clock> {
    pub app: App<C>,
    pub database: LocalDatabase,
}

pub struct LocalDatabase {
    store: Arc<SqliteStore>,
    keychain: SharedKeychain,
    key: Mutex<DatabaseKey>,
}

impl LocalDatabase {
    /// O código de recuperação, enquanto não foi confirmado. Volta a cada
    /// abertura até a confirmação, para que um app que caiu antes de
    /// mostrá-lo não deixe o banco sem código (K2).
    pub fn recovery_code(&self) -> Result<Option<RecoveryCode>, StartupError> {
        if self.store.recovery_code_acknowledged()? {
            return Ok(None);
        }
        let key = self
            .key
            .lock()
            .map_err(|_| StartupError::Store(StoreError::Storage))?;
        Ok(Some(RecoveryCode::of(&key)))
    }

    pub fn acknowledge_recovery_code(&self) -> Result<(), StartupError> {
        Ok(self.store.set_recovery_code_acknowledged(true)?)
    }

    /// Troca a chave do banco e devolve o código novo; o antigo deixa de
    /// valer. A chave nova vai primeiro para a vaga pendente do cofre, para
    /// que nenhuma queda no meio deixe o banco sem chave (K2).
    pub fn new_recovery_code(&self) -> Result<RecoveryCode, StartupError> {
        let new = DatabaseKey::generate().map_err(|_| StartupError::RandomUnavailable)?;
        store_key(&self.keychain, DATABASE_KEY_PENDING, &new)?;
        self.store.set_recovery_code_acknowledged(false)?;
        // Daqui em diante, nenhum erro apaga a vaga pendente: se o rekey
        // chegou a acontecer, ela é a única cópia da chave que abre o banco.
        // A próxima abertura resolve: a chave que abrir o banco fica.
        self.store.rekey(&new)?;
        let code = RecoveryCode::of(&new);
        let mut key = self
            .key
            .lock()
            .map_err(|_| StartupError::Store(StoreError::Storage))?;
        *key = new;
        store_key(&self.keychain, DATABASE_KEY, &key)?;
        forget_pending(&self.keychain);
        Ok(code)
    }
}

fn assemble<C: Clock>(
    store: SqliteStore,
    key: DatabaseKey,
    keychain: SharedKeychain,
    clock: C,
    instance: File,
) -> Opened<C> {
    let mut store = store;
    store.hold_instance_lock(instance);
    let store = Arc::new(store);
    let app = App::with_storage(store.clone(), keychain.clone(), clock);
    // Manutenção da abertura: um erro aqui não impede o app de abrir (C5).
    let _ = app.forget_orphan_secrets();
    Opened {
        app,
        database: LocalDatabase {
            store,
            keychain,
            key: Mutex::new(key),
        },
    }
}

/// Abre o banco em `path` com a chave do cofre, criando os dois na primeira
/// vez (K1). Só o código de inicialização do executável chama (S1).
pub fn open_app<C: Clock>(
    path: &Path,
    keychain: SharedKeychain,
    clock: C,
) -> Result<Opened<C>, StartupError> {
    let instance = lock_instance(path)?;
    let current = read_key(&keychain, DATABASE_KEY)?;
    let pending = read_key(&keychain, DATABASE_KEY_PENDING)?;

    if !database_exists(path)? {
        // A chave vai para o cofre antes de o banco existir.
        let key = match current {
            Some(key) => key,
            None => {
                let key = DatabaseKey::generate().map_err(|_| StartupError::RandomUnavailable)?;
                store_key(&keychain, DATABASE_KEY, &key)?;
                key
            }
        };
        forget_pending(&keychain);
        let store = SqliteStore::open(path, &key)?;
        return Ok(assemble(store, key, keychain, clock, instance));
    }

    if let Some(key) = current {
        match SqliteStore::open(path, &key) {
            Ok(store) => {
                forget_pending(&keychain);
                return Ok(assemble(store, key, keychain, clock, instance));
            }
            // Chave errada no cofre: tenta a pendente, senão pede o código.
            Err(StoreError::WrongKeyOrCorrupt) => {}
            Err(e) => return Err(e.into()),
        }
    }
    // A troca de chave caiu no meio: a chave pendente abre o banco e vira a atual.
    let Some(key) = pending else {
        return Err(StartupError::RecoveryNeeded);
    };
    let store = match SqliteStore::open(path, &key) {
        Ok(store) => store,
        Err(StoreError::WrongKeyOrCorrupt) => return Err(StartupError::RecoveryNeeded),
        Err(e) => return Err(e.into()),
    };
    store_key(&keychain, DATABASE_KEY, &key)?;
    forget_pending(&keychain);
    Ok(assemble(store, key, keychain, clock, instance))
}

/// Abre o banco com o código de recuperação e devolve a chave ao cofre. O
/// código só vai ao cofre depois de abrir o banco (K2).
pub fn recover_app<C: Clock>(
    path: &Path,
    code: &str,
    keychain: SharedKeychain,
    clock: C,
) -> Result<Opened<C>, StartupError> {
    let key = RecoveryCode::parse(code)?;
    let instance = lock_instance(path)?;
    if !database_exists(path)? {
        return Err(StartupError::NoDatabase);
    }
    let store = SqliteStore::open(path, &key)?;
    store_key(&keychain, DATABASE_KEY, &key)?;
    forget_pending(&keychain);
    // Quem digitou o código já o tem guardado.
    store.set_recovery_code_acknowledged(true)?;
    Ok(assemble(store, key, keychain, clock, instance))
}

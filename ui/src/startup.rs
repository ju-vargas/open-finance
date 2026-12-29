//! O que a inicialização mostra para cada resultado de `open_app` (UI5).
//! Nenhuma mensagem leva texto de erro do sistema, caminho ou segredo.

use std::path::Path;
use std::sync::Arc;

use adapters::{
    ClockError, LocalDatabase, LocationError, Opened, StartupError, StoreError, open_app,
    recover_app,
};
use app::{App, Clock};
use credentials::Keychain;
use zeroize::Zeroizing;

pub type SharedKeychain = Arc<dyn Keychain + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    AlreadyOpen,
    KeychainUnavailable,
    NoDatabase,
    NewerSchema,
    Storage,
    RandomUnavailable,
    NoDataDirectory,
    TimeZoneMissing,
}

pub fn problem_message(problem: Problem) -> &'static str {
    match problem {
        Problem::AlreadyOpen => "O app já está aberto em outra janela.",
        Problem::KeychainUnavailable => {
            "O cofre de senhas do sistema não respondeu. Destrave o cofre da sua sessão e abra o app de novo."
        }
        Problem::NoDatabase => "Não há banco de dados para recuperar nesta pasta.",
        Problem::NewerSchema => {
            "O banco foi gravado por uma versão mais nova do app. Atualize o app para abri-lo."
        }
        Problem::Storage => "Não foi possível abrir o banco de dados.",
        Problem::RandomUnavailable => {
            "O gerador de números aleatórios do sistema não respondeu. Abra o app de novo."
        }
        Problem::NoDataDirectory => "Não foi possível preparar a pasta de dados do app.",
        Problem::TimeZoneMissing => {
            "O sistema não tem o fuso horário de São Paulo, necessário para saber que dia é hoje."
        }
    }
}

impl From<LocationError> for Problem {
    fn from(_: LocationError) -> Self {
        Self::NoDataDirectory
    }
}

impl From<ClockError> for Problem {
    fn from(_: ClockError) -> Self {
        Self::TimeZoneMissing
    }
}

fn store_problem(error: StoreError) -> Problem {
    match error {
        StoreError::InUse => Problem::AlreadyOpen,
        StoreError::NewerSchema => Problem::NewerSchema,
        _ => Problem::Storage,
    }
}

fn startup_problem(error: StartupError) -> Problem {
    match error {
        StartupError::Store(e) => store_problem(e),
        StartupError::KeychainUnavailable => Problem::KeychainUnavailable,
        StartupError::NoDatabase => Problem::NoDatabase,
        StartupError::RandomUnavailable => Problem::RandomUnavailable,
        StartupError::RecoveryNeeded | StartupError::InvalidRecoveryCode => Problem::Storage,
    }
}

/// O banco aberto, antes de a interface receber só o `App`.
pub struct Ready<C: Clock> {
    app: App<C>,
    database: LocalDatabase,
}

impl<C: Clock> Ready<C> {
    fn new(opened: Opened<C>) -> Self {
        Self {
            app: opened.app,
            database: opened.database,
        }
    }

    /// O código, enquanto ela não confirmou que o guardou (K2).
    pub fn pending_code(&self) -> Result<Option<Zeroizing<String>>, Problem> {
        let code = self.database.recovery_code().map_err(startup_problem)?;
        Ok(code.map(|c| Zeroizing::new(c.as_str().to_owned())))
    }

    pub fn acknowledge_code(&self) -> Result<(), Problem> {
        self.database
            .acknowledge_recovery_code()
            .map_err(startup_problem)
    }

    pub fn into_app(self) -> App<C> {
        self.app
    }
}

pub enum Outcome<C: Clock> {
    Ready(Box<Ready<C>>),
    /// O banco existe, mas a chave não está no cofre.
    NeedsRecovery,
    Failed(Problem),
}

pub fn open<C: Clock>(path: &Path, keychain: SharedKeychain, clock: C) -> Outcome<C> {
    match open_app(path, keychain, clock) {
        Ok(opened) => Outcome::Ready(Box::new(Ready::new(opened))),
        Err(StartupError::RecoveryNeeded) => Outcome::NeedsRecovery,
        Err(e) => Outcome::Failed(startup_problem(e)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoverError {
    /// Código mal digitado ou de outro banco: pode tentar de novo.
    InvalidCode,
    Problem(Problem),
}

pub fn recover<C: Clock>(
    path: &Path,
    code: &str,
    keychain: SharedKeychain,
    clock: C,
) -> Result<Ready<C>, RecoverError> {
    match recover_app(path, code, keychain, clock) {
        Ok(opened) => Ok(Ready::new(opened)),
        Err(StartupError::InvalidRecoveryCode)
        | Err(StartupError::Store(StoreError::WrongKeyOrCorrupt)) => Err(RecoverError::InvalidCode),
        Err(e) => Err(RecoverError::Problem(startup_problem(e))),
    }
}

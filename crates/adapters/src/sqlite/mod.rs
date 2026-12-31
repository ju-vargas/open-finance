//! O banco local: um arquivo SQLite criptografado, uma conexão (P2, P3).

mod repositories;

use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, Once};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction, ffi};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::key::DatabaseKey;

/// Versão do formato das tabelas (`PRAGMA user_version`).
const SCHEMA_VERSION: i64 = 21;

/// Formato 1, congelado: um banco novo passa por todas as migrações.
const SCHEMA_V1: &str = "
CREATE TABLE transactions (
    id TEXT PRIMARY KEY,
    version INTEGER NOT NULL,
    hash TEXT NOT NULL UNIQUE,
    date TEXT NOT NULL,
    state TEXT NOT NULL
) STRICT;
CREATE INDEX transactions_by_date ON transactions (date);
CREATE TABLE cash_expenses (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE accounts (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE cards (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE investment_positions (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE daily_limits (month TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE spending_categories (name_key TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE outbox (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    context TEXT NOT NULL,
    payload TEXT NOT NULL
) STRICT;
CREATE TABLE delivery_cursors (consumer TEXT PRIMARY KEY, last_seq INTEGER NOT NULL) STRICT;
CREATE TABLE delivery_refusals (
    consumer TEXT NOT NULL,
    seq INTEGER NOT NULL,
    reason TEXT NOT NULL,
    PRIMARY KEY (consumer, seq)
) STRICT;
";

/// Formato 2: as credenciais (só a referência ao segredo, C3) e as
/// configurações do banco (código de recuperação confirmado, K2).
const MIGRATION_V2: &str = "
CREATE TABLE credentials (provider TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
";

/// Formato 3: quando cada evento entrou na fila, para a limpeza (P5). As
/// linhas que já existiam recebem uma data antiga.
const MIGRATION_V3: &str = "
ALTER TABLE outbox ADD COLUMN recorded_at TEXT NOT NULL DEFAULT '1970-01-01 00:00:00';
";

/// Formato 4: caixinhas e contas fixas do Goals (P6).
const MIGRATION_V4: &str = "
CREATE TABLE savings_boxes (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE fixed_bills (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 5: empates do reconhecimento à espera da escolha (GW5).
const MIGRATION_V5: &str = "
CREATE TABLE goal_ties (transaction_id TEXT PRIMARY KEY, state TEXT NOT NULL) STRICT;
";

/// Formato 6: chaves das sugestões de conta fixa descartadas (SG8).
const MIGRATION_V6: &str = "
CREATE TABLE dismissed_bill_suggestions (key TEXT PRIMARY KEY) STRICT;
";

/// Formato 7: o avatar (AV5). Ele não levanta eventos (AV10).
const MIGRATION_V7: &str = "
CREATE TABLE avatars (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 8: os grupos do banco do Goals (CX10).
const MIGRATION_V8: &str = "
CREATE TABLE savings_groups (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 9: o patrimônio (WL8).
const MIGRATION_V9: &str = "
CREATE TABLE wealth (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 10: o plano de aposentadoria (RP12).
const MIGRATION_V10: &str = "
CREATE TABLE retirement_plans (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 11: os pedidos à IA, ordenados pelo instante do pedido (AI12).
const MIGRATION_V11: &str = "
CREATE TABLE analysis_requests (id TEXT PRIMARY KEY, version INTEGER NOT NULL, requested_at INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Sai a credencial da API do Claude (CR2). A coluna guarda `claude-api`; o
/// evento, `ClaudeApi`.
const MIGRATION_V12: &str = "
DELETE FROM credentials WHERE provider = 'claude-api';
DELETE FROM outbox WHERE context = 'credentials'
    AND json_extract(payload, '$.CredentialConfigured.provider') = 'ClaudeApi';
";

/// Formato 13: as regras de categoria por nome (RN5).
const MIGRATION_V13: &str = "
CREATE TABLE category_rules (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 14: a nota e a categoria própria ficam no `state` das linhas, só
/// quando existem (NG4). Sem SQL: o número novo faz uma versão antiga do app
/// recusar o banco.
const MIGRATION_V14: &str = "";

/// Formato 15: os limites dos dias fechados ficam no `state` do DailyLimit
/// (CL4). Sem SQL, como o 14.
const MIGRATION_V15: &str = "";

/// Formato 16: as conversas com o Claude (CC6).
const MIGRATION_V16: &str = "
CREATE TABLE conversations (id TEXT PRIMARY KEY, version INTEGER NOT NULL, started_at INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 17: as datas da fatura ficam no `state` do cartão, só quando
/// existem (BC7). Sem SQL, como o 14.
const MIGRATION_V17: &str = "";

/// Formato 18: as faturas com vencimento ficam no `state` do cartão e do
/// DailyLimit, só quando existem (BC11). Sem SQL, como o 14.
const MIGRATION_V18: &str = "";

/// Formato 19: o teto de cada fatura (BC17). O id é o fechamento e o cartão.
const MIGRATION_V19: &str = "
CREATE TABLE bill_ceilings (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
";

/// Formato 20: o vencimento das contas fixas nos DailyLimit (PD5). Uma conta
/// que o Goals não tem mais fica como está.
const MIGRATION_V20: &str = "
UPDATE daily_limits SET state = json_set(state, '$.fixed_bills', json((
    SELECT json_group_object(b.key, json(
        CASE WHEN f.id IS NULL THEN b.value
        ELSE json_set(b.value, '$.due_day', json_extract(f.state, '$.due_day')) END
    ))
    FROM json_each(daily_limits.state, '$.fixed_bills') b
    LEFT JOIN fixed_bills f ON f.id = b.key
)))
WHERE json_extract(state, '$.fixed_bills') <> '{}';
";

/// Formato 21: a marca "não se repete" fica no `state` da transação, só quando
/// existe (OF3). Sem SQL, como o 14.
const MIGRATION_V21: &str = "";

/// Migrações, na ordem: a de índice `i` leva do formato `i` ao `i + 1`.
const MIGRATIONS: &[&str] = &[
    SCHEMA_V1,
    MIGRATION_V2,
    MIGRATION_V3,
    MIGRATION_V4,
    MIGRATION_V5,
    MIGRATION_V6,
    MIGRATION_V7,
    MIGRATION_V8,
    MIGRATION_V9,
    MIGRATION_V10,
    MIGRATION_V11,
    MIGRATION_V12,
    MIGRATION_V13,
    MIGRATION_V14,
    MIGRATION_V15,
    MIGRATION_V16,
    MIGRATION_V17,
    MIGRATION_V18,
    MIGRATION_V19,
    MIGRATION_V20,
    MIGRATION_V21,
];

const RECOVERY_CODE_ACKNOWLEDGED: &str = "recovery_code_acknowledged";
const OPEN_FINANCE_CONNECTIONS: &str = "open_finance_connections";
const BANK_UPDATED_AT: &str = "bank_updated_at";
const DEFAULT_CONTRIBUTION_DAY: &str = "default_contribution_day";

/// Erros ao abrir o banco. Sem mensagens do SQLite: elas podem conter SQL, e
/// o SQL da chave contém a chave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    /// Chave errada ou arquivo que não é um banco deste app.
    WrongKeyOrCorrupt,
    /// Outro app já está com o banco aberto.
    InUse,
    /// O banco foi gravado por uma versão mais nova do app.
    NewerSchema,
    /// A biblioteca não tem criptografia: o banco não é aberto sem ela.
    EncryptionUnavailable,
    /// Não foi possível criar ou abrir o arquivo.
    Io,
    /// Falha ao preparar as tabelas.
    Storage,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongKeyOrCorrupt => "chave errada ou banco corrompido",
            Self::InUse => "banco em uso por outro app",
            Self::NewerSchema => "banco de uma versão mais nova do app",
            Self::EncryptionUnavailable => "criptografia indisponível",
            Self::Io => "não foi possível abrir o arquivo do banco",
            Self::Storage => "falha ao preparar o banco",
        })
    }
}

impl std::error::Error for StoreError {}

/// Falha de uma operação de repositório, antes de virar o erro de cada contexto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fail {
    Duplicate,
    Conflict,
    NotFound,
    Unavailable,
}

impl From<Fail> for ingestion::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for credentials::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for goals::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for avatar::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for wealth::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for ai_advisor::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

impl From<Fail> for daily_limit::RepositoryError {
    fn from(f: Fail) -> Self {
        match f {
            Fail::Duplicate => Self::AlreadyExists,
            Fail::Conflict => Self::Conflict,
            Fail::NotFound => Self::NotFound,
            Fail::Unavailable => Self::Unavailable,
        }
    }
}

fn unavailable<E>(_: E) -> Fail {
    Fail::Unavailable
}

/// Só a violação de unicidade (UNIQUE ou chave primária) é duplicata.
fn classify(e: rusqlite::Error) -> Fail {
    match e {
        rusqlite::Error::SqliteFailure(err, _)
            if err.extended_code.get() == ffi::SQLITE_CONSTRAINT_UNIQUE
                || err.extended_code.get() == ffi::SQLITE_CONSTRAINT_PRIMARYKEY =>
        {
            Fail::Duplicate
        }
        _ => Fail::Unavailable,
    }
}

fn is_busy(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(err, _)
            if matches!(err.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

/// Onde está um Aggregate gravado, a versão lida e o estado novo dele.
struct StoredRow<'a> {
    table: &'a str,
    key_column: &'a str,
    key: &'a str,
    version: u64,
    state: &'a str,
    /// As colunas além do estado que podem mudar.
    columns: &'a [(&'a str, &'a str)],
}

/// Implementa todos os repositórios, a outbox e os cursores do despachante.
pub struct SqliteStore {
    conn: Mutex<Connection>,
    /// A trava de uma cópia só do app (K4). Depois da conexão: só sai
    /// quando o banco já fechou, e vive enquanto alguém usar o banco.
    instance: Option<std::fs::File>,
}

impl SqliteStore {
    /// Abre (ou cria) o banco criptografado em `path`.
    pub fn open(path: &Path, key: &DatabaseKey) -> Result<Self, StoreError> {
        initialize_sqlcipher();
        create_private_file(path)?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(path, flags).map_err(|_| StoreError::Io)?;

        // A chave é o primeiro comando. Nenhum erro daqui é repassado.
        conn.execute_batch(&key.pragma())
            .map_err(|_| StoreError::WrongKeyOrCorrupt)?;
        let cipher: Option<String> = conn
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .optional()
            .map_err(|_| StoreError::EncryptionUnavailable)?;
        if cipher.is_none_or(|v| v.trim().is_empty()) {
            return Err(StoreError::EncryptionUnavailable);
        }

        conn.busy_timeout(Duration::ZERO)
            .map_err(|_| StoreError::Storage)?;
        // Modo exclusivo: um segundo app recebe "banco em uso" (P2).
        conn.pragma_update(None, "locking_mode", "EXCLUSIVE")
            .map_err(|_| StoreError::Storage)?;
        if let Err(e) = conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| {
            r.get::<_, i64>(0)
        }) {
            return Err(if is_busy(&e) {
                StoreError::InUse
            } else {
                StoreError::WrongKeyOrCorrupt
            });
        }
        for (pragma, value) in [
            ("journal_mode", "WAL"),
            ("secure_delete", "ON"),
            ("trusted_schema", "OFF"),
        ] {
            conn.pragma_update(None, pragma, value).map_err(|e| {
                if is_busy(&e) {
                    StoreError::InUse
                } else {
                    StoreError::Storage
                }
            })?;
        }
        let mut conn = conn;
        migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            instance: None,
        })
    }

    /// Prende a trava de uma cópia só ao banco: ela sai junto com ele (K4).
    pub(crate) fn hold_instance_lock(&mut self, lock: std::fs::File) {
        self.instance = Some(lock);
    }

    /// O código de recuperação já foi confirmado pela usuária? (K2)
    pub(crate) fn recovery_code_acknowledged(&self) -> Result<bool, Fail> {
        Ok(self.setting(RECOVERY_CODE_ACKNOWLEDGED)?.as_deref() == Some("true"))
    }

    pub(crate) fn set_recovery_code_acknowledged(&self, acknowledged: bool) -> Result<(), Fail> {
        self.set_setting(
            RECOVERY_CODE_ACKNOWLEDGED,
            if acknowledged { "true" } else { "false" },
        )
    }

    fn setting(&self, name: &str) -> Result<Option<String>, Fail> {
        let conn = self.lock()?;
        conn.query_row("SELECT value FROM settings WHERE name = ?1", [name], |r| {
            r.get(0)
        })
        .optional()
        .map_err(unavailable)
    }

    fn set_setting(&self, name: &str, value: &str) -> Result<(), Fail> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO settings (name, value) VALUES (?1, ?2) \
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            [name, value],
        )
        .map_err(unavailable)?;
        Ok(())
    }

    /// Troca a chave do banco (`PRAGMA rekey`). Antes, esvazia o WAL no
    /// arquivo principal, para que tudo seja recifrado com a chave nova.
    pub(crate) fn rekey(&self, key: &DatabaseKey) -> Result<(), Fail> {
        let conn = self.lock()?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(unavailable)?;
        conn.execute_batch(&key.rekey_pragma())
            .map_err(unavailable)?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(unavailable)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, Fail> {
        self.conn.lock().map_err(unavailable)
    }

    /// Lê (estado em JSON, versão) de uma linha.
    fn load_row(&self, sql: &str, key: &str) -> Result<Option<(String, u64)>, Fail> {
        let conn = self.lock()?;
        let row = conn
            .query_row(sql, [key], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .optional()
            .map_err(unavailable)?;
        row.map(|(state, version)| Ok((state, u64::try_from(version).map_err(unavailable)?)))
            .transpose()
    }

    /// Lê várias linhas (estado em JSON, versão).
    fn load_rows(
        &self,
        sql: &str,
        params: impl rusqlite::Params,
    ) -> Result<Vec<(String, u64)>, Fail> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(sql).map_err(unavailable)?;
        let rows = stmt
            .query_map(params, |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(unavailable)?;
        rows.map(|row| {
            let (state, version) = row.map_err(unavailable)?;
            Ok((state, u64::try_from(version).map_err(unavailable)?))
        })
        .collect()
    }

    /// Insere a linha e os eventos numa transação só. A versão do Aggregate e
    /// a retirada dos eventos só acontecem depois do commit (P3).
    fn insert<A: Clone, E: Serialize>(
        &self,
        aggregate: &mut A,
        context: &str,
        take_events: impl FnOnce(&mut A) -> Vec<E>,
        set_version: impl FnOnce(&mut A, u64),
        insert: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<usize>,
    ) -> Result<(), Fail> {
        let mut next = aggregate.clone();
        let payloads = serialize_events(&take_events(&mut next))?;
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(unavailable)?;
        insert(&tx).map_err(classify)?;
        append_events(&tx, context, &payloads)?;
        tx.commit().map_err(unavailable)?;
        set_version(&mut next, 1);
        *aggregate = next;
        Ok(())
    }

    /// Grava o novo estado se a versão no banco ainda é a de `row`
    /// (concorrência otimista), com os eventos na mesma transação.
    fn update<A: Clone, E: Serialize>(
        &self,
        aggregate: &mut A,
        context: &str,
        take_events: impl FnOnce(&mut A) -> Vec<E>,
        set_version: impl FnOnce(&mut A, u64),
        row: &StoredRow<'_>,
    ) -> Result<(), Fail> {
        let StoredRow {
            table,
            key_column,
            key,
            version,
            state,
            columns,
        } = *row;
        let mut next = aggregate.clone();
        let payloads = serialize_events(&take_events(&mut next))?;
        let read = i64::try_from(version).map_err(unavailable)?;
        let new_version = version.checked_add(1).ok_or(Fail::Unavailable)?;
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(unavailable)?;
        let changed = tx
            .execute(
                &format!(
                    "UPDATE {table} SET version = version + 1, state = ?1 \
                     WHERE {key_column} = ?2 AND version = ?3"
                ),
                rusqlite::params![state, key, read],
            )
            .map_err(classify)?;
        if changed == 0 {
            let exists = tx
                .query_row(
                    &format!("SELECT 1 FROM {table} WHERE {key_column} = ?1"),
                    [key],
                    |_| Ok(()),
                )
                .optional()
                .map_err(unavailable)?
                .is_some();
            return Err(if exists {
                Fail::Conflict
            } else {
                Fail::NotFound
            });
        }
        for (column, value) in columns {
            tx.execute(
                &format!("UPDATE {table} SET {column} = ?1 WHERE {key_column} = ?2"),
                rusqlite::params![value, key],
            )
            .map_err(classify)?;
        }
        append_events(&tx, context, &payloads)?;
        tx.commit().map_err(unavailable)?;
        set_version(&mut next, new_version);
        *aggregate = next;
        Ok(())
    }
}

fn serialize_events<E: Serialize>(events: &[E]) -> Result<Vec<String>, Fail> {
    events
        .iter()
        .map(|e| serde_json::to_string(e).map_err(unavailable))
        .collect()
}

fn append_events(tx: &Transaction<'_>, context: &str, payloads: &[String]) -> Result<(), Fail> {
    for payload in payloads {
        tx.execute(
            "INSERT INTO outbox (context, payload, recorded_at) VALUES (?1, ?2, CURRENT_TIMESTAMP)",
            [context, payload],
        )
        .map_err(unavailable)?;
    }
    Ok(())
}

fn to_json<T: Serialize>(value: &T) -> Result<String, Fail> {
    serde_json::to_string(value).map_err(unavailable)
}

/// Prepara as tabelas numa transação de escrita, que também prende o banco
/// no modo exclusivo.
fn migrate(conn: &mut Connection) -> Result<(), StoreError> {
    let busy_or = |fallback: StoreError| {
        move |e: rusqlite::Error| {
            if is_busy(&e) {
                StoreError::InUse
            } else {
                fallback
            }
        }
    };
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(busy_or(StoreError::Storage))?;
    let version: i64 = tx
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(busy_or(StoreError::Storage))?;
    if version > SCHEMA_VERSION {
        return Err(StoreError::NewerSchema);
    }
    if version < SCHEMA_VERSION {
        let from = usize::try_from(version).map_err(|_| StoreError::Storage)?;
        for migration in MIGRATIONS.iter().skip(from) {
            tx.execute_batch(migration)
                .map_err(busy_or(StoreError::Storage))?;
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(busy_or(StoreError::Storage))?;
    }
    tx.commit().map_err(busy_or(StoreError::Storage))
}

/// O SQLCipher se inicializa na primeira conexão do processo. Uma conexão
/// aberta ao mesmo tempo em outra thread pode chegar ao `PRAGMA key` antes
/// do fim dessa inicialização e recebê-lo recusado ("sqlcipher not
/// initialized"), o que vira `WrongKeyOrCorrupt`. A primeira conexão é
/// aberta aqui, uma vez, e as outras aberturas esperam por ela. Uma falha
/// aqui não é repassada: a abertura de verdade a encontra e a informa.
fn initialize_sqlcipher() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if let Ok(conn) = Connection::open_in_memory() {
            let _ = conn.query_row("PRAGMA cipher_version", [], |r| {
                r.get::<_, Option<String>>(0)
            });
        }
    });
}

/// Cria o arquivo só com permissão para a usuária (0600) antes de o SQLite
/// abri-lo, e aperta a permissão de um arquivo que já existia.
fn create_private_file(path: &Path) -> Result<(), StoreError> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(StoreError::Io),
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|_| StoreError::Io)?;
    }
    Ok(())
}

impl app::GoalsSettings for SqliteStore {
    fn default_contribution_day(&self) -> Result<u8, app::SettingsError> {
        let Some(raw) = self
            .setting(DEFAULT_CONTRIBUTION_DAY)
            .map_err(|_| app::SettingsError)?
        else {
            return Ok(app::DEFAULT_CONTRIBUTION_DAY);
        };
        let day: u8 = raw.parse().map_err(|_| app::SettingsError)?;
        if (1..=31).contains(&day) {
            Ok(day)
        } else {
            Err(app::SettingsError)
        }
    }

    fn set_default_contribution_day(&self, day: u8) -> Result<(), app::SettingsError> {
        if !(1..=31).contains(&day) {
            return Err(app::SettingsError);
        }
        self.set_setting(DEFAULT_CONTRIBUTION_DAY, &day.to_string())
            .map_err(|_| app::SettingsError)
    }
}

/// Ids das conexões do Meu Pluggy (PL1): uma lista JSON na tabela `settings`.
/// Na leitura, cada id passa de novo pela validação: um arquivo alterado à
/// mão não vira um caminho na URL.
impl app::ConnectionSettings for SqliteStore {
    fn open_finance_connections(&self) -> Result<Vec<app::ConnectionId>, app::SettingsError> {
        let Some(json) = self
            .setting(OPEN_FINANCE_CONNECTIONS)
            .map_err(|_| app::SettingsError)?
        else {
            return Ok(Vec::new());
        };
        let raw: Vec<String> = serde_json::from_str(&json).map_err(|_| app::SettingsError)?;
        if raw.len() > app::MAX_CONNECTIONS {
            return Err(app::SettingsError);
        }
        raw.iter()
            .map(|id| app::ConnectionId::new(id).map_err(|_| app::SettingsError))
            .collect()
    }

    fn set_open_finance_connections(
        &self,
        ids: &[app::ConnectionId],
    ) -> Result<(), app::SettingsError> {
        let raw: Vec<&str> = ids.iter().map(app::ConnectionId::as_str).collect();
        let json = serde_json::to_string(&raw).map_err(|_| app::SettingsError)?;
        self.set_setting(OPEN_FINANCE_CONNECTIONS, &json)
            .map_err(|_| app::SettingsError)
    }

    fn bank_updated_at(&self) -> Result<Option<OffsetDateTime>, app::SettingsError> {
        self.setting(BANK_UPDATED_AT)
            .map_err(|_| app::SettingsError)?
            .map(|text| OffsetDateTime::parse(&text, &Rfc3339).map_err(|_| app::SettingsError))
            .transpose()
    }

    fn set_bank_updated_at(&self, at: OffsetDateTime) -> Result<(), app::SettingsError> {
        let text = at.format(&Rfc3339).map_err(|_| app::SettingsError)?;
        self.set_setting(BANK_UPDATED_AT, &text)
            .map_err(|_| app::SettingsError)
    }
}

//! O que é próprio do banco local: unicidade simultânea, reabertura,
//! criptografia, permissões, versão do formato e banco em uso (P2, P3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use adapters::{SqliteStore, StoreError};
use app::{App, Clock, Consumer, DeliveryStore, EventLog, Refusal, RefusalReason};
use common::*;
use credentials::{Credential, CredentialId, CredentialProvider, CredentialRepository};
use daily_limit::{
    DailyLimitRepository, SpendingCategory, SpendingCategoryId, SpendingCategoryRepository,
};
use ingestion::{
    AccountKind, CashExpense, CashExpenseId, CashExpenseRepository, NewCashExpense,
    OpenFinanceSource, RepositoryError, SourceAccount, SourceError, SourceSnapshot,
    SourceTransaction, TransactionRepository,
};
use rust_decimal_macros::dec;
use time::{Date, OffsetDateTime};

/// Duas chamadas ao mesmo tempo: exatamente uma tem sucesso, a outra é duplicata.
fn exactly_one_ok<T, E: PartialEq + Copy + std::fmt::Debug>(results: [Result<T, E>; 2], dup: E) {
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.into_iter().any(|r| r.err() == Some(dup)));
}

#[test]
fn mesmo_hash_com_duas_chamadas_simultaneas() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            TransactionRepository::add(&store, &mut transaction("a", TODAY, dec!(-10), "PADARIA"))
        });
        let b = s.spawn(|| {
            TransactionRepository::add(&store, &mut transaction("b", TODAY, dec!(-10), "PADARIA"))
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    exactly_one_ok(results, RepositoryError::AlreadyExists);
}

#[test]
fn mesmo_gasto_em_dinheiro_com_duas_chamadas_simultaneas() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let cash = || {
        let new = NewCashExpense {
            cash_expense_id: CashExpenseId::new("c1").unwrap(),
            date: TODAY,
            amount: ing_brl(dec!(30)),
            description: "Feira".into(),
            category: "Mercado".into(),
        };
        CashExpense::record(new, TODAY, NOW).unwrap()
    };
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| CashExpenseRepository::add(&store, &mut cash()));
        let b = s.spawn(|| CashExpenseRepository::add(&store, &mut cash()));
        [a.join().unwrap(), b.join().unwrap()]
    });
    exactly_one_ok(results, RepositoryError::AlreadyExists);
}

#[test]
fn um_daily_limit_por_mes_com_duas_chamadas_simultaneas() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| DailyLimitRepository::add(&store, &mut daily_limit(TODAY)));
        let b = s.spawn(|| DailyLimitRepository::add(&store, &mut daily_limit(TODAY)));
        [a.join().unwrap(), b.join().unwrap()]
    });
    exactly_one_ok(results, daily_limit::RepositoryError::AlreadyExists);
}

#[test]
fn uma_categoria_por_nome_com_duas_chamadas_simultaneas() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let category = |name: &str| {
        SpendingCategory::new(
            SpendingCategoryId::new(&name.to_lowercase()).unwrap(),
            name,
            "BRL",
        )
        .unwrap()
    };
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| SpendingCategoryRepository::add(&store, &mut category("Mercado")));
        let b = s.spawn(|| SpendingCategoryRepository::add(&store, &mut category("MERCADO")));
        [a.join().unwrap(), b.join().unwrap()]
    });
    exactly_one_ok(results, daily_limit::RepositoryError::AlreadyExists);
}

#[test]
fn reabrir_devolve_tudo_igual() {
    let (_dir, path) = temp_db();
    let tx = {
        let store = open(&path);
        let mut tx = transaction("t1", TODAY, dec!(-10), "PADARIA");
        TransactionRepository::add(&store, &mut tx).unwrap();
        let mut dl = daily_limit(TODAY);
        DailyLimitRepository::add(&store, &mut dl).unwrap();
        tx
    };
    let store = open(&path);
    let stored = store
        .transaction_by_id(tx.transaction_id())
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot(), tx.snapshot());
    assert_eq!(stored.version(), 1);
    assert!(store.by_month(december()).unwrap().is_some());
    assert_eq!(store.read_after(0, 100).unwrap().len(), 1);
}

#[test]
fn cursores_e_recusas_sobrevivem_a_reabertura() {
    let (_dir, path) = temp_db();
    let refusal = Refusal {
        consumer: Consumer::DailyLimit,
        sequence: 3,
        reason: RefusalReason::DailyLimit(daily_limit::DailyLimitError::CurrencyMismatch),
    };
    {
        let store = open(&path);
        store.advance(Consumer::SpendingCategory, 7).unwrap();
        store.record_refusal(&refusal).unwrap();
        store.record_refusal(&refusal).unwrap();
    }
    let store = open(&path);
    assert_eq!(store.cursor(Consumer::SpendingCategory).unwrap(), 7);
    assert_eq!(store.cursor(Consumer::DailyLimit).unwrap(), 0);
    assert_eq!(store.refusals().unwrap(), vec![refusal]);
}

#[test]
fn arquivo_e_criptografado() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        TransactionRepository::add(
            &store,
            &mut transaction("t1", TODAY, dec!(-10), "PADARIA SECRETA"),
        )
        .unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes.starts_with(b"SQLite format 3\0"),
        "cabeçalho de SQLite sem criptografia"
    );
    let needle = b"PADARIA SECRETA";
    assert!(
        !bytes.windows(needle.len()).any(|w| w == needle),
        "texto legível no arquivo"
    );
}

#[test]
fn chave_errada_nao_abre_e_nao_vaza() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    let err = SqliteStore::open(&path, &other_key()).err().unwrap();
    assert_eq!(err, StoreError::WrongKeyOrCorrupt);
    let shown = format!("{err:?} {err}");
    assert!(
        !shown.contains("0909"),
        "a chave não aparece no erro: {shown}"
    );
}

#[cfg(unix)]
#[test]
fn arquivo_so_a_usuaria_le() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, path) = temp_db();
    let store = open(&path);
    TransactionRepository::add(&store, &mut transaction("t1", TODAY, dec!(-10), "PADARIA"))
        .unwrap();
    let dir = path.parent().unwrap();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let mode = entry.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{:?}", entry.file_name());
    }
}

#[test]
fn segundo_app_no_mesmo_banco_recebe_banco_em_uso() {
    let (_dir, path) = temp_db();
    let first = open(&path);
    assert_eq!(
        SqliteStore::open(&path, &key()).err(),
        Some(StoreError::InUse)
    );
    drop(first);
    assert!(SqliteStore::open(&path, &key()).is_ok());
}

#[test]
fn banco_de_versao_mais_nova_e_recusado() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch("PRAGMA user_version = 99;").unwrap();
    }
    assert_eq!(
        SqliteStore::open(&path, &key()).err(),
        Some(StoreError::NewerSchema)
    );
}

#[test]
fn falha_ao_gravar_nao_deixa_evento_solto() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut tx = transaction("t1", TODAY, dec!(-10), "PADARIA");
    TransactionRepository::add(&store, &mut tx).unwrap();
    let mut dup = transaction("t2", TODAY, dec!(-10), "PADARIA");
    assert!(TransactionRepository::add(&store, &mut dup).is_err());
    assert_eq!(store.read_after(0, 100).unwrap().len(), 1);
}

// ---------- ponta a ponta ----------

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn app_on(path: &std::path::Path) -> App<FixedClock> {
    App::with_storage(
        Arc::new(open(path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    )
}

struct OneSync;

impl OpenFinanceSource for OneSync {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(SourceSnapshot {
            accounts: vec![SourceAccount {
                id: "a".into(),
                name: "Conta".into(),
                kind: AccountKind::Checking,
                balance: dec!(2900),
                currency: "BRL".into(),
            }],
            cards: vec![],
            transactions: vec![SourceTransaction {
                id: "p".into(),
                account_id: Some("a".into()),
                card_id: None,
                date: TODAY,
                amount: dec!(-100),
                currency: "BRL".into(),
                description: "PADARIA".into(),
                category: Some("Mercado".into()),
                counterparty_is_self: None,
                counterparty_name: None,
            }],
            positions: Some(vec![]),
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
        })
    }
}

#[test]
fn sincronizar_fechar_e_reabrir_mostra_o_mesmo_limite() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.sync_open_finance(&OneSync).unwrap();
        let view = app.today_limit().unwrap();
        assert_eq!(view.limit, "200.00");
        assert_eq!(view.spent, "100.00");
    }
    let app: App<FixedClock> = app_on(&path);
    assert_eq!(app.dispatch().delivered, 0, "nada é entregue de novo");
    let view = app.today_limit().unwrap();
    assert_eq!(view.limit, "200.00");
    assert_eq!(view.spent, "100.00");

    // Sincronizar de novo não duplica nada.
    let summary = app.sync_open_finance(&OneSync).unwrap();
    assert_eq!(summary.imported, 0);
    assert_eq!(app.today_limit().unwrap().spent, "100.00");
}

#[test]
fn store_compartilhado_entre_threads() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    std::thread::scope(|s| {
        for i in 0..4 {
            let store = store.clone();
            s.spawn(move || {
                let mut tx = transaction(&format!("t{i}"), TODAY, dec!(-1), &format!("COMPRA {i}"));
                TransactionRepository::add(&*store, &mut tx).unwrap();
            });
        }
    });
    assert_eq!(store.read_after(0, 100).unwrap().len(), 4);
}

#[test]
fn segundo_app_num_banco_que_ja_existia_recebe_banco_em_uso() {
    let (_dir, path) = temp_db();
    drop(open(&path)); // o arquivo já existe e já tem as tabelas
    let first = open(&path);
    assert_eq!(
        SqliteStore::open(&path, &key()).err(),
        Some(StoreError::InUse)
    );
    drop(first);
    assert!(SqliteStore::open(&path, &key()).is_ok());
}

// ---------- credenciais (formato 2) ----------

#[test]
fn uma_credencial_por_provedor_com_duas_chamadas_simultaneas() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let results = std::thread::scope(|s| {
        let configure = |id: &'static str| {
            let store = &store;
            s.spawn(move || {
                CredentialRepository::add(
                    store,
                    &mut Credential::configure(
                        CredentialId::new(id).unwrap(),
                        CredentialProvider::OpenFinance,
                        NOW,
                    ),
                )
            })
        };
        let a = configure("a");
        let b = configure("b");
        [a.join().unwrap(), b.join().unwrap()]
    });
    exactly_one_ok(results, credentials::RepositoryError::AlreadyExists);
}

#[test]
fn configurar_a_credencial_ao_mesmo_tempo_substitui_sem_erro() {
    let (_dir, path) = temp_db();
    let app = Arc::new(app_on(&path));
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| app.configure_open_finance("a", "1"));
        let b = s.spawn(|| app.configure_open_finance("b", "2"));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert!(results.iter().all(Result::is_ok));
    assert!(
        app.credential_status(CredentialProvider::OpenFinance)
            .unwrap()
            .configured
    );
}

#[test]
fn versao_da_credencial_protege_contra_gravacao_concorrente() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut c = Credential::configure(
        CredentialId::new("c").unwrap(),
        CredentialProvider::OpenFinance,
        NOW,
    );
    CredentialRepository::add(&store, &mut c).unwrap();
    let mut first = store
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    let mut second = store
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .unwrap();
    first.reconfigure(NOW);
    CredentialRepository::save(&store, &mut first).unwrap();
    second.reconfigure(NOW);
    assert_eq!(
        CredentialRepository::save(&store, &mut second).err(),
        Some(credentials::RepositoryError::Conflict)
    );
    store.remove(CredentialProvider::OpenFinance).unwrap();
    assert!(
        store
            .by_provider(CredentialProvider::OpenFinance)
            .unwrap()
            .is_none()
    );
}

#[test]
fn credencial_continua_depois_de_reabrir_e_o_segredo_nao_vai_ao_banco() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    {
        let app = App::with_storage(Arc::new(open(&path)), keychain.clone(), FixedClock);
        app.configure_open_finance("CLIENTEXYZ", "SEGREDOXYZ")
            .unwrap();
    }
    assert!(keychain.raw("credential/open-finance").is_some());
    let app = App::with_storage(Arc::new(open(&path)), keychain, FixedClock);
    assert!(
        app.credential_status(CredentialProvider::OpenFinance)
            .unwrap()
            .configured
    );
    drop(app);

    // Nenhuma célula de nenhuma tabela contém o segredo.
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut cells = 0;
    for table in tables {
        let mut stmt = conn.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = stmt.column_count();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for i in 0..columns {
                let text = match row.get_ref(i).unwrap() {
                    rusqlite::types::ValueRef::Text(t) | rusqlite::types::ValueRef::Blob(t) => {
                        String::from_utf8_lossy(t).into_owned()
                    }
                    other => format!("{other:?}"),
                };
                cells += 1;
                assert!(!text.contains("SEGREDOXYZ") && !text.contains("CLIENTEXYZ"));
            }
        }
    }
    assert!(cells > 0, "a credencial foi registrada no banco");
}

/// As tabelas do formato 1, congeladas como estavam nos bancos gravados.
const SCHEMA_V1: &str = "
CREATE TABLE transactions (id TEXT PRIMARY KEY, version INTEGER NOT NULL, hash TEXT NOT NULL UNIQUE, date TEXT NOT NULL, state TEXT NOT NULL) STRICT;
CREATE INDEX transactions_by_date ON transactions (date);
CREATE TABLE cash_expenses (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE accounts (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE cards (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE investment_positions (id TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE daily_limits (month TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE spending_categories (name_key TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
CREATE TABLE outbox (seq INTEGER PRIMARY KEY AUTOINCREMENT, context TEXT NOT NULL, payload TEXT NOT NULL) STRICT;
CREATE TABLE delivery_cursors (consumer TEXT PRIMARY KEY, last_seq INTEGER NOT NULL) STRICT;
CREATE TABLE delivery_refusals (consumer TEXT NOT NULL, seq INTEGER NOT NULL, reason TEXT NOT NULL, PRIMARY KEY (consumer, seq)) STRICT;
";

#[test]
fn banco_do_formato_1_migra_para_o_atual_sem_perder_dados() {
    let (_dir, path) = temp_db();
    let dl = daily_limit(TODAY);
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch(SCHEMA_V1).unwrap();
        conn.execute(
            "INSERT INTO daily_limits (month, version, state) VALUES (?1, 3, ?2)",
            [
                String::from(december()),
                serde_json::to_string(&dl.snapshot()).unwrap(),
            ],
        )
        .unwrap();
        conn.execute_batch("PRAGMA user_version = 1;").unwrap();
    }
    let store = open(&path);
    let restored = store.by_month(december()).unwrap().unwrap();
    assert_eq!(restored.snapshot(), dl.snapshot());
    assert_eq!(restored.version(), 3);
    let mut c = Credential::configure(
        CredentialId::new("c").unwrap(),
        CredentialProvider::OpenFinance,
        NOW,
    );
    CredentialRepository::add(&store, &mut c).unwrap();
    drop(store);

    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

// ---------- limpeza da fila (P5) ----------

fn outbox_rows(path: &std::path::Path, context: &str) -> i64 {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn.query_row(
        "SELECT count(*) FROM outbox WHERE context = ?1",
        [context],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn eventos_entregues_a_todos_saem_da_fila() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.sync_open_finance(&OneSync).unwrap();
        assert!(app.refusals().is_empty());
    }
    assert_eq!(outbox_rows(&path, "ingestion"), 0);

    // Reabrir não reentrega nada, e um evento novo vem depois do último.
    let store = Arc::new(open(&path));
    let before = store.cursor(Consumer::DailyLimit).unwrap();
    assert!(before > 0);
    let mut tx = transaction("t-novo", TODAY, dec!(-5), "BANCA");
    TransactionRepository::add(&*store, &mut tx).unwrap();
    let events = store.read_after(before, 10).unwrap();
    assert_eq!(events.len(), 1);
    assert!(events[0].0 > before);
    let app = App::with_storage(store, Arc::new(FakeKeychain::default()), FixedClock);
    assert_eq!(
        app.dispatch().delivered,
        5,
        "um evento, quatro consumidores, e o ExpenseDeducted chega ao Avatar"
    );
}

#[test]
fn evento_que_falta_entregar_a_alguem_fica_na_fila() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    for (i, day) in [TODAY, TODAY].into_iter().enumerate() {
        let mut tx = transaction(&format!("t{i}"), day, dec!(-1), &format!("LOJA {i}"));
        TransactionRepository::add(&store, &mut tx).unwrap();
    }
    store.advance(Consumer::DailyLimit, 2).unwrap();
    store.advance(Consumer::Goals, 2).unwrap();
    store.advance(Consumer::Wealth, 2).unwrap();
    DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    assert_eq!(
        store.read_after(0, 10).unwrap().len(),
        2,
        "o outro consumidor não recebeu"
    );
    store.advance(Consumer::SpendingCategory, 1).unwrap();
    DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    let left = store.read_after(0, 10).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, 2);
}

#[test]
fn eventos_sem_consumidor_saem_depois_de_30_dias() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(&path);
        app.sync_open_finance(&OneSync).unwrap();
        app.configure_open_finance("id", "segredo").unwrap();
    }
    // Os do Daily Limit já foram entregues ao Avatar e saíram (AV4).
    assert_eq!(outbox_rows(&path, "daily_limit"), 0);
    assert_eq!(outbox_rows(&path, "credentials"), 1);
    let real_now = OffsetDateTime::now_utc();
    {
        let store = open(&path);
        DeliveryStore::prune(&store, real_now + time::Duration::days(29)).unwrap();
    }
    assert_eq!(outbox_rows(&path, "credentials"), 1);
    {
        let store = open(&path);
        DeliveryStore::prune(&store, real_now + time::Duration::days(31)).unwrap();
    }
    assert_eq!(outbox_rows(&path, "credentials"), 0);
    assert_eq!(outbox_rows(&path, "spending_category"), 0);
}

#[test]
fn eventos_antigos_do_formato_2_sem_consumidor_saem_na_primeira_limpeza() {
    let (_dir, path) = temp_db();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch(SCHEMA_V1).unwrap();
        conn.execute_batch(
            "CREATE TABLE credentials (provider TEXT PRIMARY KEY, version INTEGER NOT NULL, state TEXT NOT NULL) STRICT;
             CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
             INSERT INTO outbox (context, payload) VALUES ('spending_category', '{}');
             PRAGMA user_version = 2;",
        )
        .unwrap();
    }
    {
        let store = open(&path);
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "spending_category"), 0);
}

// ---------- conexões do Meu Pluggy (PL1) ----------

const ITEM_A: &str = "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10";
const ITEM_B: &str = "7c2e4b91-1d3a-4f5e-8b6c-9e0a1b2c3d4e";

#[test]
fn conexoes_sobrevivem_a_reabertura() {
    use app::{ConnectionId, ConnectionSettings};
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        assert!(store.open_finance_connections().unwrap().is_empty());
        let ids = [
            ConnectionId::new(ITEM_A).unwrap(),
            ConnectionId::new(ITEM_B).unwrap(),
        ];
        store.set_open_finance_connections(&ids).unwrap();
    }
    let store = open(&path);
    let ids = store.open_finance_connections().unwrap();
    let ids: Vec<&str> = ids.iter().map(ConnectionId::as_str).collect();
    assert_eq!(ids, vec![ITEM_A, ITEM_B]);
    store.set_open_finance_connections(&[]).unwrap();
    assert!(store.open_finance_connections().unwrap().is_empty());
}

#[test]
fn conexao_alterada_no_arquivo_e_recusada_na_leitura() {
    use app::ConnectionSettings;
    let (_dir, path) = temp_db();
    drop(open(&path));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute(
            "INSERT INTO settings (name, value) VALUES ('open_finance_connections', ?1)",
            [r#"["../items/x"]"#],
        )
        .unwrap();
    }
    let store = open(&path);
    assert!(store.open_finance_connections().is_err());
}

/// A TED de salário, com ou sem o nome de quem pagou (CP2).
struct Ted(Option<&'static str>);

impl OpenFinanceSource for Ted {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        let mut snapshot = OneSync.fetch()?;
        snapshot.transactions = vec![SourceTransaction {
            id: "ted".into(),
            account_id: Some("a".into()),
            card_id: None,
            date: TODAY,
            amount: dec!(5000),
            currency: "BRL".into(),
            description: "TED RECEBIDA".into(),
            category: Some("Renda".into()),
            counterparty_is_self: None,
            counterparty_name: self.0.map(str::to_owned),
        }];
        Ok(snapshot)
    }
}

#[test]
fn o_nome_completado_depois_reconhece_a_receita_e_sobrevive_a_reabertura_cp2() {
    let (_dir, path) = temp_db();
    let received = |app: &App<FixedClock>| app.expected_incomes().unwrap()[0].received;
    {
        let app = app_on(&path);
        app.sync_open_finance(&Ted(None)).unwrap();
        app.register_expected_income("salario", "Salário", dec!(9000), 1, Some("acme"))
            .unwrap();
        assert!(!received(&app));
    }
    {
        let app = app_on(&path);
        let summary = app.sync_open_finance(&Ted(Some("ACME LTDA"))).unwrap();
        assert_eq!(summary.imported, 0);
        assert!(received(&app));
    }
    let app = app_on(&path);
    assert_eq!(app.dispatch().delivered, 0, "nada é entregue de novo");
    assert!(received(&app));
    drop(app);
    let store = open(&path);
    let tx = store
        .transaction_by_id(&ingestion::TransactionId::new("ted").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(
        tx.counterparty_name().map(|n| n.as_str()),
        Some("ACME LTDA")
    );
}

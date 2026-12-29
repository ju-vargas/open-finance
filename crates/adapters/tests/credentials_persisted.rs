//! O formato 12 apaga a credencial da API do Claude que estava guardada (CR2).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use credentials::{CredentialProvider, CredentialRepository};

fn sql(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

// Linhas e eventos exatamente como o formato 11 os gravava.
const OPEN_FINANCE_ROW: &str = r#"{"credential_id":"c-of","provider":"OpenFinance","secret_reference":"credential/open-finance","configured_at":"2026-12-22 12:00:00.0 +00:00:00"}"#;
const CLAUDE_ROW: &str = r#"{"credential_id":"c-cl","provider":"ClaudeApi","secret_reference":"credential/claude-api","configured_at":"2026-12-22 12:00:00.0 +00:00:00"}"#;
const OPEN_FINANCE_EVENT: &str = r#"{"CredentialConfigured":{"credential_id":"c-of","occurred_on":"2026-12-22 12:00:00.0 +00:00:00","provider":"OpenFinance"}}"#;
const CLAUDE_EVENT: &str = r#"{"CredentialConfigured":{"credential_id":"c-cl","occurred_on":"2026-12-22 12:00:00.0 +00:00:00","provider":"ClaudeApi"}}"#;
// Outro contexto que por acaso cita o mesmo texto: não é credencial e fica.
const OTHER_CONTEXT_EVENT: &str = r#"{"CredentialConfigured":{"provider":"ClaudeApi"}}"#;

/// Um banco no formato 11 com as duas credenciais e os eventos delas.
fn version_11_with_both(path: &std::path::Path) {
    drop(open(path));
    let conn = sql(path);
    conn.execute_batch("DELETE FROM credentials; DELETE FROM outbox; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 11;")
        .unwrap();
    for (provider, state) in [
        ("open-finance", OPEN_FINANCE_ROW),
        ("claude-api", CLAUDE_ROW),
    ] {
        conn.execute(
            "INSERT INTO credentials (provider, version, state) VALUES (?1, 3, ?2)",
            [provider, state],
        )
        .unwrap();
    }
    for (context, payload) in [
        ("credentials", OPEN_FINANCE_EVENT),
        ("credentials", CLAUDE_EVENT),
        ("other", OTHER_CONTEXT_EVENT),
    ] {
        conn.execute(
            "INSERT INTO outbox (context, payload) VALUES (?1, ?2)",
            [context, payload],
        )
        .unwrap();
    }
}

fn credential_rows(path: &std::path::Path) -> Vec<String> {
    let conn = sql(path);
    let mut stmt = conn
        .prepare("SELECT provider FROM credentials ORDER BY provider")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn outbox_payloads(path: &std::path::Path) -> Vec<String> {
    let conn = sql(path);
    let mut stmt = conn
        .prepare("SELECT payload FROM outbox ORDER BY seq")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn version_12_drops_only_the_claude_credential_and_its_event() {
    let (_dir, path) = temp_db();
    version_11_with_both(&path);

    let store = open(&path);
    let open_finance = store
        .by_provider(CredentialProvider::OpenFinance)
        .unwrap()
        .expect("a credencial do Open Finance continua");
    assert_eq!(open_finance.version(), 3);
    drop(store);

    assert_eq!(credential_rows(&path), ["open-finance"]);
    assert_eq!(
        outbox_payloads(&path),
        [OPEN_FINANCE_EVENT, OTHER_CONTEXT_EVENT]
    );
    let version: i64 = sql(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn version_12_on_a_database_without_the_claude_credential_changes_nothing() {
    let (_dir, path) = temp_db();
    version_11_with_both(&path);
    sql(&path)
        .execute_batch(
            "DELETE FROM credentials WHERE provider = 'claude-api';
             DELETE FROM outbox WHERE payload LIKE '%ClaudeApi%' AND context = 'credentials';",
        )
        .unwrap();
    drop(open(&path));
    assert_eq!(credential_rows(&path), ["open-finance"]);
    assert_eq!(
        outbox_payloads(&path),
        [OPEN_FINANCE_EVENT, OTHER_CONTEXT_EVENT]
    );
}

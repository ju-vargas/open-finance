//! O formato gravado com o nome da contraparte (CP5): o JSON exato da linha
//! da transação e dos dois eventos. As linhas e eventos sem nome continuam no
//! formato 1 (`format_v1.rs`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use ingestion::{
    AccountId, CounterpartyName, IngestionEvent, Transaction, TransactionId, TransactionSnapshot,
    TransactionSource,
};
use rust_decimal_macros::dec;
use time::macros::{date, datetime};

const NOW: time::OffsetDateTime = datetime!(2026-12-17 13:00 UTC);

const TRANSACTION: &str = r#"{"transaction_id":"ted","source":{"Account":"c"},"date":"2026-12-02","amount":{"amount":"5000","currency":"BRL"},"description":"TED RECEBIDA","category":"Renda","is_internal_transfer":false,"is_cash_withdrawal":false,"counterparty_is_self":null,"counterparty_name":"ACME LTDA"}"#;
const IMPORTED: &str = r#"{"TransactionImported":{"transaction_id":"ted","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","date":"2026-12-02","amount":{"amount":"5000","currency":"BRL"},"description":"TED RECEBIDA","category":"Renda","is_internal_transfer":false,"is_cash_withdrawal":false,"counterparty_name":"ACME LTDA"}}"#;
const IDENTIFIED: &str = r#"{"CounterpartyIdentified":{"transaction_id":"ted","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","date":"2026-12-02","amount":{"amount":"5000","currency":"BRL"},"description":"TED RECEBIDA","category":"Renda","counterparty_name":"ACME LTDA","is_internal_transfer":false,"is_cash_withdrawal":false}}"#;

fn money() -> ingestion::Money {
    ingestion::Money::new(dec!(5000), "BRL").unwrap()
}

fn name() -> CounterpartyName {
    CounterpartyName::new("ACME LTDA").unwrap()
}

fn snapshot() -> TransactionSnapshot {
    TransactionSnapshot {
        transaction_id: TransactionId::new("ted").unwrap(),
        source: TransactionSource::Account(AccountId::new("c").unwrap()),
        date: date!(2026 - 12 - 02),
        amount: money(),
        description: "TED RECEBIDA".into(),
        category: "Renda".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_is_self: None,
        counterparty_name: Some(name()),
        note: None,
        has_own_category: false,
        is_one_off: false,
    }
}

fn imported() -> IngestionEvent {
    IngestionEvent::TransactionImported {
        transaction_id: TransactionId::new("ted").unwrap(),
        occurred_on: NOW,
        date: date!(2026 - 12 - 02),
        amount: money(),
        description: "TED RECEBIDA".into(),
        category: "Renda".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: Some(name()),
        card_id: None,
        was_future_installment: false,
    }
}

fn identified() -> IngestionEvent {
    IngestionEvent::CounterpartyIdentified {
        transaction_id: TransactionId::new("ted").unwrap(),
        occurred_on: NOW,
        date: date!(2026 - 12 - 02),
        amount: money(),
        description: "TED RECEBIDA".into(),
        category: "Renda".into(),
        counterparty_name: name(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
    }
}

#[test]
fn o_formato_com_o_nome_nao_mudou_cp5() {
    let msg = "o formato mudou: as linhas e eventos já gravados deixariam de ser lidos";
    assert_eq!(
        serde_json::to_string(&snapshot()).unwrap(),
        TRANSACTION,
        "{msg}"
    );
    assert_eq!(
        serde_json::to_string(&imported()).unwrap(),
        IMPORTED,
        "{msg}"
    );
    assert_eq!(
        serde_json::to_string(&identified()).unwrap(),
        IDENTIFIED,
        "{msg}"
    );
}

#[test]
fn as_linhas_com_o_nome_continuam_legiveis_cp5() {
    let tx: TransactionSnapshot = serde_json::from_str(TRANSACTION).unwrap();
    let tx = Transaction::restore(tx).unwrap();
    assert_eq!(tx.counterparty_name(), Some(&name()));
    assert_eq!(
        serde_json::from_str::<IngestionEvent>(IMPORTED).unwrap(),
        imported()
    );
    assert_eq!(
        serde_json::from_str::<IngestionEvent>(IDENTIFIED).unwrap(),
        identified()
    );
}

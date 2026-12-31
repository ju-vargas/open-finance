//! O formato gravado do evento da data corrigida (HR4).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use ingestion::{CardId, IngestionEvent, Money, TransactionId};
use rust_decimal_macros::dec;
use time::macros::{date, datetime};

const ON_CARD: &str = r#"{"TransactionDateCorrected":{"transaction_id":"t","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","previous_date":"2026-12-17","date":"2026-12-16","amount":{"amount":"-50","currency":"BRL"},"category":"Lazer","is_internal_transfer":false,"is_cash_withdrawal":false,"card_id":"card"}}"#;

#[test]
fn o_formato_da_data_corrigida_nao_mudou_hr4() {
    let event = |card_id| IngestionEvent::TransactionDateCorrected {
        transaction_id: TransactionId::new("t").unwrap(),
        occurred_on: datetime!(2026-12-17 13:00 UTC),
        previous_date: date!(2026 - 12 - 17),
        date: date!(2026 - 12 - 16),
        amount: Money::new(dec!(-50), "BRL").unwrap(),
        category: "Lazer".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        card_id,
    };
    let in_account = ON_CARD.replace(r#","card_id":"card""#, "");
    for (event, json) in [
        (event(Some(CardId::new("card").unwrap())), ON_CARD),
        (event(None), &in_account),
    ] {
        assert_eq!(serde_json::to_string(&event).unwrap(), json);
        assert_eq!(serde_json::from_str::<IngestionEvent>(json).unwrap(), event);
    }
}

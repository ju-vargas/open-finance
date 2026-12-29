//! Serialização dos snapshots e eventos (P1): ida e volta sem perda, e a
//! leitura passa pelas validações.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use daily_limit::{
    DailyLimit, DailyLimitId, DailyLimitSnapshot, Money, SpendingCategory, SpendingCategoryId,
    SpendingCategorySnapshot, YearMonth, inbound::TransactionImported,
};
use ingestion::{
    AccountId, IngestionEvent, Transaction, TransactionId, TransactionSnapshot, TransactionSource,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::str::FromStr;
use time::macros::{date, datetime};

const NOW: time::OffsetDateTime = datetime!(2026-12-17 10:00 UTC);

fn tx_snapshot(amount: Decimal) -> TransactionSnapshot {
    TransactionSnapshot {
        transaction_id: TransactionId::new("t1").unwrap(),
        source: TransactionSource::Account(AccountId::new("c").unwrap()),
        date: date!(2026 - 12 - 17),
        amount: ingestion::Money::new(amount, "BRL").unwrap(),
        description: "PADARIA".into(),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_is_self: Some(false),
        counterparty_name: None,
        note: None,
        has_own_category: false,
        is_one_off: false,
    }
}

#[test]
fn valores_decimais_vao_e_voltam_sem_perda() {
    for raw in ["0.1", "-1234567890123456789012.345678", "0.30"] {
        let s = tx_snapshot(Decimal::from_str(raw).unwrap());
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains(&format!("\"{raw}\"")),
            "decimal como texto: {json}"
        );
        let back: TransactionSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}

#[test]
fn id_invalido_e_recusado_na_leitura() {
    let json = serde_json::to_string(&tx_snapshot(dec!(-1)))
        .unwrap()
        .replace("\"t1\"", "\"t\\u0007\"");
    assert!(serde_json::from_str::<TransactionSnapshot>(&json).is_err());
}

#[test]
fn moeda_invalida_e_recusada_na_leitura() {
    let json = serde_json::to_string(&tx_snapshot(dec!(-1)))
        .unwrap()
        .replace("\"BRL\"", "\"real\"");
    assert!(serde_json::from_str::<TransactionSnapshot>(&json).is_err());
}

#[test]
fn campo_desconhecido_e_recusado() {
    let json = serde_json::to_string(&tx_snapshot(dec!(-1)))
        .unwrap()
        .replacen('{', "{\"extra\":1,", 1);
    assert!(serde_json::from_str::<TransactionSnapshot>(&json).is_err());
}

#[test]
fn transacao_vai_e_volta_e_restaura() {
    let s = tx_snapshot(dec!(-12.5));
    let back: TransactionSnapshot =
        serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    assert_eq!(Transaction::restore(back).unwrap().snapshot(), s);
}

#[test]
fn eventos_de_ingestion_vao_e_voltam() {
    let event = IngestionEvent::TransactionImported {
        transaction_id: TransactionId::new("t1").unwrap(),
        occurred_on: NOW,
        date: date!(2026 - 12 - 17),
        amount: ingestion::Money::new(dec!(-3.99), "BRL").unwrap(),
        description: "PADARIA".into(),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: None,
        card_id: None,
        was_future_installment: false,
    };
    let json = serde_json::to_string(&event).unwrap();
    assert_eq!(
        serde_json::from_str::<IngestionEvent>(&json).unwrap(),
        event
    );
}

fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

#[test]
fn daily_limit_vai_e_volta_e_restaura_igual() {
    let month = YearMonth::of(date!(2026 - 12 - 17));
    let mut dl = DailyLimit::start(
        DailyLimitId::for_month(month),
        month,
        date!(2026 - 12 - 17),
        "BRL",
        NOW,
    )
    .unwrap();
    dl.update_account_balance(
        daily_limit::AccountId::new("c").unwrap(),
        daily_limit::AccountKind::Checking,
        brl(dec!(3000)),
        NOW,
    )
    .unwrap();
    dl.apply_transaction_imported(
        TransactionImported {
            transaction_id: daily_limit::TransactionId::new("t").unwrap(),
            date: date!(2026 - 12 - 17),
            amount: brl(dec!(-100)),
            description: "PADARIA".into(),
            category: "Mercado".into(),
            is_internal_transfer: false,
            is_cash_withdrawal: false,
            counterparty_name: None,
            card_purchase: None,
        },
        NOW,
    )
    .unwrap();
    let json = serde_json::to_string(&dl.snapshot()).unwrap();
    let back: DailyLimitSnapshot = serde_json::from_str(&json).unwrap();
    let restored = DailyLimit::restore(back).unwrap();
    assert_eq!(restored.snapshot(), dl.snapshot());
    assert_eq!(restored.today_limit(), dl.today_limit());

    let events = serde_json::to_string(&dl.take_events()).unwrap();
    assert!(serde_json::from_str::<Vec<daily_limit::DailyLimitEvent>>(&events).is_ok());
}

#[test]
fn mes_invalido_e_recusado_na_leitura() {
    let month = YearMonth::of(date!(2026 - 12 - 17));
    let dl = DailyLimit::start(
        DailyLimitId::for_month(month),
        month,
        date!(2026 - 12 - 17),
        "BRL",
        NOW,
    )
    .unwrap();
    let json = serde_json::to_string(&dl.snapshot()).unwrap();
    assert!(json.contains("\"2026-12\""), "mês como texto: {json}");
    let bad = json.replace("\"2026-12\"", "\"2026-13\"");
    assert!(serde_json::from_str::<DailyLimitSnapshot>(&bad).is_err());
}

#[test]
fn categoria_vai_e_volta() {
    let cat = SpendingCategory::new(
        SpendingCategoryId::new("mercado").unwrap(),
        "Mercado",
        "BRL",
    )
    .unwrap();
    let json = serde_json::to_string(&cat.snapshot()).unwrap();
    let back: SpendingCategorySnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(
        SpendingCategory::restore(back).unwrap().snapshot(),
        cat.snapshot()
    );
}

#[test]
fn o_deposito_aprendido_vai_e_volta_sl3() {
    let month = YearMonth::of(date!(2026 - 12 - 17));
    let mut dl = DailyLimit::start(
        DailyLimitId::for_month(month),
        month,
        date!(2026 - 12 - 17),
        "BRL",
        NOW,
    )
    .unwrap();
    dl.register_expected_income(
        daily_limit::ExpectedIncomeId::new("salario").unwrap(),
        "Salário ACME",
        brl(dec!(5000)),
        5,
        Some("ACME"),
        NOW,
    )
    .unwrap();
    dl.apply_transaction_imported(
        TransactionImported {
            transaction_id: daily_limit::TransactionId::new("d").unwrap(),
            date: date!(2026 - 12 - 06),
            amount: brl(dec!(4800)),
            description: "PIX ACME".into(),
            category: "Renda".into(),
            is_internal_transfer: false,
            is_cash_withdrawal: false,
            counterparty_name: None,
            card_purchase: None,
        },
        NOW,
    )
    .unwrap();
    let json = serde_json::to_string(&dl.snapshot()).unwrap();
    assert!(json.contains("\"received_amount\""), "{json}");
    assert!(json.contains("\"received_day\":6"), "{json}");
    let back: DailyLimitSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(DailyLimit::restore(back).unwrap().snapshot(), dl.snapshot());
}

#[test]
fn dias_em_falta_da_posicao_vao_e_voltam_e_linha_antiga_le_cx1() {
    use ingestion::{InvestmentPosition, InvestmentPositionId, InvestmentPositionSnapshot};
    let mut pos = InvestmentPosition::fetched(
        InvestmentPositionId::new("p").unwrap(),
        "Caixinha",
        "",
        dec!(1),
        ingestion::Money::new(dec!(800), "BRL").unwrap(),
        NOW,
    )
    .unwrap();
    pos.mark_missing(date!(2026 - 12 - 17), NOW);
    let json = serde_json::to_string(&pos.snapshot()).unwrap();
    assert!(json.contains("\"missing_days\":1"), "{json}");
    let back: InvestmentPositionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(back, pos.snapshot());

    let old = r#"{"investment_position_id":"p","asset_name":"Caixinha","ticker":"","quantity":"1","value":{"amount":"800","currency":"BRL"}}"#;
    let read: InvestmentPositionSnapshot = serde_json::from_str(old).unwrap();
    assert_eq!((read.missing_days, read.last_missing_day), (0, None));
    assert!(InvestmentPosition::restore(read).is_ok());
}

// ---------- o nome da contraparte (CP5) ----------

fn named_snapshot() -> TransactionSnapshot {
    let mut s = tx_snapshot(dec!(5000));
    s.counterparty_name = ingestion::CounterpartyName::new("ACME LTDA");
    s
}

#[test]
fn a_transacao_com_nome_vai_e_volta_cp5() {
    let s = named_snapshot();
    let json = serde_json::to_string(&s).unwrap();
    assert!(
        json.ends_with(r#""counterparty_is_self":false,"counterparty_name":"ACME LTDA"}"#),
        "{json}"
    );
    let back: TransactionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(Transaction::restore(back).unwrap().snapshot(), s);
}

#[test]
fn sem_nome_a_linha_fica_como_antes_cp5() {
    let json = serde_json::to_string(&tx_snapshot(dec!(-1))).unwrap();
    assert!(!json.contains("counterparty_name"), "{json}");
    let back: TransactionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(back.counterparty_name, None);
}

#[test]
fn nome_invalido_gravado_vira_sem_nome_ao_restaurar_cp5() {
    let json = serde_json::to_string(&named_snapshot())
        .unwrap()
        .replace("ACME LTDA", "ACME\\u0007");
    let back: TransactionSnapshot = serde_json::from_str(&json).unwrap();
    let restored = Transaction::restore(back).unwrap();
    assert_eq!(restored.counterparty_name(), None);
}

#[test]
fn eventos_com_o_nome_vao_e_voltam_cp5() {
    let name = ingestion::CounterpartyName::new("ACME LTDA").unwrap();
    let events = [
        IngestionEvent::TransactionImported {
            transaction_id: TransactionId::new("t1").unwrap(),
            occurred_on: NOW,
            date: date!(2026 - 12 - 02),
            amount: ingestion::Money::new(dec!(5000), "BRL").unwrap(),
            description: "TED RECEBIDA".into(),
            category: "Renda".into(),
            is_internal_transfer: false,
            is_cash_withdrawal: false,
            counterparty_name: Some(name.clone()),
            card_id: None,
            was_future_installment: false,
        },
        IngestionEvent::CounterpartyIdentified {
            transaction_id: TransactionId::new("t1").unwrap(),
            occurred_on: NOW,
            date: date!(2026 - 12 - 02),
            amount: ingestion::Money::new(dec!(5000), "BRL").unwrap(),
            description: "TED RECEBIDA".into(),
            category: "Renda".into(),
            counterparty_name: name,
            is_internal_transfer: false,
            is_cash_withdrawal: false,
        },
    ];
    for event in events {
        let json = serde_json::to_string(&event).unwrap();
        assert!(
            json.contains(r#""counterparty_name":"ACME LTDA""#),
            "{json}"
        );
        assert_eq!(
            serde_json::from_str::<IngestionEvent>(&json).unwrap(),
            event
        );
    }
}

// ---------- a classe do investimento (AC5) ----------

/// Se este teste falhar, o formato mudou: as linhas e os eventos já gravados
/// deixariam de ser lidos.
#[test]
fn the_class_format_is_frozen_and_old_rows_and_events_still_read_ac5() {
    use ingestion::{
        AssetClass, FetchedPosition, IngestionEvent, InvestmentPosition, InvestmentPositionId,
    };
    for (class, name) in [
        (AssetClass::FixedIncome, "FixedIncome"),
        (AssetClass::Stock, "Stock"),
        (AssetClass::RealEstateFund, "RealEstateFund"),
        (AssetClass::Other, "Other"),
    ] {
        let mut pos = InvestmentPosition::fetched_from(
            InvestmentPositionId::new("p").unwrap(),
            &FetchedPosition {
                asset_name: "X",
                ticker: "",
                quantity: dec!(1),
                value: ingestion::Money::new(dec!(10), "BRL").unwrap(),
                applied: None,
                asset_class: Some(class),
            },
            NOW,
        )
        .unwrap();
        let field = format!("\"asset_class\":\"{name}\"");
        let row = serde_json::to_string(&pos.snapshot()).unwrap();
        assert!(row.contains(&field), "{row}");
        assert_eq!(
            serde_json::from_str::<ingestion::InvestmentPositionSnapshot>(&row).unwrap(),
            pos.snapshot()
        );
        let event = serde_json::to_string(pos.take_events().first().unwrap()).unwrap();
        assert!(event.contains(&field), "{event}");
        let old = event.replace(&format!(",{field}"), "");
        assert!(matches!(
            serde_json::from_str(&old).unwrap(),
            IngestionEvent::InvestmentPositionUpdated {
                asset_class: None,
                ..
            }
        ));
    }
    for (class, name) in [
        (wealth::AssetClass::FixedIncome, "FixedIncome"),
        (wealth::AssetClass::Stock, "Stock"),
        (wealth::AssetClass::RealEstateFund, "RealEstateFund"),
        (wealth::AssetClass::Other, "Other"),
    ] {
        let reading = wealth::PositionReading {
            investment_position_id: wealth::InvestmentPositionId::new("p").unwrap(),
            asset_name: "X".into(),
            ticker: String::new(),
            value: wealth::Money::new(dec!(10), "BRL").unwrap(),
            asset_class: Some(class),
        };
        let row = serde_json::to_string(
            &wealth::Wealth::seeded(wealth::WealthId::single(), vec![reading], NOW).snapshot(),
        )
        .unwrap();
        assert!(
            row.contains(&format!("\"asset_class\":\"{name}\"")),
            "{row}"
        );
        let back: wealth::WealthSnapshot = serde_json::from_str(&row).unwrap();
        assert_eq!(back.positions.first().unwrap().asset_class(), Some(class));
    }
}

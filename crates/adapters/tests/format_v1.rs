//! O formato JSON gravado no disco (formatos 1 e 2 das tabelas, P3).
//!
//! Se um destes testes falhar, o formato mudou: as linhas que já estão nos
//! bancos das pessoas deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva
//! uma migração que reescreva as linhas antes de mudar a string esperada.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use app::RefusalReason;
use daily_limit::{
    AccountKind, DailyLimit, DailyLimitId, ExpectedIncomeId, SpendingCategory, SpendingCategoryId,
    YearMonth, inbound::TransactionImported,
};
use ingestion::{
    Account, AccountId, Card, CardId, CashExpense, CashExpenseId, IngestionEvent,
    InvestmentPosition, InvestmentPositionId, NewCashExpense, TransactionId, TransactionSnapshot,
    TransactionSource,
};
use rust_decimal_macros::dec;
use serde::Serialize;
use time::macros::{date, datetime};

const NOW: time::OffsetDateTime = datetime!(2026-12-17 13:00 UTC);

fn ing(amount: rust_decimal::Decimal) -> ingestion::Money {
    ingestion::Money::new(amount, "BRL").unwrap()
}

fn dl_money(amount: rust_decimal::Decimal) -> daily_limit::Money {
    daily_limit::Money::new(amount, "BRL").unwrap()
}

fn check<T: Serialize>(value: &T, expected: &str) {
    let actual = serde_json::to_string(value).unwrap();
    assert_eq!(
        actual, expected,
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

fn transaction_snapshot() -> TransactionSnapshot {
    TransactionSnapshot {
        transaction_id: TransactionId::new("t1").unwrap(),
        source: TransactionSource::Account(AccountId::new("c").unwrap()),
        date: date!(2026 - 12 - 17),
        amount: ing(dec!(-10.50)),
        description: "PADARIA".into(),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_is_self: None,
        counterparty_name: None,
        note: None,
        has_own_category: false,
        is_one_off: false,
    }
}

pub fn all() -> Vec<(&'static str, String)> {
    let cash = CashExpense::record(
        NewCashExpense {
            cash_expense_id: CashExpenseId::new("c1").unwrap(),
            date: date!(2026 - 12 - 17),
            amount: ing(dec!(30)),
            description: "Feira".into(),
            category: "Mercado".into(),
        },
        date!(2026 - 12 - 17),
        NOW,
    )
    .unwrap();
    let account = Account::fetched(
        AccountId::new("c").unwrap(),
        "Conta",
        ingestion::AccountKind::Checking,
        ing(dec!(2900)),
        NOW,
    )
    .unwrap();
    let card = Card::fetched(CardId::new("nu").unwrap(), "Nubank", ing(dec!(400)), NOW).unwrap();
    let position = InvestmentPosition::fetched(
        InvestmentPositionId::new("p").unwrap(),
        "Tesouro Selic",
        "",
        dec!(1.5),
        ing(dec!(20000)),
        NOW,
    )
    .unwrap();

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
        AccountKind::Checking,
        dl_money(dec!(3000)),
        NOW,
    )
    .unwrap();
    dl.register_expected_income(
        ExpectedIncomeId::new("salario").unwrap(),
        "Salário",
        dl_money(dec!(5000)),
        5,
        Some("ACME"),
        NOW,
    )
    .unwrap();
    dl.apply_transaction_imported(
        TransactionImported {
            transaction_id: daily_limit::TransactionId::new("t1").unwrap(),
            date: date!(2026 - 12 - 17),
            amount: dl_money(dec!(-10.50)),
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

    let mut category = SpendingCategory::new(
        SpendingCategoryId::new("mercado").unwrap(),
        "Mercado",
        "BRL",
    )
    .unwrap();
    category
        .apply_transaction_imported(
            TransactionImported {
                transaction_id: daily_limit::TransactionId::new("t1").unwrap(),
                date: date!(2026 - 12 - 17),
                amount: dl_money(dec!(-10.50)),
                description: "PADARIA".into(),
                category: "Mercado".into(),
                is_internal_transfer: false,
                is_cash_withdrawal: false,
                counterparty_name: None,
                card_purchase: None,
            },
            date!(2026 - 12 - 17),
            NOW,
        )
        .unwrap();

    let imported = IngestionEvent::TransactionImported {
        transaction_id: TransactionId::new("t1").unwrap(),
        occurred_on: NOW,
        date: date!(2026 - 12 - 17),
        amount: ing(dec!(-10.50)),
        description: "PADARIA".into(),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        counterparty_name: None,
        card_id: None,
        was_future_installment: false,
    };
    let reclassified = IngestionEvent::TransactionReclassified {
        transaction_id: TransactionId::new("t1").unwrap(),
        occurred_on: NOW,
        date: date!(2026 - 12 - 17),
        amount: ing(dec!(-10.50)),
        category: "Mercado".into(),
        is_internal_transfer: true,
        is_cash_withdrawal: false,
    };
    let balance = IngestionEvent::AccountBalanceUpdated {
        account_id: AccountId::new("c").unwrap(),
        occurred_on: NOW,
        balance: ing(dec!(2900)),
        kind: ingestion::AccountKind::Checking,
    };
    let refusal = RefusalReason::DailyLimit(daily_limit::DailyLimitError::CurrencyMismatch);

    // Formato 2: a tabela de credenciais.
    let mut credential = credentials::Credential::configure(
        credentials::CredentialId::new("credential-open-finance").unwrap(),
        credentials::CredentialProvider::OpenFinance,
        NOW,
    );
    let credential_event = credential.take_events().remove(0);

    let json = |v: &dyn erased::Json| v.json();
    vec![
        ("transaction", json(&transaction_snapshot())),
        ("cash_expense", json(&cash.snapshot())),
        ("account", json(&account.snapshot())),
        ("card", json(&card.snapshot())),
        ("position", json(&position.snapshot())),
        ("daily_limit", json(&dl.snapshot())),
        ("spending_category", json(&category.snapshot())),
        ("event_imported", json(&imported)),
        ("event_reclassified", json(&reclassified)),
        ("event_balance", json(&balance)),
        ("refusal_reason", json(&refusal)),
        ("credential", json(&credential.snapshot())),
        ("event_credential", json(&credential_event)),
    ]
}

mod erased {
    pub trait Json {
        fn json(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> String {
            serde_json::to_string(self).unwrap()
        }
    }
}

/// O formato 1, como está nos bancos gravados.
const FORMAT_V1: &[(&str, &str)] = &[
    (
        "transaction",
        r#"{"transaction_id":"t1","source":{"Account":"c"},"date":"2026-12-17","amount":{"amount":"-10.50","currency":"BRL"},"description":"PADARIA","category":"Mercado","is_internal_transfer":false,"is_cash_withdrawal":false,"counterparty_is_self":null}"#,
    ),
    (
        "cash_expense",
        r#"{"cash_expense_id":"c1","date":"2026-12-17","amount":{"amount":"30","currency":"BRL"},"description":"Feira","category":"Mercado"}"#,
    ),
    (
        "account",
        r#"{"account_id":"c","name":"Conta","kind":"Checking","balance":{"amount":"2900","currency":"BRL"}}"#,
    ),
    (
        "card",
        r#"{"card_id":"nu","name":"Nubank","open_bill":{"amount":"400","currency":"BRL"}}"#,
    ),
    (
        "position",
        r#"{"investment_position_id":"p","asset_name":"Tesouro Selic","ticker":"","quantity":"1.5","value":{"amount":"20000","currency":"BRL"}}"#,
    ),
    (
        "daily_limit",
        r#"{"id":"daily-limit-2026-12","month":"2026-12","currency":"BRL","today":"2026-12-17","account_balances":{"c":{"amount":"3000","currency":"BRL"}},"open_bills":{},"wallet":{"amount":"0","currency":"BRL"},"expected_incomes":{"salario":{"description":"Salário","amount":{"amount":"5000","currency":"BRL"},"day":5,"match_keyword":"ACME","received":false}},"fixed_bills":{},"goal_contributions":{},"expenses":[{"source":{"Transaction":"t1"},"date":"2026-12-17","amount":{"amount":"10.50","currency":"BRL"}}],"not_expenses":[],"processed":[{"Transaction":"t1"}],"markings":{"t1":{"internal":false,"withdrawal":false}},"day_base":{"amount":"3000","currency":"BRL"},"payday_bases":{"2027-01-04":{"amount":"3000","currency":"BRL"}}}"#,
    ),
    (
        "spending_category",
        r#"{"id":"mercado","name":"Mercado","currency":"BRL","monthly":{"2026-12":{"amount":"10.50","currency":"BRL"}},"deviations":[],"processed":[{"Transaction":"t1"}],"counted":[{"source":{"Transaction":"t1"},"month":"2026-12","amount":{"amount":"10.50","currency":"BRL"}}]}"#,
    ),
    (
        "event_imported",
        r#"{"TransactionImported":{"transaction_id":"t1","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","date":"2026-12-17","amount":{"amount":"-10.50","currency":"BRL"},"description":"PADARIA","category":"Mercado","is_internal_transfer":false,"is_cash_withdrawal":false}}"#,
    ),
    (
        "event_reclassified",
        r#"{"TransactionReclassified":{"transaction_id":"t1","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","date":"2026-12-17","amount":{"amount":"-10.50","currency":"BRL"},"category":"Mercado","is_internal_transfer":true,"is_cash_withdrawal":false}}"#,
    ),
    (
        "event_balance",
        r#"{"AccountBalanceUpdated":{"account_id":"c","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","balance":{"amount":"2900","currency":"BRL"},"kind":"Checking"}}"#,
    ),
    ("refusal_reason", r#"{"DailyLimit":"CurrencyMismatch"}"#),
    (
        "credential",
        r#"{"credential_id":"credential-open-finance","provider":"OpenFinance","secret_reference":"credential/open-finance","configured_at":"2026-12-17 13:00:00.0 +00:00:00"}"#,
    ),
    (
        "event_credential",
        r#"{"CredentialConfigured":{"credential_id":"credential-open-finance","occurred_on":"2026-12-17 13:00:00.0 +00:00:00","provider":"OpenFinance"}}"#,
    ),
];

#[test]
fn o_formato_gravado_nao_mudou() {
    let actual = all();
    assert_eq!(actual.len(), FORMAT_V1.len());
    for ((name, json), (expected_name, expected)) in actual.iter().zip(FORMAT_V1) {
        assert_eq!(name, expected_name);
        assert_eq!(
            json, expected,
            "o formato de `{name}` mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
        );
    }
}

#[test]
fn as_linhas_do_formato_1_continuam_legiveis() {
    let get = |name: &str| {
        FORMAT_V1
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, j)| *j)
            .unwrap()
    };
    let tx: TransactionSnapshot = serde_json::from_str(get("transaction")).unwrap();
    ingestion::Transaction::restore(tx).unwrap();
    let dl: daily_limit::DailyLimitSnapshot = serde_json::from_str(get("daily_limit")).unwrap();
    let dl = DailyLimit::restore(dl).unwrap();
    check(&dl.snapshot(), get("daily_limit"));
    let cat: daily_limit::SpendingCategorySnapshot =
        serde_json::from_str(get("spending_category")).unwrap();
    SpendingCategory::restore(cat).unwrap();
    let credential: credentials::CredentialSnapshot =
        serde_json::from_str(get("credential")).unwrap();
    let credential = credentials::Credential::restore(credential).unwrap();
    check(&credential.snapshot(), get("credential"));
    for name in ["event_imported", "event_reclassified", "event_balance"] {
        serde_json::from_str::<IngestionEvent>(get(name)).unwrap();
    }
    serde_json::from_str::<RefusalReason>(get("refusal_reason")).unwrap();
}

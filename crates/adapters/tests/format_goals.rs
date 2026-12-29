//! O formato JSON do Goals gravado no disco (formato 4, P6).
//!
//! Se um destes testes falhar, o formato mudou: as linhas que já estão nos
//! bancos das pessoas deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva
//! uma migração que reescreva as linhas antes de mudar a string esperada.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use goals::{
    FixedBill, FixedBillDetails, FixedBillId, MatchKind, SavingsBox, SavingsBoxDetails,
    SavingsBoxId, TransactionId, YearMonth,
};
use rust_decimal_macros::dec;
use serde::Serialize;
use time::macros::{date, datetime};

const NOW: time::OffsetDateTime = datetime!(2026-12-20 13:00 UTC);

fn money(amount: rust_decimal::Decimal) -> goals::Money {
    goals::Money::new(amount, "BRL").unwrap()
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

fn sample_box() -> SavingsBox {
    let mut b = SavingsBox::create(
        SavingsBoxId::new("viagem").unwrap(),
        SavingsBoxDetails {
            name: "Viagem",
            goal: money(dec!(1200)),
            deadline: date!(2027 - 06 - 30),
            contribution_day: Some(12),
            match_keyword: Some("caixinha"),
        },
        money(dec!(0)),
        date!(2026 - 12 - 20),
        NOW,
    )
    .unwrap();
    b.record_contribution(
        TransactionId::new("t1").unwrap(),
        date!(2026 - 12 - 20),
        money(dec!(171.43)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
    b.record_withdrawal(
        TransactionId::new("t2").unwrap(),
        date!(2026 - 12 - 20),
        money(dec!(20)),
        NOW,
    )
    .unwrap();
    b.record_yield(money(dec!(1.5)), date!(2026 - 12 - 20), NOW)
        .unwrap();
    b
}

fn sample_bill() -> FixedBill {
    let mut b = FixedBill::register(
        FixedBillId::new("aluguel").unwrap(),
        FixedBillDetails {
            description: "Aluguel",
            amount: money(dec!(2000)),
            due_day: 5,
            match_keyword: Some("aluguel"),
        },
        NOW,
    )
    .unwrap();
    b.mark_paid(
        YearMonth::of(date!(2026 - 12 - 05)),
        TransactionId::new("t3").unwrap(),
        NOW,
    )
    .unwrap();
    b
}

fn check<T: Serialize>(value: &T, expected: &str) {
    assert_eq!(
        json(value),
        expected,
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

#[test]
fn savings_box_row_format() {
    check(
        &sample_box().snapshot(),
        "{\"id\":\"viagem\",\"name\":\"Viagem\",\"goal\":{\"amount\":\"1200\",\"currency\":\"BRL\"},\"deadline\":\"2027-06-30\",\"contribution_day\":12,\"match_keyword\":\"CAIXINHA\",\"saved_amount\":{\"amount\":\"152.93\",\"currency\":\"BRL\"},\"month\":\"2026-12\",\"monthly_contribution\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"contributions\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"transaction_id\":\"t1\",\"how\":\"AmountAndDate\"}],\"withdrawals\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"20\",\"currency\":\"BRL\"},\"transaction_id\":\"t2\"}],\"yields_this_month\":{\"amount\":\"1.5\",\"currency\":\"BRL\"},\"closed\":false,\"created_on\":\"2026-12-20\"}",
    );
}

#[test]
fn fixed_bill_row_format() {
    check(
        &sample_bill().snapshot(),
        "{\"id\":\"aluguel\",\"description\":\"Aluguel\",\"amount\":{\"amount\":\"2000\",\"currency\":\"BRL\"},\"due_day\":5,\"match_keyword\":\"ALUGUEL\",\"payments\":{\"2026-12\":\"t3\"},\"removed\":false}",
    );
}

#[test]
fn goals_event_formats() {
    let events = sample_box().take_events();
    let expected = [
        "{\"SavingsBoxCreated\":{\"savings_box_id\":\"viagem\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"goal\":{\"amount\":\"1200\",\"currency\":\"BRL\"},\"deadline\":\"2027-06-30\",\"monthly_contribution\":{\"amount\":\"171.43\",\"currency\":\"BRL\"}}}",
        "{\"ContributionRecorded\":{\"savings_box_id\":\"viagem\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"amount\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"transaction_id\":\"t1\",\"month\":\"2026-12\"}}",
        "{\"SavingsBoxBalanceUpdated\":{\"savings_box_id\":\"viagem\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"movement\":{\"kind\":\"Withdrawal\",\"month\":\"2026-12\",\"amount\":{\"amount\":\"20\",\"currency\":\"BRL\"}},\"saved_amount\":{\"amount\":\"151.43\",\"currency\":\"BRL\"}}}",
        "{\"SavingsBoxBalanceUpdated\":{\"savings_box_id\":\"viagem\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"movement\":{\"kind\":\"Yield\",\"month\":\"2026-12\",\"amount\":{\"amount\":\"1.5\",\"currency\":\"BRL\"}},\"saved_amount\":{\"amount\":\"152.93\",\"currency\":\"BRL\"}}}",
    ];
    assert_eq!(events.len(), expected.len());
    for (event, json) in events.iter().zip(expected) {
        check(event, json);
    }
    let events = sample_bill().take_events();
    let expected = [
        "{\"FixedBillRegistered\":{\"fixed_bill_id\":\"aluguel\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"amount\":{\"amount\":\"2000\",\"currency\":\"BRL\"},\"due_day\":5}}",
        "{\"FixedBillPaid\":{\"fixed_bill_id\":\"aluguel\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"amount\":{\"amount\":\"2000\",\"currency\":\"BRL\"},\"month_status\":{\"month\":\"2026-12\",\"value\":\"Paid\"},\"transaction_id\":\"t3\"}}",
    ];
    assert_eq!(events.len(), expected.len());
    for (event, json) in events.iter().zip(expected) {
        check(event, json);
    }
}

#[test]
fn a_row_without_a_field_is_refused() {
    let without_closed = "{\"id\":\"viagem\",\"name\":\"Viagem\",\"goal\":{\"amount\":\"1200\",\"currency\":\"BRL\"},\"deadline\":\"2027-06-30\",\"contribution_day\":12,\"match_keyword\":\"CAIXINHA\",\"saved_amount\":{\"amount\":\"152.93\",\"currency\":\"BRL\"},\"month\":\"2026-12\",\"monthly_contribution\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"contributions\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"transaction_id\":\"t1\",\"how\":\"AmountAndDate\"}],\"withdrawals\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"20\",\"currency\":\"BRL\"},\"transaction_id\":\"t2\"}],\"yields_this_month\":{\"amount\":\"1.5\",\"currency\":\"BRL\"}}";
    assert!(serde_json::from_str::<goals::SavingsBoxSnapshot>(without_closed).is_err());
    let with_extra = "{\"id\":\"aluguel\",\"description\":\"Aluguel\",\"amount\":{\"amount\":\"2000\",\"currency\":\"BRL\"},\"due_day\":5,\"match_keyword\":\"ALUGUEL\",\"payments\":{\"2026-12\":\"t3\"},\"removed\":false,\"x\":1}";
    assert!(serde_json::from_str::<goals::FixedBillSnapshot>(with_extra).is_err());
}

/// Linhas gravadas antes do OV1–OV3, sem `created_on`, `missed_months` e
/// `overdue_months`: continuam legíveis, por isso não há migração.
#[test]
fn rows_written_before_the_overdue_fields_still_load() {
    let old_box = "{\"id\":\"viagem\",\"name\":\"Viagem\",\"goal\":{\"amount\":\"1200\",\"currency\":\"BRL\"},\"deadline\":\"2027-06-30\",\"contribution_day\":12,\"match_keyword\":\"CAIXINHA\",\"saved_amount\":{\"amount\":\"152.93\",\"currency\":\"BRL\"},\"month\":\"2026-12\",\"monthly_contribution\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"contributions\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"171.43\",\"currency\":\"BRL\"},\"transaction_id\":\"t1\",\"how\":\"AmountAndDate\"}],\"withdrawals\":[{\"month\":\"2026-12\",\"amount\":{\"amount\":\"20\",\"currency\":\"BRL\"},\"transaction_id\":\"t2\"}],\"yields_this_month\":{\"amount\":\"1.5\",\"currency\":\"BRL\"},\"closed\":false}";
    let b = serde_json::from_str::<goals::SavingsBoxSnapshot>(old_box).unwrap();
    assert_eq!(b.created_on, None);
    assert!(b.missed_months.is_empty());
    let old_bill = "{\"id\":\"aluguel\",\"description\":\"Aluguel\",\"amount\":{\"amount\":\"2000\",\"currency\":\"BRL\"},\"due_day\":5,\"match_keyword\":\"ALUGUEL\",\"payments\":{\"2026-12\":\"t3\"},\"removed\":false}";
    let b = serde_json::from_str::<goals::FixedBillSnapshot>(old_bill).unwrap();
    assert!(b.overdue_months.is_empty());
}

#[test]
fn overdue_and_missed_months_row_format() {
    let mut bill = sample_bill();
    bill.check_overdue(date!(2027 - 01 - 08), NOW);
    let json_bill = json(&bill.snapshot());
    assert!(
        json_bill.ends_with("\"removed\":false,\"overdue_months\":[\"2027-01\"]}"),
        "{json_bill}"
    );
    let mut b = sample_box();
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    b.check_contribution(date!(2027 - 01 - 13), 10, NOW);
    let json_box = json(&b.snapshot());
    assert!(
        json_box.ends_with("\"created_on\":\"2026-12-20\",\"missed_months\":[\"2027-01\"]}"),
        "{json_box}"
    );
    let events = [
        "{\"FixedBillOverdue\":{\"fixed_bill_id\":\"aluguel\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"month\":\"2027-01\"}}",
        "{\"ContributionMissed\":{\"savings_box_id\":\"viagem\",\"occurred_on\":\"2026-12-20 13:00:00.0 +00:00:00\",\"month\":\"2027-01\"}}",
    ];
    check(bill.take_events().last().unwrap(), events[0]);
    check(b.take_events().last().unwrap(), events[1]);
}

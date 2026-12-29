//! Reconhecimento de pagamentos, aportes e resgates (G4, G12, G13).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{
    Candidate, FixedBill, MatchKind, Recognition, SavingsBox, TransactionId, TransactionToMatch,
    recognize,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

const DEFAULT_DAY: u8 = 10;

fn transaction<'a>(
    id: &'a TransactionId,
    date: Date,
    amount: Decimal,
    description: &'a str,
) -> TransactionToMatch<'a> {
    TransactionToMatch {
        transaction_id: id,
        date,
        amount: brl(amount),
        description,
    }
}

fn keyword_bill(id: &str, amount: Decimal, day: u8, keyword: &str) -> FixedBill {
    let mut d = bill_details(amount, day);
    d.match_keyword = Some(keyword);
    FixedBill::register(bill_id(id), d, NOW).unwrap()
}

fn keyword_box(id: &str, keyword: &str) -> SavingsBox {
    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.match_keyword = Some(keyword);
    SavingsBox::create(box_id(id), d, brl(dec!(0)), START_OF_MONTH, NOW).unwrap()
}

/// Uma caixinha criada hoje (SL5).
fn new_keyword_box(id: &str, keyword: &str) -> SavingsBox {
    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.match_keyword = Some(keyword);
    SavingsBox::create(box_id(id), d, brl(dec!(0)), TODAY, NOW).unwrap()
}

fn one(candidate: Candidate, how: MatchKind) -> Recognition {
    Recognition::One { candidate, how }
}

// ---- Palavra-chave ----

#[test]
fn a_keyword_in_the_description_recognizes_the_bill() {
    let id = tx("t1");
    let bills = [keyword_bill("aluguel", dec!(2000), 5, "ALUGUEL")];
    let t = transaction(
        &id,
        date!(2026 - 12 - 20),
        dec!(-1500),
        "Pix aluguel dezembro",
    );
    assert_eq!(
        recognize(&t, &bills, &[], DEFAULT_DAY),
        one(Candidate::FixedBill(bill_id("aluguel")), MatchKind::Keyword)
    );
}

#[test]
fn the_keyword_wins_over_amount_and_date() {
    let id = tx("t1");
    let bills = [
        keyword_bill("aluguel", dec!(2000), 5, "ALUGUEL"),
        FixedBill::register(bill_id("escola"), bill_details(dec!(2000), 5), NOW).unwrap(),
    ];
    let t = transaction(&id, date!(2026 - 12 - 05), dec!(-2000), "ALUGUEL");
    assert_eq!(
        recognize(&t, &bills, &[], DEFAULT_DAY),
        one(Candidate::FixedBill(bill_id("aluguel")), MatchKind::Keyword)
    );
}

#[test]
fn two_keyword_matches_are_a_tie() {
    let id = tx("t1");
    let bills = [keyword_bill("aluguel", dec!(2000), 5, "PIX")];
    let boxes = [keyword_box("viagem", "PIX")];
    let t = transaction(&id, date!(2026 - 12 - 05), dec!(-50), "PIX ENVIADO");
    assert_eq!(
        recognize(&t, &bills, &boxes, DEFAULT_DAY),
        Recognition::Tie {
            candidates: vec![
                Candidate::FixedBill(bill_id("aluguel")),
                Candidate::Contribution(box_id("viagem")),
            ],
            how: MatchKind::Keyword,
        }
    );
}

// ---- Valor (±5%) e data (até 5 dias) ----

#[test]
fn amount_within_five_percent_and_date_within_five_days() {
    let bills =
        [FixedBill::register(bill_id("aluguel"), bill_details(dec!(2000), 5), NOW).unwrap()];
    let cases = [
        (date!(2026 - 12 - 05), dec!(-2000), true),
        (date!(2026 - 12 - 10), dec!(-2100), true),
        (date!(2026 - 12 - 01), dec!(-1900), true),
        (date!(2026 - 12 - 11), dec!(-2000), false),
        (date!(2026 - 12 - 05), dec!(-2100.01), false),
        (date!(2026 - 12 - 05), dec!(-1899.99), false),
        // Entrada de dinheiro não paga conta.
        (date!(2026 - 12 - 05), dec!(2000), false),
    ];
    for (day, amount, matches) in cases {
        let id = tx("t1");
        let t = transaction(&id, day, amount, "BOLETO");
        let expected = if matches {
            one(
                Candidate::FixedBill(bill_id("aluguel")),
                MatchKind::AmountAndDate,
            )
        } else {
            Recognition::Nothing
        };
        assert_eq!(
            recognize(&t, &bills, &[], DEFAULT_DAY),
            expected,
            "{day} {amount}"
        );
    }
}

#[test]
fn a_due_day_past_the_end_of_the_month_becomes_the_last_day() {
    let bills = [FixedBill::register(bill_id("x"), bill_details(dec!(100), 31), NOW).unwrap()];
    let id = tx("t1");
    // 23/02 fica a 5 dias do dia 28, mas a 8 do dia 31.
    let t = transaction(&id, date!(2027 - 02 - 23), dec!(-100), "BOLETO");
    assert_eq!(
        recognize(&t, &bills, &[], DEFAULT_DAY),
        one(Candidate::FixedBill(bill_id("x")), MatchKind::AmountAndDate)
    );
}

#[test]
fn a_box_matches_its_contribution_near_the_default_or_own_day() {
    // Aporte de R$ 171,43; dia padrão 10.
    let boxes = [trip_box()];
    let id = tx("t1");
    let near_default = transaction(&id, date!(2026 - 12 - 12), dec!(-171.43), "TED");
    assert_eq!(
        recognize(&near_default, &[], &boxes, DEFAULT_DAY),
        one(
            Candidate::Contribution(box_id("viagem")),
            MatchKind::AmountAndDate
        )
    );
    let far = transaction(&id, date!(2026 - 12 - 20), dec!(-171.43), "TED");
    assert_eq!(
        recognize(&far, &[], &boxes, DEFAULT_DAY),
        Recognition::Nothing
    );

    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.contribution_day = Some(20);
    let own_day = [SavingsBox::create(box_id("viagem"), d, brl(dec!(0)), TODAY, NOW).unwrap()];
    assert_eq!(
        recognize(&far, &[], &own_day, DEFAULT_DAY),
        one(
            Candidate::Contribution(box_id("viagem")),
            MatchKind::AmountAndDate
        )
    );
}

#[test]
fn two_amount_matches_are_a_tie() {
    let bills = [
        FixedBill::register(bill_id("a"), bill_details(dec!(100), 10), NOW).unwrap(),
        FixedBill::register(bill_id("b"), bill_details(dec!(102), 12), NOW).unwrap(),
    ];
    let id = tx("t1");
    let t = transaction(&id, date!(2026 - 12 - 11), dec!(-101), "BOLETO");
    assert_eq!(
        recognize(&t, &bills, &[], DEFAULT_DAY),
        Recognition::Tie {
            candidates: vec![
                Candidate::FixedBill(bill_id("a")),
                Candidate::FixedBill(bill_id("b")),
            ],
            how: MatchKind::AmountAndDate,
        }
    );
}

#[test]
fn a_box_with_no_contribution_is_found_only_by_keyword() {
    let concluded = SavingsBox::create(
        box_id("x"),
        details(dec!(100), date!(2027 - 06 - 30)),
        brl(dec!(100)),
        TODAY,
        NOW,
    )
    .unwrap();
    let id = tx("t1");
    let t = transaction(&id, date!(2026 - 12 - 10), dec!(0.01), "TED");
    assert_eq!(
        recognize(&t, &[], &[concluded], DEFAULT_DAY),
        Recognition::Nothing
    );
}

// ---- Itens fora (G12, G13) ----

#[test]
fn a_bill_paid_this_month_is_out() {
    let mut bill =
        FixedBill::register(bill_id("aluguel"), bill_details(dec!(2000), 5), NOW).unwrap();
    bill.mark_paid(december(), tx("t0"), NOW).unwrap();
    let id = tx("t1");
    let t = transaction(&id, date!(2026 - 12 - 05), dec!(-2000), "BOLETO");
    assert_eq!(
        recognize(&t, &[bill.clone()], &[], DEFAULT_DAY),
        Recognition::Nothing
    );
    // Em janeiro, a mesma conta volta a ser candidata.
    let t = transaction(&id, date!(2027 - 01 - 05), dec!(-2000), "BOLETO");
    assert_eq!(
        recognize(&t, &[bill], &[], DEFAULT_DAY),
        one(
            Candidate::FixedBill(bill_id("aluguel")),
            MatchKind::AmountAndDate
        )
    );
}

#[test]
fn a_box_linked_by_amount_this_month_is_out_but_keyword_still_counts() {
    let mut b = keyword_box("viagem", "CAIXINHA");
    b.record_contribution(
        tx("t0"),
        date!(2026 - 12 - 10),
        brl(dec!(171.43)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
    let boxes = [b];
    let id = tx("t1");
    let by_amount = transaction(&id, date!(2026 - 12 - 11), dec!(-171.43), "TED");
    assert_eq!(
        recognize(&by_amount, &[], &boxes, DEFAULT_DAY),
        Recognition::Nothing
    );
    let by_keyword = transaction(&id, date!(2026 - 12 - 11), dec!(-50), "CAIXINHA EXTRA");
    assert_eq!(
        recognize(&by_keyword, &[], &boxes, DEFAULT_DAY),
        one(
            Candidate::Contribution(box_id("viagem")),
            MatchKind::Keyword
        )
    );
}

#[test]
fn removed_bills_and_closed_boxes_are_out() {
    let mut bill = keyword_bill("aluguel", dec!(2000), 5, "ALUGUEL");
    bill.remove(NOW).unwrap();
    let mut b = keyword_box("viagem", "ALUGUEL");
    b.close(NOW).unwrap();
    let id = tx("t1");
    let t = transaction(&id, date!(2026 - 12 - 05), dec!(-2000), "ALUGUEL");
    assert_eq!(
        recognize(&t, &[bill], &[b], DEFAULT_DAY),
        Recognition::Nothing
    );
}

// ---- Resgate (G13) ----

#[test]
fn an_inflow_with_the_box_keyword_is_a_withdrawal() {
    let boxes = [keyword_box("viagem", "CAIXINHA VIAGEM")];
    let id = tx("t1");
    let t = transaction(
        &id,
        date!(2026 - 12 - 15),
        dec!(300),
        "Resgate caixinha viagem",
    );
    assert_eq!(
        recognize(&t, &[], &boxes, DEFAULT_DAY),
        one(Candidate::Withdrawal(box_id("viagem")), MatchKind::Keyword)
    );
    // Sem palavra-chave, uma entrada nunca é resgate.
    let plain = [trip_box()];
    let t = transaction(&id, date!(2026 - 12 - 10), dec!(171.43), "TED");
    assert_eq!(
        recognize(&t, &[], &plain, DEFAULT_DAY),
        Recognition::Nothing
    );
}

// ---- Idempotência: a transação já ligada volta ao mesmo item ----

#[test]
fn a_transaction_already_linked_is_recognized_again_as_the_same_item() {
    let mut paid =
        FixedBill::register(bill_id("aluguel"), bill_details(dec!(2000), 5), NOW).unwrap();
    paid.mark_paid(december(), tx("t1"), NOW).unwrap();
    let other = FixedBill::register(bill_id("escola"), bill_details(dec!(2000), 5), NOW).unwrap();
    let id = tx("t1");
    let t = transaction(&id, date!(2026 - 12 - 05), dec!(-2000), "BOLETO");
    // Entregue de novo, não pode cair na outra conta.
    assert_eq!(
        recognize(&t, &[paid, other], &[], DEFAULT_DAY),
        Recognition::Already(Candidate::FixedBill(bill_id("aluguel")))
    );

    let mut b = trip_box();
    b.record_contribution(
        id.clone(),
        date!(2026 - 12 - 10),
        brl(dec!(171.43)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    let t = transaction(&id, date!(2026 - 12 - 10), dec!(-171.43), "TED");
    assert_eq!(
        recognize(&t, &[], &[b.clone()], DEFAULT_DAY),
        Recognition::Already(Candidate::Contribution(box_id("viagem")))
    );

    let mut withdrawn = b;
    withdrawn
        .record_withdrawal(tx("t9"), date!(2026 - 12 - 15), brl(dec!(10)), NOW)
        .unwrap();
    let id9 = tx("t9");
    let t = transaction(&id9, date!(2026 - 12 - 15), dec!(10), "TED");
    assert_eq!(
        recognize(&t, &[], &[withdrawn], DEFAULT_DAY),
        Recognition::Already(Candidate::Withdrawal(box_id("viagem")))
    );
}

// ---- Só depois da criação da caixinha (SL5) ----

#[test]
fn a_transfer_before_the_box_was_created_is_not_a_contribution() {
    let id = tx("old");
    let boxes = [new_keyword_box("viagem", "VIAGEM")];
    let t = transaction(
        &id,
        date!(2026 - 12 - 19),
        dec!(-300),
        "PIX CAIXINHA VIAGEM",
    );
    assert_eq!(
        recognize(&t, &[], &boxes, DEFAULT_DAY),
        Recognition::Nothing
    );
}

#[test]
fn a_withdrawal_before_the_box_was_created_is_not_recognized() {
    let id = tx("old");
    let boxes = [new_keyword_box("viagem", "VIAGEM")];
    let t = transaction(&id, date!(2026 - 10 - 02), dec!(300), "RESGATE VIAGEM");
    assert_eq!(
        recognize(&t, &[], &boxes, DEFAULT_DAY),
        Recognition::Nothing
    );
}

#[test]
fn a_transfer_on_the_creation_day_is_a_contribution() {
    let id = tx("first");
    let boxes = [new_keyword_box("viagem", "VIAGEM")];
    let t = transaction(&id, TODAY, dec!(-300), "PIX CAIXINHA VIAGEM");
    assert_eq!(
        recognize(&t, &[], &boxes, DEFAULT_DAY),
        one(
            Candidate::Contribution(box_id("viagem")),
            MatchKind::Keyword
        )
    );
}

#[test]
fn an_old_transfer_still_pays_a_fixed_bill_of_its_month() {
    let id = tx("old");
    let bills = [keyword_bill("aluguel", dec!(2000), 5, "ALUGUEL")];
    let boxes = [new_keyword_box("viagem", "VIAGEM")];
    let t = transaction(&id, date!(2026 - 11 - 05), dec!(-2000), "PIX ALUGUEL");
    assert_eq!(
        recognize(&t, &bills, &boxes, DEFAULT_DAY),
        one(Candidate::FixedBill(bill_id("aluguel")), MatchKind::Keyword)
    );
}

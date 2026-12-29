//! Sugestão de contas fixas (G6, SG1–SG7). Hoje é 20/12/2026: a janela vai
//! de 01/07/2026 até hoje.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{
    FixedBill, MatchKind, Recognition, SuggestedFixedBill, TransactionId, TransactionToMatch,
    recognize, suggest_fixed_bills,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

struct Spending {
    id: TransactionId,
    date: Date,
    amount: Decimal,
    description: String,
}

fn spending(id: &str, date: Date, amount: Decimal, description: &str) -> Spending {
    Spending {
        id: tx(id),
        date,
        amount,
        description: description.to_owned(),
    }
}

/// A mesma saída em cada data, com ids diferentes.
fn monthly(prefix: &str, dates: &[Date], amount: Decimal, description: &str) -> Vec<Spending> {
    dates
        .iter()
        .enumerate()
        .map(|(i, d)| spending(&format!("{prefix}{i}"), *d, amount, description))
        .collect()
}

fn suggest(list: &[Spending], bills: &[FixedBill]) -> Vec<SuggestedFixedBill> {
    let txs: Vec<TransactionToMatch<'_>> = list
        .iter()
        .map(|s| TransactionToMatch {
            transaction_id: &s.id,
            date: s.date,
            amount: brl(s.amount),
            description: &s.description,
        })
        .collect();
    suggest_fixed_bills(&txs, bills, TODAY)
}

const OCT_NOV_DEC: [Date; 3] = [
    date!(2026 - 10 - 20),
    date!(2026 - 11 - 19),
    date!(2026 - 12 - 18),
];

fn bill(id: &str, amount: Decimal, day: u8, keyword: Option<&str>) -> FixedBill {
    let mut d = bill_details(amount, day);
    d.match_keyword = keyword;
    FixedBill::register(bill_id(id), d, NOW).unwrap()
}

// ---- Três meses seguidos (G6, SG2) ----

#[test]
fn three_consecutive_months_make_a_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let got = suggest(&list, &[]);
    assert_eq!(got.len(), 1);
    let s = &got[0];
    assert_eq!(s.key, "LUZ ENEL");
    assert_eq!(s.description, "LUZ ENEL");
    assert_eq!(s.amount, brl(dec!(142.86)));
    assert_eq!(s.day, 18);
    assert_eq!(s.months, 3);
}

#[test]
fn two_months_are_not_enough() {
    let list = monthly(
        "t",
        &[date!(2026 - 11 - 19), date!(2026 - 12 - 18)],
        dec!(-142.86),
        "LUZ ENEL",
    );
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn a_missing_month_breaks_the_run() {
    let list = monthly(
        "t",
        &[
            date!(2026 - 09 - 20),
            date!(2026 - 10 - 20),
            date!(2026 - 12 - 18),
        ],
        dec!(-142.86),
        "LUZ ENEL",
    );
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn a_run_ending_last_month_is_suggested() {
    let list = monthly(
        "t",
        &[
            date!(2026 - 09 - 20),
            date!(2026 - 10 - 20),
            date!(2026 - 11 - 20),
        ],
        dec!(-50),
        "ACADEMIA",
    );
    let got = suggest(&list, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].months, 3);
}

#[test]
fn a_run_that_stopped_two_months_ago_is_not_suggested() {
    let list = monthly(
        "t",
        &[
            date!(2026 - 08 - 20),
            date!(2026 - 09 - 20),
            date!(2026 - 10 - 20),
        ],
        dec!(-50),
        "ACADEMIA",
    );
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn only_the_six_month_window_counts() {
    let dates = [
        date!(2026 - 06 - 20),
        date!(2026 - 07 - 20),
        date!(2026 - 08 - 20),
        date!(2026 - 09 - 20),
        date!(2026 - 10 - 20),
        date!(2026 - 11 - 20),
        date!(2026 - 12 - 20),
    ];
    let got = suggest(&monthly("t", &dates, dec!(-50), "ACADEMIA"), &[]);
    assert_eq!(got[0].months, 6);
}

#[test]
fn a_future_transaction_is_ignored() {
    let mut list = monthly("t", &OCT_NOV_DEC, dec!(-50), "ACADEMIA");
    list.push(spending("f", date!(2027 - 01 - 18), dec!(-999), "ACADEMIA"));
    let got = suggest(&list, &[]);
    assert_eq!(got[0].amount, brl(dec!(50)));
}

// ---- Valor e dia (SG5) ----

#[test]
fn ten_percent_off_still_counts() {
    let list = vec![
        spending("a", date!(2026 - 10 - 20), dec!(-90), "ACADEMIA"),
        spending("b", date!(2026 - 11 - 20), dec!(-110), "ACADEMIA"),
        spending("c", date!(2026 - 12 - 20), dec!(-100), "ACADEMIA"),
    ];
    assert_eq!(suggest(&list, &[]).len(), 1);
}

#[test]
fn eleven_percent_off_breaks_the_run() {
    let list = vec![
        spending("a", date!(2026 - 10 - 20), dec!(-100), "ACADEMIA"),
        spending("b", date!(2026 - 11 - 20), dec!(-111), "ACADEMIA"),
        spending("c", date!(2026 - 12 - 20), dec!(-100), "ACADEMIA"),
    ];
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn five_days_off_still_counts() {
    let list = monthly(
        "t",
        &[
            date!(2026 - 10 - 15),
            date!(2026 - 11 - 25),
            date!(2026 - 12 - 20),
        ],
        dec!(-100),
        "ACADEMIA",
    );
    assert_eq!(suggest(&list, &[]).len(), 1);
}

#[test]
fn six_days_off_breaks_the_run() {
    let list = monthly(
        "t",
        &[
            date!(2026 - 10 - 20),
            date!(2026 - 11 - 26),
            date!(2026 - 12 - 20),
        ],
        dec!(-100),
        "ACADEMIA",
    );
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn a_one_off_purchase_this_month_does_not_hide_the_pattern() {
    let mut list = monthly("t", &OCT_NOV_DEC, dec!(-100), "ACADEMIA");
    list.push(spending("x", date!(2026 - 12 - 19), dec!(-35), "ACADEMIA"));
    let got = suggest(&list, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].amount, brl(dec!(100)));
    assert_eq!(got[0].day, 18);
}

// ---- Quais transações contam (SG3) ----

#[test]
fn inflows_never_count() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(100), "SALARIO");
    assert!(suggest(&list, &[]).is_empty());
}

// ---- Descrição parecida (SG4) ----

#[test]
fn digits_accents_case_and_punctuation_do_not_split_a_pattern() {
    let list = vec![
        spending("a", date!(2026 - 10 - 20), dec!(-80), "Pagto Água 10/2026"),
        spending(
            "b",
            date!(2026 - 11 - 20),
            dec!(-80),
            "PAGTO AGUA - 11/2026",
        ),
        spending("c", date!(2026 - 12 - 20), dec!(-80), "pagto  água 12/2026"),
    ];
    let got = suggest(&list, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].key, "PAGTO AGUA");
    assert_eq!(got[0].description, "pagto  água 12/2026");
}

#[test]
fn different_descriptions_are_different_suggestions() {
    let mut list = monthly("a", &OCT_NOV_DEC, dec!(-80), "SABESP");
    list.extend(monthly("b", &OCT_NOV_DEC, dec!(-80), "ENEL"));
    assert_eq!(suggest(&list, &[]).len(), 2);
}

#[test]
fn a_description_with_only_digits_is_ignored() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-80), "123 456/78");
    assert!(suggest(&list, &[]).is_empty());
}

#[test]
fn a_long_description_is_cut_to_200_characters() {
    let long = "A".repeat(300);
    let got = suggest(&monthly("t", &OCT_NOV_DEC, dec!(-80), &long), &[]);
    assert_eq!(got[0].key.chars().count(), 200);
    assert_eq!(got[0].description.chars().count(), 200);
}

// ---- O que a sugestão mostra (SG6) ----

#[test]
fn suggestions_come_largest_first() {
    let mut list = monthly("a", &OCT_NOV_DEC, dec!(-80), "SABESP");
    list.extend(monthly("b", &OCT_NOV_DEC, dec!(-2000), "ALUGUEL"));
    list.extend(monthly("c", &OCT_NOV_DEC, dec!(-150), "ENEL"));
    let keys: Vec<String> = suggest(&list, &[]).into_iter().map(|s| s.key).collect();
    assert_eq!(keys, ["ALUGUEL", "ENEL", "SABESP"]);
}

#[test]
fn the_suggested_keyword_is_found_in_every_occurrence() {
    let list = vec![
        spending(
            "a",
            date!(2026 - 10 - 20),
            dec!(-80),
            "PAGTO ÁGUA 1234 SABESP",
        ),
        spending(
            "b",
            date!(2026 - 11 - 20),
            dec!(-80),
            "Pagto Água 5678 Sabesp",
        ),
        spending("c", date!(2026 - 12 - 20), dec!(-80), "PAGTO ÁGUA 9 SABESP"),
    ];
    let got = suggest(&list, &[]);
    let keyword = got[0].match_keyword.clone().unwrap();
    assert_eq!(keyword, "PAGTO ÁGUA");
    let registered = bill("agua", dec!(500), 1, Some(&keyword));
    for s in &list {
        let t = TransactionToMatch {
            transaction_id: &s.id,
            date: s.date,
            amount: brl(s.amount),
            description: &s.description,
        };
        let found = recognize(&t, std::slice::from_ref(&registered), &[], 10);
        assert!(
            matches!(
                found,
                Recognition::One {
                    how: MatchKind::Keyword,
                    ..
                }
            ),
            "{}",
            s.description
        );
    }
}

#[test]
fn the_suggested_keyword_respects_spaces_in_the_original_text() {
    let list = vec![
        spending("a", date!(2026 - 10 - 20), dec!(-80), "PAGTO ÁGUA 1 SABESP"),
        spending(
            "b",
            date!(2026 - 11 - 20),
            dec!(-80),
            "PAGTO  ÁGUA 2 SABESP",
        ),
        spending("c", date!(2026 - 12 - 20), dec!(-80), "PAGTO ÁGUA 3 SABESP"),
    ];
    let got = suggest(&list, &[]);
    assert_eq!(got[0].match_keyword.as_deref(), Some("PAGTO"));
}

#[test]
fn no_common_first_word_gives_no_keyword() {
    let list = vec![
        spending("a", date!(2026 - 10 - 20), dec!(-80), "AGUA SABESP"),
        spending("b", date!(2026 - 11 - 20), dec!(-80), "ÁGUA SABESP"),
        spending("c", date!(2026 - 12 - 20), dec!(-80), "AGUA SABESP"),
    ];
    let got = suggest(&list, &[]);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].match_keyword, None);
}

#[test]
fn the_suggested_keyword_fits_the_keyword_limit() {
    let words = vec!["PALAVRA"; 20].join(" ");
    let got = suggest(&monthly("t", &OCT_NOV_DEC, dec!(-80), &words), &[]);
    let keyword = got[0].match_keyword.clone().unwrap();
    assert!(keyword.chars().count() <= 64);
    assert!(words.contains(&keyword));
    bill("ok", dec!(80), 18, Some(&keyword));
}

// ---- Já coberta por uma conta (SG7) ----

#[test]
fn an_active_bill_with_the_keyword_hides_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let bills = [bill("luz", dec!(999), 1, Some("ENEL"))];
    assert!(suggest(&list, &bills).is_empty());
}

#[test]
fn an_active_bill_with_close_value_and_day_hides_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let bills = [bill("luz", dec!(140), 20, None)];
    assert!(suggest(&list, &bills).is_empty());
}

#[test]
fn a_bill_already_paid_this_month_still_hides_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let mut b = bill("luz", dec!(140), 20, None);
    b.mark_paid(december(), tx("other"), NOW).unwrap();
    assert!(suggest(&list, &[b]).is_empty());
}

#[test]
fn a_bill_that_holds_the_transaction_hides_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let mut b = bill("luz", dec!(999), 1, None);
    b.mark_paid(december(), tx("t2"), NOW).unwrap();
    assert!(suggest(&list, &[b]).is_empty());
}

#[test]
fn a_removed_bill_does_not_hide_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let mut b = bill("luz", dec!(140), 20, Some("ENEL"));
    b.remove(NOW).unwrap();
    assert_eq!(suggest(&list, &[b]).len(), 1);
}

#[test]
fn an_unrelated_bill_does_not_hide_the_suggestion() {
    let list = monthly("t", &OCT_NOV_DEC, dec!(-142.86), "LUZ ENEL");
    let bills = [bill("aluguel", dec!(2000), 5, Some("ALUGUEL"))];
    assert_eq!(suggest(&list, &bills).len(), 1);
}

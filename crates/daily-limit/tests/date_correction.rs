//! Reação de DailyLimit e SpendingCategory a TransactionDateCorrected (HR4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{
    CardId, DailyLimit, DailyLimitError, DailyLimitEvent, FixedBillId, Money, SpendingCategory,
    SpendingCategoryError, SpendingCategoryId, YearMonth, inbound::TransactionDateCorrected,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);
const YESTERDAY: Date = date!(2026 - 12 - 16);

fn corrected(id: &str, date: Date, amount: Decimal) -> TransactionDateCorrected {
    TransactionDateCorrected {
        transaction_id: tx_id(id),
        date,
        amount: brl(amount),
        category: "Mercado".into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
        card_id: None,
    }
}

fn spent(dl: &DailyLimit) -> Decimal {
    dl.today_limit().spent().amount()
}

// ---------- DailyLimit ----------

#[test]
fn a_compra_que_era_de_ontem_sai_do_gasto_de_hoje() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000)); // 200/dia
    dl.apply_transaction_imported(spend("t", TODAY, dec!(150)), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("u", TODAY, dec!(30)), NOW)
        .unwrap();
    dl.take_events();
    let event = corrected("t", YESTERDAY, dec!(-150));
    dl.apply_transaction_date_corrected(event.clone(), NOW)
        .unwrap();
    assert_eq!(spent(&dl), dec!(30));
    assert!(matches!(
        dl.take_events().as_slice(),
        [DailyLimitEvent::DailyLimitCalculated { .. }]
    ));

    dl.apply_transaction_date_corrected(event, NOW).unwrap();
    assert_eq!(spent(&dl), dec!(30));
    assert!(dl.take_events().is_empty(), "o mesmo evento duas vezes");
}

#[test]
fn a_compra_gravada_como_de_amanha_passa_a_contar_hoje() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("t", date!(2026 - 12 - 18), dec!(150)), NOW)
        .unwrap();
    assert_eq!(spent(&dl), dec!(0));
    dl.take_events();
    let event = corrected("t", TODAY, dec!(-150));
    dl.apply_transaction_date_corrected(event.clone(), NOW)
        .unwrap();
    assert_eq!(spent(&dl), dec!(150));
    assert!(
        dl.take_events()
            .iter()
            .any(|e| matches!(e, DailyLimitEvent::ExpenseDeducted { .. }))
    );
    dl.apply_transaction_date_corrected(event, NOW).unwrap();
    assert_eq!(spent(&dl), dec!(150));
    assert!(dl.take_events().is_empty());
}

#[test]
fn a_compra_gravada_no_mes_seguinte_conta_no_ultimo_dia_do_mes() {
    let last = date!(2026 - 12 - 31);
    let mut dl = daily_limit_with_balance(last, dec!(300));
    dl.apply_transaction_imported(spend("t", date!(2027 - 01 - 01), dec!(50)), NOW)
        .unwrap();
    let mut event = corrected("t", last, dec!(-50));
    event.card_id = Some(CardId::new("card").unwrap());
    dl.apply_transaction_date_corrected(event, NOW).unwrap();
    assert_eq!(spent(&dl), dec!(50));
}

#[test]
fn conta_fixa_paga_continua_fora_dos_gastos() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("luz").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(90)), 31, NOW)
        .unwrap();
    let tomorrow = date!(2026 - 12 - 18);
    dl.apply_transaction_imported(spend("t", tomorrow, dec!(90)), NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(bill, tx_id("t"), YearMonth::of(TODAY), NOW)
        .unwrap();
    dl.apply_transaction_date_corrected(corrected("t", TODAY, dec!(-90)), NOW)
        .unwrap();
    assert_eq!(spent(&dl), dec!(0));
}

#[test]
fn o_que_nao_e_gasto_nao_muda_o_limite() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.take_events();
    let mut internal = corrected("ted", TODAY, dec!(-500));
    internal.is_internal_transfer = true;
    for event in [
        internal,
        corrected("pix", TODAY, dec!(500)),
        corrected("velha", date!(2026 - 11 - 30), dec!(-500)),
    ] {
        dl.apply_transaction_date_corrected(event, NOW).unwrap();
    }
    assert_eq!(spent(&dl), dec!(0));
    assert!(dl.take_events().is_empty());
}

#[test]
fn outra_moeda_e_recusada() {
    let mut event = corrected("t", TODAY, dec!(-1));
    event.amount = Money::new(dec!(-1), "USD").unwrap();
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    assert_eq!(
        dl.apply_transaction_date_corrected(event.clone(), NOW),
        Err(DailyLimitError::CurrencyMismatch)
    );
    assert_eq!(
        category().apply_transaction_date_corrected(event, TODAY, NOW),
        Err(SpendingCategoryError::CurrencyMismatch)
    );
}

// ---------- SpendingCategory ----------

fn category() -> SpendingCategory {
    SpendingCategory::new(
        SpendingCategoryId::new("mercado").unwrap(),
        "Mercado",
        "BRL",
    )
    .unwrap()
}

fn totals(c: &SpendingCategory) -> [Decimal; 2] {
    [date!(2026 - 11 - 01), date!(2026 - 12 - 01)].map(|d| c.month_total(YearMonth::of(d)).amount())
}

#[test]
fn o_gasto_passa_para_o_mes_certo_uma_vez_so() {
    let mut c = category();
    c.apply_transaction_imported(spend("t", date!(2026 - 12 - 01), dec!(80)), TODAY, NOW)
        .unwrap();
    c.apply_transaction_imported(spend("u", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    let event = corrected("t", date!(2026 - 11 - 30), dec!(-80));
    for _ in 0..2 {
        c.apply_transaction_date_corrected(event.clone(), TODAY, NOW)
            .unwrap();
        assert_eq!(totals(&c), [dec!(80), dec!(30)]);
    }
}

#[test]
fn no_mesmo_mes_o_total_nao_muda() {
    let mut c = category();
    c.apply_transaction_imported(spend("t", TODAY, dec!(80)), TODAY, NOW)
        .unwrap();
    c.apply_transaction_date_corrected(corrected("t", YESTERDAY, dec!(-80)), TODAY, NOW)
        .unwrap();
    assert_eq!(totals(&c), [dec!(0), dec!(80)]);
}

#[test]
fn o_que_a_categoria_nao_contou_nao_entra() {
    let mut c = category();
    c.apply_transaction_date_corrected(corrected("t", TODAY, dec!(-80)), TODAY, NOW)
        .unwrap();
    assert_eq!(totals(&c), [dec!(0), dec!(0)]);
    let mut other = corrected("t", TODAY, dec!(-80));
    other.category = "Lazer".into();
    assert_eq!(
        c.apply_transaction_date_corrected(other, TODAY, NOW),
        Err(SpendingCategoryError::WrongCategory)
    );
}

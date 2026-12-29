//! Reação de DailyLimit e SpendingCategory a TransactionReclassified (D17).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{
    AccountKind, DailyLimitEvent, FixedBillId, SpendingCategory, SpendingCategoryError,
    SpendingCategoryEvent, SpendingCategoryId, inbound::TransactionReclassified,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn reclass(
    id: &str,
    date: Date,
    amount: Decimal,
    internal: bool,
    withdrawal: bool,
) -> TransactionReclassified {
    TransactionReclassified {
        transaction_id: tx_id(id),
        date,
        amount: brl(amount),
        category: "Mercado".into(),
        is_internal_transfer: internal,
        is_cash_withdrawal: withdrawal,
    }
}

fn remaining(dl: &daily_limit::DailyLimit) -> Decimal {
    dl.today_limit().remaining().amount()
}

// ---------- DailyLimit ----------

#[test]
fn gasto_que_virou_interno_deixa_de_reduzir_o_limite() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000)); // 200/dia
    dl.apply_transaction_imported(spend("ted", TODAY, dec!(500)), NOW)
        .unwrap();
    assert_eq!(remaining(&dl), dec!(-300));
    dl.take_events();

    dl.apply_transaction_reclassified(reclass("ted", TODAY, dec!(-500), true, false), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
    assert_eq!(remaining(&dl), dec!(200));
    assert!(matches!(
        dl.take_events().as_slice(),
        [DailyLimitEvent::DailyLimitCalculated { .. }]
    ));
}

#[test]
fn transferencia_que_deixou_de_ser_interna_volta_a_ser_gasto() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let mut ted = spend("ted", TODAY, dec!(500));
    ted.is_internal_transfer = true;
    dl.apply_transaction_imported(ted, NOW).unwrap();
    // O saldo já reflete a saída.
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2500)), NOW)
        .unwrap();

    dl.apply_transaction_reclassified(reclass("ted", TODAY, dec!(-500), false, false), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(500));
    assert_eq!(dl.today_limit().limit().amount(), dec!(200));
    assert_eq!(remaining(&dl), dec!(-300));
}

#[test]
fn saque_desmarcado_sai_da_carteira_e_vira_gasto() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let mut saque = spend("saque", TODAY, dec!(200));
    saque.is_internal_transfer = true;
    saque.is_cash_withdrawal = true;
    dl.apply_transaction_imported(saque, NOW).unwrap();
    assert_eq!(dl.wallet().amount(), dec!(200));

    dl.apply_transaction_reclassified(reclass("saque", TODAY, dec!(-200), false, false), NOW)
        .unwrap();
    assert_eq!(dl.wallet().amount(), dec!(0));
    assert_eq!(dl.today_limit().spent().amount(), dec!(200));
}

#[test]
fn gasto_que_virou_saque_vai_para_a_carteira() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("s", TODAY, dec!(200)), NOW)
        .unwrap();
    dl.apply_transaction_reclassified(reclass("s", TODAY, dec!(-200), true, true), NOW)
        .unwrap();
    assert_eq!(dl.wallet().amount(), dec!(200));
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

#[test]
fn mesma_reclassificacao_duas_vezes_muda_uma_vez() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let mut saque = spend("saque", TODAY, dec!(200));
    saque.is_internal_transfer = true;
    saque.is_cash_withdrawal = true;
    dl.apply_transaction_imported(saque, NOW).unwrap();
    let r = reclass("saque", TODAY, dec!(-200), false, false);
    dl.apply_transaction_reclassified(r.clone(), NOW).unwrap();
    dl.take_events();
    dl.apply_transaction_reclassified(r, NOW).unwrap();
    assert_eq!(dl.wallet().amount(), dec!(0));
    assert_eq!(dl.today_limit().spent().amount(), dec!(200));
    assert!(dl.take_events().is_empty());
}

#[test]
fn reclassificacao_que_chega_antes_da_importacao_vale_e_a_importacao_e_ignorada() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_reclassified(reclass("a", TODAY, dec!(-500), true, false), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("a", TODAY, dec!(500)), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));

    dl.apply_transaction_reclassified(reclass("b", TODAY, dec!(-80), false, false), NOW)
        .unwrap();
    let mut b = spend("b", TODAY, dec!(80));
    b.is_internal_transfer = true;
    dl.apply_transaction_imported(b, NOW).unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(80));
}

#[test]
fn transacao_de_outro_mes_nao_muda_nada() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_reclassified(
        reclass("x", date!(2026 - 11 - 30), dec!(-500), false, false),
        NOW,
    )
    .unwrap();
    assert_eq!(remaining(&dl), dec!(200));
    assert!(dl.take_events().is_empty());
}

#[test]
fn conta_fixa_paga_continua_fora_dos_gastos_mesmo_desmarcada_d15() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    let mut pagto = spend("pagto", TODAY, dec!(900));
    pagto.is_internal_transfer = true;
    dl.apply_transaction_imported(pagto, NOW).unwrap();
    dl.mark_fixed_bill_paid(bill, tx_id("pagto"), december(), NOW)
        .unwrap();

    dl.apply_transaction_reclassified(reclass("pagto", TODAY, dec!(-900), false, false), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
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

fn december_total(cat: &SpendingCategory) -> Decimal {
    cat.monthly_spending()
        .iter()
        .find(|m| m.month() == december())
        .map_or(dec!(0), |m| m.total().amount())
}

#[test]
fn gasto_que_virou_interno_sai_do_total_do_mes() {
    let mut cat = category();
    cat.apply_transaction_imported(spend("t", TODAY, dec!(500)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("u", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_reclassified(reclass("t", TODAY, dec!(-500), true, false), TODAY, NOW)
        .unwrap();
    assert_eq!(december_total(&cat), dec!(30));
}

#[test]
fn transferencia_que_deixou_de_ser_interna_entra_e_pode_gerar_desvio() {
    let mut cat = category();
    cat.apply_transaction_imported(spend("nov", date!(2026 - 11 - 10), dec!(100)), TODAY, NOW)
        .unwrap();
    let mut ted = spend("ted", TODAY, dec!(500));
    ted.is_internal_transfer = true;
    cat.apply_transaction_imported(ted, TODAY, NOW).unwrap();
    assert_eq!(december_total(&cat), dec!(0));
    cat.take_events();

    cat.apply_transaction_reclassified(reclass("ted", TODAY, dec!(-500), false, false), TODAY, NOW)
        .unwrap();
    assert_eq!(december_total(&cat), dec!(500));
    assert!(matches!(
        cat.take_events().as_slice(),
        [SpendingCategoryEvent::SpendingDeviationDetected { .. }]
    ));
}

#[test]
fn alerta_ja_emitido_nao_e_desfeito_d17() {
    let mut cat = category();
    cat.apply_transaction_imported(spend("nov", date!(2026 - 11 - 10), dec!(100)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("t", TODAY, dec!(500)), TODAY, NOW)
        .unwrap();
    assert_eq!(cat.deviations().len(), 1);
    cat.apply_transaction_reclassified(reclass("t", TODAY, dec!(-500), true, false), TODAY, NOW)
        .unwrap();
    assert_eq!(cat.deviations().len(), 1);
    assert_eq!(december_total(&cat), dec!(0));
}

#[test]
fn mesma_reclassificacao_duas_vezes_muda_o_total_uma_vez() {
    let mut cat = category();
    cat.apply_transaction_imported(spend("t", TODAY, dec!(500)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("u", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    let r = reclass("t", TODAY, dec!(-500), true, false);
    cat.apply_transaction_reclassified(r.clone(), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_reclassified(r, TODAY, NOW).unwrap();
    assert_eq!(december_total(&cat), dec!(30));
}

#[test]
fn reclassificacao_antes_da_importacao_vale_na_categoria() {
    let mut cat = category();
    cat.apply_transaction_reclassified(reclass("t", TODAY, dec!(-500), true, false), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("t", TODAY, dec!(500)), TODAY, NOW)
        .unwrap();
    assert_eq!(december_total(&cat), dec!(0));
}

#[test]
fn reclassificacao_de_outra_categoria_e_recusada() {
    let mut cat = category();
    let mut r = reclass("t", TODAY, dec!(-500), false, false);
    r.category = "Lazer".into();
    assert_eq!(
        cat.apply_transaction_reclassified(r, TODAY, NOW)
            .unwrap_err(),
        SpendingCategoryError::WrongCategory
    );
}

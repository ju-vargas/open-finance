//! O valor e o dia esperados aprendem com o depósito, na virada do mês (SL3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{DailyLimit, DailyLimitId, ExpectedIncomeId, YearMonth};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, Month, macros::date};

fn id() -> ExpectedIncomeId {
    ExpectedIncomeId::new("salario").unwrap()
}

fn december_salary(amount: Decimal, day: u8) -> DailyLimit {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 01), dec!(1000));
    dl.register_expected_income(id(), "Salário ACME", brl(amount), day, Some("ACME"), NOW)
        .unwrap();
    dl
}

fn deposit(dl: &mut DailyLimit, tx: &str, date: Date, amount: Decimal) {
    dl.apply_transaction_imported(income(tx, date, amount, "PIX RECEBIDO ACME LTDA"), NOW)
        .unwrap();
}

fn next(previous: &DailyLimit, month: YearMonth, first: Date) -> DailyLimit {
    DailyLimit::start_next(DailyLimitId::for_month(month), month, first, previous, NOW).unwrap()
}

fn january(previous: &DailyLimit) -> DailyLimit {
    next(
        previous,
        YearMonth::new(2027, Month::January),
        date!(2027 - 01 - 01),
    )
}

fn february(previous: &DailyLimit) -> DailyLimit {
    next(
        previous,
        YearMonth::new(2027, Month::February),
        date!(2027 - 02 - 01),
    )
}

fn expected(dl: &DailyLimit) -> (Decimal, u8, bool) {
    let income = dl.expected_income(&id()).unwrap();
    (income.amount().amount(), income.day(), income.received())
}

#[test]
fn um_deposito_menor_vira_o_valor_esperado_do_mes_seguinte() {
    let mut dec = december_salary(dec!(5000), 5);
    deposit(&mut dec, "d1", date!(2026 - 12 - 06), dec!(4800));
    assert_eq!(expected(&january(&dec)), (dec!(4800), 6, false));
}

#[test]
fn um_deposito_maior_so_conta_no_segundo_mes_seguido() {
    let mut dec = december_salary(dec!(5000), 5);
    deposit(&mut dec, "d1", date!(2026 - 12 - 05), dec!(5500));
    let mut jan = january(&dec);
    assert_eq!(expected(&jan).0, dec!(5000), "um mês maior não basta");
    deposit(&mut jan, "j1", date!(2027 - 01 - 05), dec!(5500));
    assert_eq!(expected(&february(&jan)).0, dec!(5500));
}

#[test]
fn um_mes_com_bonus_nao_aumenta_o_mes_seguinte() {
    let mut dec = december_salary(dec!(5000), 5);
    deposit(&mut dec, "d1", date!(2026 - 12 - 05), dec!(5000));
    let mut jan = january(&dec);
    deposit(&mut jan, "j1", date!(2027 - 01 - 05), dec!(9000));
    assert_eq!(expected(&february(&jan)).0, dec!(5000));
}

#[test]
fn receita_nao_recebida_fica_como_estava() {
    let dec = december_salary(dec!(5000), 5);
    assert_eq!(expected(&january(&dec)), (dec!(5000), 5, false));
}

#[test]
fn marcacao_a_mao_nao_ensina_nada() {
    let mut dec = december_salary(dec!(5000), 5);
    dec.mark_expected_income_received(id(), NOW).unwrap();
    assert_eq!(expected(&january(&dec)), (dec!(5000), 5, false));
}

#[test]
fn editar_a_receita_faz_do_valor_digitado_a_referencia() {
    let mut dec = december_salary(dec!(5000), 5);
    deposit(&mut dec, "d1", date!(2026 - 12 - 05), dec!(5000));
    let mut jan = january(&dec);
    jan.register_expected_income(id(), "Salário ACME", brl(dec!(6000)), 5, Some("ACME"), NOW)
        .unwrap();
    deposit(&mut jan, "j1", date!(2027 - 01 - 05), dec!(6000));
    assert_eq!(
        expected(&february(&jan)).0,
        dec!(6000),
        "o depósito de dezembro foi esquecido"
    );
}

#[test]
fn o_aprendizado_sobrevive_a_gravacao() {
    let mut dec = december_salary(dec!(5000), 5);
    deposit(&mut dec, "d1", date!(2026 - 12 - 05), dec!(5500));
    let restored = DailyLimit::restore(dec.snapshot()).unwrap();
    let mut jan = january(&restored);
    let restored = DailyLimit::restore(jan.snapshot()).unwrap();
    jan = restored;
    deposit(&mut jan, "j1", date!(2027 - 01 - 05), dec!(5500));
    let restored = DailyLimit::restore(jan.snapshot()).unwrap();
    assert_eq!(expected(&february(&restored)), (dec!(5500), 5, false));
}

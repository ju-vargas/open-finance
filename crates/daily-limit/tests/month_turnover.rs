//! Virada do mês (D9 e complemento).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{
    CardId, DailyLimit, DailyLimitError, DailyLimitId, ExpectedIncomeId, YearMonth,
    inbound::TransactionImported,
};
use rust_decimal_macros::dec;
use time::{Month, macros::date};

fn january() -> YearMonth {
    YearMonth::new(2027, Month::January)
}

fn december_with_everything() -> DailyLimit {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 17), dec!(3000));
    dl.update_card_open_bill(CardId::new("nubank").unwrap(), brl(dec!(400)), NOW)
        .unwrap();
    dl.adjust_wallet(brl(dec!(50)), NOW).unwrap();
    let salario = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(
        salario.clone(),
        "Salário",
        brl(dec!(5000)),
        5,
        Some("ACME"),
        NOW,
    )
    .unwrap();
    dl.mark_expected_income_received(salario, NOW).unwrap();
    dl.register_expected_income(
        ExpectedIncomeId::new("freela").unwrap(),
        "Freela",
        brl(dec!(800)),
        20,
        None,
        NOW,
    )
    .unwrap();
    dl.take_events();
    dl
}

#[test]
fn mes_novo_herda_saldos_faturas_carteira_e_receitas_a_receber() {
    let previous = december_with_everything();
    let mut next = DailyLimit::start_next(
        DailyLimitId::for_month(january()),
        january(),
        date!(2027 - 01 - 01),
        &previous,
        NOW,
    )
    .unwrap();

    // 3000 − 400 + 50
    assert_eq!(next.balance().amount(), dec!(2650));
    assert_eq!(next.wallet().amount(), dec!(50));
    let salario = next
        .expected_income(&ExpectedIncomeId::new("salario").unwrap())
        .unwrap();
    assert!(!salario.received(), "toda receita volta a ser a receber");
    assert_eq!(salario.match_keyword(), Some("ACME"));
    assert_eq!(salario.description(), "Salário");
    assert_eq!(next.pending_income().amount(), dec!(5800));
    // (2650 + 5800) / 35: até 4 de fevereiro
    assert_eq!(next.today_limit().limit().amount(), dec!(241.42));
    assert_eq!(next.today_limit().spent().amount(), dec!(0));
    assert_eq!(next.take_events().len(), 1);
}

#[test]
fn gastos_do_mes_anterior_nao_passam_para_o_novo() {
    let mut previous = december_with_everything();
    let gasto: TransactionImported = spend("t", date!(2026 - 12 - 17), dec!(100));
    previous
        .apply_transaction_imported(gasto.clone(), NOW)
        .unwrap();
    let mut next = DailyLimit::start_next(
        DailyLimitId::for_month(january()),
        january(),
        date!(2027 - 01 - 01),
        &previous,
        NOW,
    )
    .unwrap();
    assert_eq!(next.today_limit().spent().amount(), dec!(0));
    // A mesma transação entregue de novo ao mês novo é do mês passado: nada muda.
    next.apply_transaction_imported(gasto, NOW).unwrap();
    assert_eq!(next.today_limit().spent().amount(), dec!(0));
}

#[test]
fn anterior_precisa_ser_de_um_mes_anterior() {
    let previous = december_with_everything();
    let err = DailyLimit::start_next(
        DailyLimitId::for_month(december()),
        december(),
        date!(2026 - 12 - 20),
        &previous,
        NOW,
    )
    .unwrap_err();
    assert_eq!(err, DailyLimitError::DateOutsideMonth);
}

fn january_from(previous: &DailyLimit) -> DailyLimit {
    DailyLimit::start_next(
        DailyLimitId::for_month(january()),
        january(),
        date!(2027 - 01 - 01),
        previous,
        NOW,
    )
    .unwrap()
}

#[test]
fn contas_fixas_e_aportes_voltam_a_ser_a_pagar_no_mes_novo() {
    let mut previous = december_with_everything();
    let aluguel = daily_limit::FixedBillId::new("aluguel").unwrap();
    previous
        .register_fixed_bill(aluguel.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    previous
        .mark_fixed_bill_paid(aluguel, tx_id("pagto-aluguel"), december(), NOW)
        .unwrap();
    let viagem = daily_limit::SavingsBoxId::new("viagem").unwrap();
    previous
        .set_goal_contribution(viagem.clone(), brl(dec!(300)), NOW)
        .unwrap();
    previous
        .record_goal_contribution(viagem, tx_id("aporte"), brl(dec!(300)), december(), NOW)
        .unwrap();
    assert_eq!(previous.pending_fixed_bills().amount(), dec!(0));
    assert_eq!(previous.pending_goal_contributions().amount(), dec!(0));

    let next = january_from(&previous);
    assert_eq!(next.pending_fixed_bills().amount(), dec!(900));
    assert_eq!(next.pending_goal_contributions().amount(), dec!(300));
    // (2650 + 5800 − 900 − 300) / 35
    assert_eq!(next.today_limit().limit().amount(), dec!(207.14));
}

#[test]
fn saque_do_mes_anterior_desmarcado_no_mes_novo_sai_da_carteira() {
    let mut previous = december_with_everything();
    let mut saque = spend("saque", date!(2026 - 12 - 17), dec!(200));
    saque.is_internal_transfer = true;
    saque.is_cash_withdrawal = true;
    previous.apply_transaction_imported(saque, NOW).unwrap();
    assert_eq!(previous.wallet().amount(), dec!(250));

    let mut next = january_from(&previous);
    assert_eq!(next.wallet().amount(), dec!(250));
    next.apply_transaction_reclassified(
        daily_limit::inbound::TransactionReclassified {
            transaction_id: tx_id("saque"),
            date: date!(2026 - 12 - 17),
            amount: brl(dec!(-200)),
            category: "Saque".into(),
            is_internal_transfer: false,
            is_cash_withdrawal: false,
        },
        NOW,
    )
    .unwrap();
    assert_eq!(next.wallet().amount(), dec!(50));
    assert_eq!(
        next.today_limit().spent().amount(),
        dec!(0),
        "é gasto de dezembro"
    );
}

#[test]
fn conta_removida_e_caixinha_encerrada_nao_voltam_no_mes_novo_gw4() {
    let mut previous = december_with_everything();
    let aluguel = daily_limit::FixedBillId::new("aluguel").unwrap();
    previous
        .register_fixed_bill(aluguel.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    previous.remove_fixed_bill(aluguel, NOW).unwrap();
    let viagem = daily_limit::SavingsBoxId::new("viagem").unwrap();
    previous
        .set_goal_contribution(viagem.clone(), brl(dec!(300)), NOW)
        .unwrap();
    previous.remove_goal_contribution(viagem, NOW).unwrap();
    let next = january_from(&previous);
    assert!(next.snapshot().fixed_bills.is_empty());
    assert!(next.snapshot().goal_contributions.is_empty());
}

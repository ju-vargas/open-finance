//! Tradução dos eventos de Ingestion para a entrada do Daily Limit.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use app::{DailyLimitInbound, translate};
use common::*;
use ingestion::IngestionEvent;
use rust_decimal_macros::dec;

#[test]
fn saldo_de_conta_vira_saldo_com_o_tipo_da_conta() {
    let Some(DailyLimitInbound::AccountBalance {
        account_id,
        kind,
        balance,
    }) = translate(&balance_updated("c1", dec!(3000))).unwrap()
    else {
        panic!("tradução errada");
    };
    assert_eq!(account_id.as_str(), "c1");
    assert_eq!(kind, daily_limit::AccountKind::Checking);
    assert_eq!(balance.amount(), dec!(3000));
    assert_eq!(balance.currency().as_str(), "BRL");
}

#[test]
fn conta_poupanca_continua_poupanca() {
    let event = IngestionEvent::AccountBalanceUpdated {
        account_id: ingestion::AccountId::new("p").unwrap(),
        occurred_on: NOW,
        balance: ing_brl(dec!(10)),
        kind: ingestion::AccountKind::Savings,
    };
    assert!(matches!(
        translate(&event).unwrap(),
        Some(DailyLimitInbound::AccountBalance {
            kind: daily_limit::AccountKind::Savings,
            ..
        })
    ));
}

#[test]
fn fatura_do_cartao_vira_fatura_em_aberto() {
    let event = IngestionEvent::CardFetched {
        card_id: ingestion::CardId::new("nu").unwrap(),
        occurred_on: NOW,
        name: "Nubank".into(),
        open_bill: ing_brl(dec!(400)),
    };
    let Some(DailyLimitInbound::CardBill { card_id, open_bill }) = translate(&event).unwrap()
    else {
        panic!("tradução errada");
    };
    assert_eq!(card_id.as_str(), "nu");
    assert_eq!(open_bill.amount(), dec!(400));
}

#[test]
fn transacao_importada_leva_todos_os_campos() {
    let mut event = imported("t1", TODAY, dec!(-120.5), "Mercado");
    if let IngestionEvent::TransactionImported {
        is_internal_transfer,
        is_cash_withdrawal,
        ..
    } = &mut event
    {
        *is_internal_transfer = true;
        *is_cash_withdrawal = true;
    }
    let Some(DailyLimitInbound::Imported(tx)) = translate(&event).unwrap() else {
        panic!("tradução errada");
    };
    assert_eq!(tx.transaction_id.as_str(), "t1");
    assert_eq!(tx.date, TODAY);
    assert_eq!(tx.amount.amount(), dec!(-120.5));
    assert_eq!(tx.description, "COMPRA t1");
    assert_eq!(tx.category, "Mercado");
    assert!(tx.is_internal_transfer && tx.is_cash_withdrawal);
}

#[test]
fn reclassificacao_leva_data_valor_categoria_e_marcas() {
    let Some(DailyLimitInbound::Reclassified(r)) =
        translate(&reclassified("t1", TODAY, dec!(-500), true)).unwrap()
    else {
        panic!("tradução errada");
    };
    assert_eq!(r.transaction_id.as_str(), "t1");
    assert_eq!(r.amount.amount(), dec!(-500));
    assert_eq!(r.category, "Mercado");
    assert!(r.is_internal_transfer && !r.is_cash_withdrawal);
}

#[test]
fn gasto_em_dinheiro_vira_gasto_em_dinheiro() {
    let event = IngestionEvent::CashExpenseRecorded {
        cash_expense_id: ingestion::CashExpenseId::new("c1").unwrap(),
        occurred_on: NOW,
        date: TODAY,
        amount: ing_brl(dec!(30)),
        category: "Feira".into(),
    };
    let Some(DailyLimitInbound::CashExpense(cash)) = translate(&event).unwrap() else {
        panic!("tradução errada");
    };
    assert_eq!(cash.cash_expense_id.as_str(), "c1");
    assert_eq!(cash.amount.amount(), dec!(30));
    assert_eq!(cash.category, "Feira");
}

#[test]
fn posicao_de_investimento_nao_interessa_ao_daily_limit() {
    let event = IngestionEvent::InvestmentPositionUpdated {
        investment_position_id: ingestion::InvestmentPositionId::new("p").unwrap(),
        occurred_on: NOW,
        asset_name: "CDB".into(),
        ticker: String::new(),
        value: ing_brl(dec!(1000)),
        applied: Some(ing_brl(dec!(900))),
        asset_class: None,
    };
    assert!(translate(&event).unwrap().is_none());
}

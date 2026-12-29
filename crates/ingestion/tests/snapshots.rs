//! Snapshot e restauração dos Aggregates de Ingestion (P1).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use ingestion::{
    Account, AccountKind, AccountSnapshot, AssetClass, Card, CardId, CardSnapshot, CashExpense,
    CashExpenseId, CashExpenseSnapshot, Classification, FetchedPosition, IngestionError,
    InvestmentPosition, InvestmentPositionId, InvestmentPositionSnapshot, NewCashExpense,
    Transaction,
};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

fn withdrawal() -> Transaction {
    let mut new = new_tx("saque", account("c"), TODAY, dec!(-200), "SAQUE 24H");
    new.counterparty_is_self = Some(true);
    Transaction::import(
        new,
        Classification {
            is_internal_transfer: true,
            is_cash_withdrawal: true,
        },
        NOW,
    )
    .unwrap()
}

#[test]
fn transacao_restaurada_e_igual_e_se_comporta_igual() {
    let mut original = withdrawal();
    original.take_events();
    let mut restored = Transaction::restore(original.snapshot()).unwrap();

    assert_eq!(restored.snapshot(), original.snapshot());
    assert_eq!(restored.hash(), original.hash());
    assert_eq!(restored.counterparty_is_self(), Some(true));
    assert!(
        restored.take_events().is_empty(),
        "restaurar não levanta evento"
    );
    assert_eq!(restored.version(), 0, "a versão é do repositório");

    original.correct_internal_transfer(false, NOW).unwrap();
    restored.correct_internal_transfer(false, NOW).unwrap();
    assert_eq!(restored.take_events(), original.take_events());
}

#[test]
fn transacao_restaurada_passa_pelas_validacoes() {
    let mut s = withdrawal().snapshot();
    s.is_internal_transfer = false;
    assert_eq!(
        Transaction::restore(s).unwrap_err(),
        IngestionError::InvalidClassification
    );

    let mut s = withdrawal().snapshot();
    s.description = "SAQUE\u{1b}[2J".into();
    assert_eq!(
        Transaction::restore(s).unwrap_err(),
        IngestionError::InvalidText
    );
}

#[test]
fn versao_e_definida_pelo_repositorio() {
    let mut tx = Transaction::restore(withdrawal().snapshot()).unwrap();
    tx.set_version(7);
    assert_eq!(tx.version(), 7);
}

#[test]
fn gasto_em_dinheiro_restaurado_e_igual() {
    let new = NewCashExpense {
        cash_expense_id: CashExpenseId::new("c1").unwrap(),
        date: TODAY,
        amount: brl(dec!(30)),
        description: "Feira".into(),
        category: "Mercado".into(),
    };
    let original = CashExpense::record(new, TODAY, NOW).unwrap();
    let mut restored = CashExpense::restore(original.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), original.snapshot());
    assert!(restored.take_events().is_empty());

    let mut bad: CashExpenseSnapshot = original.snapshot();
    bad.amount = brl(dec!(0));
    assert_eq!(
        CashExpense::restore(bad).unwrap_err(),
        IngestionError::NonPositiveAmount
    );
}

#[test]
fn conta_restaurada_guarda_saldo_e_tipo() {
    let original = Account::fetched(
        ingestion::AccountId::new("c").unwrap(),
        "Conta",
        AccountKind::Savings,
        brl(dec!(1234.56)),
        NOW,
    )
    .unwrap();
    let s: AccountSnapshot = original.snapshot();
    let mut restored = Account::restore(s.clone()).unwrap();
    assert_eq!(restored.snapshot(), s);
    assert!(restored.take_events().is_empty());
    restored
        .update_from_source("Conta", AccountKind::Savings, brl(dec!(1234.56)), NOW)
        .unwrap();
    assert!(restored.take_events().is_empty(), "nada mudou");
}

#[test]
fn cartao_restaurado_guarda_a_fatura() {
    let original =
        Card::fetched(CardId::new("nu").unwrap(), "Nubank", brl(dec!(-15)), NOW).unwrap();
    let s: CardSnapshot = original.snapshot();
    let mut restored = Card::restore(s.clone()).unwrap();
    assert_eq!(restored.snapshot(), s);
    restored
        .update_from_source("Nubank", brl(dec!(-15)), NOW)
        .unwrap();
    assert!(restored.take_events().is_empty());
}

#[test]
fn posicao_zerada_restaurada_nao_e_zerada_de_novo() {
    let mut original = InvestmentPosition::fetched(
        InvestmentPositionId::new("p").unwrap(),
        "Tesouro Selic",
        "",
        dec!(1.5),
        brl(dec!(20000)),
        NOW,
    )
    .unwrap();
    for day in [
        date!(2026 - 12 - 17),
        date!(2026 - 12 - 18),
        date!(2026 - 12 - 19),
    ] {
        original.mark_missing(day, NOW);
    }
    let s: InvestmentPositionSnapshot = original.snapshot();
    let mut restored = InvestmentPosition::restore(s.clone()).unwrap();
    assert_eq!(restored.snapshot(), s);
    assert!(restored.take_events().is_empty());
    restored.mark_missing(date!(2026 - 12 - 20), NOW);
    assert!(restored.take_events().is_empty());

    let mut bad = s;
    bad.quantity = dec!(-1);
    assert!(InvestmentPosition::restore(bad).is_err());
}

#[test]
fn os_dias_em_falta_sobrevivem_a_gravacao_cx1() {
    let mut original = InvestmentPosition::fetched(
        InvestmentPositionId::new("p").unwrap(),
        "Caixinha",
        "",
        dec!(1),
        brl(dec!(800)),
        NOW,
    )
    .unwrap();
    original.mark_missing(date!(2026 - 12 - 17), NOW);
    original.mark_missing(date!(2026 - 12 - 18), NOW);
    let mut restored = InvestmentPosition::restore(original.snapshot()).unwrap();
    restored.mark_missing(date!(2026 - 12 - 18), NOW);
    assert!(
        restored.take_events().is_empty(),
        "o mesmo dia não conta de novo"
    );
    restored.mark_missing(date!(2026 - 12 - 19), NOW);
    assert_eq!(restored.take_events().len(), 1, "terceiro dia");
}

#[test]
fn dias_em_falta_invalidos_sao_recusados_na_leitura_cx1() {
    let mut s = InvestmentPosition::fetched(
        InvestmentPositionId::new("p").unwrap(),
        "Caixinha",
        "",
        dec!(1),
        brl(dec!(800)),
        NOW,
    )
    .unwrap()
    .snapshot();
    s.missing_days = 1;
    assert!(
        InvestmentPosition::restore(s.clone()).is_err(),
        "sem o último dia"
    );
    s.last_missing_day = Some(date!(2026 - 12 - 17));
    s.missing_days = 3;
    assert!(
        InvestmentPosition::restore(s).is_err(),
        "3 dias e não zerada"
    );
}

#[test]
fn o_valor_aplicado_volta_da_gravacao_e_linha_antiga_usa_o_saldo_cx6() {
    let original = InvestmentPosition::fetched_from(
        InvestmentPositionId::new("p").unwrap(),
        &FetchedPosition {
            asset_name: "CDB",
            ticker: "",
            quantity: dec!(1),
            value: brl(dec!(1050)),
            applied: Some(brl(dec!(1000))),
            asset_class: None,
        },
        NOW,
    )
    .unwrap();
    let s = original.snapshot();
    let restored = InvestmentPosition::restore(s.clone()).unwrap();
    assert_eq!(restored.applied().amount(), dec!(1000));

    let mut old = s;
    old.applied = None;
    assert_eq!(
        InvestmentPosition::restore(old.clone())
            .unwrap()
            .applied()
            .amount(),
        dec!(1050)
    );
    old.applied = Some(brl(dec!(-1)));
    assert!(InvestmentPosition::restore(old).is_err());
}

#[test]
fn the_class_survives_the_snapshot_and_an_old_row_has_none_ac5() {
    let original = InvestmentPosition::fetched_from(
        InvestmentPositionId::new("p").unwrap(),
        &FetchedPosition {
            asset_name: "FII Teste",
            ticker: "TEST11",
            quantity: dec!(1),
            value: brl(dec!(100)),
            applied: None,
            asset_class: Some(AssetClass::RealEstateFund),
        },
        NOW,
    )
    .unwrap();
    let mut s = original.snapshot();
    let restored = InvestmentPosition::restore(s.clone()).unwrap();
    assert_eq!(restored.asset_class(), Some(AssetClass::RealEstateFund));
    s.asset_class = None;
    assert_eq!(InvestmentPosition::restore(s).unwrap().asset_class(), None);
}

//! A palavra-chave da receita casa com o nome de quem pagou (CP3, CP4).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::inbound::{CounterpartyIdentified, TransactionImported};
use daily_limit::{DailyLimit, DailyLimitError, ExpectedIncomeId, income_deposits};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 22);

fn id(name: &str) -> ExpectedIncomeId {
    ExpectedIncomeId::new(name).unwrap()
}

/// Valor e dia longe da TED: só a palavra-chave pode casar.
fn salary() -> DailyLimit {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.register_expected_income(
        id("salario"),
        "Salário",
        brl(dec!(9000)),
        20,
        Some("acme"),
        NOW,
    )
    .unwrap();
    dl
}

fn received(dl: &DailyLimit) -> bool {
    dl.expected_income(&id("salario")).unwrap().received()
}

fn ted(name: Option<&str>) -> TransactionImported {
    let mut t = income("ted", date!(2026 - 12 - 02), dec!(5000), "TED RECEBIDA");
    t.counterparty_name = name.map(str::to_owned);
    t
}

fn identified(name: &str) -> CounterpartyIdentified {
    CounterpartyIdentified {
        transaction_id: tx_id("ted"),
        date: date!(2026 - 12 - 02),
        amount: brl(dec!(5000)),
        description: "TED RECEBIDA".into(),
        category: "Renda".into(),
        counterparty_name: name.into(),
        is_internal_transfer: false,
        is_cash_withdrawal: false,
    }
}

#[test]
fn a_palavra_chave_casa_com_o_nome_de_quem_pagou_cp3() {
    let mut dl = salary();
    dl.apply_transaction_imported(ted(Some("Acme Ltda")), NOW)
        .unwrap();
    assert!(received(&dl));
}

#[test]
fn sem_o_nome_a_ted_generica_nao_casa_cp3() {
    let mut dl = salary();
    dl.apply_transaction_imported(ted(None), NOW).unwrap();
    assert!(!received(&dl));
    let mut dl = salary();
    dl.apply_transaction_imported(ted(Some("OUTRA EMPRESA")), NOW)
        .unwrap();
    assert!(!received(&dl));
}

#[test]
fn descricao_e_nome_sao_comparados_separadamente_cp3() {
    // "AC" no fim da descrição e "ME" no começo do nome não formam "ACME".
    let mut dl = salary();
    let mut t = income("ted", date!(2026 - 12 - 02), dec!(5000), "TED RECEBIDA AC");
    t.counterparty_name = Some("ME LTDA".into());
    dl.apply_transaction_imported(t, NOW).unwrap();
    assert!(!received(&dl));
}

#[test]
fn o_cadastro_acha_a_ted_ja_importada_pelo_nome_cp3() {
    let mut dl = salary();
    dl.recognize_imported_income(&id("salario"), vec![ted(Some("ACME LTDA"))], NOW)
        .unwrap();
    assert!(received(&dl));
}

#[test]
fn a_busca_do_salario_acha_a_ted_pelo_nome_cp3() {
    let found = income_deposits(
        "Acme",
        &[ted(Some("ACME LTDA")), ted(None)],
        TODAY,
        brl(dec!(1)).currency(),
    );
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].counterparty_name.as_deref(), Some("ACME LTDA"));
}

#[test]
fn o_nome_identificado_depois_marca_a_receita_uma_vez_cp4() {
    let mut dl = salary();
    dl.apply_transaction_imported(ted(None), NOW).unwrap();
    assert!(!received(&dl));

    dl.apply_counterparty_identified(identified("ACME LTDA"), NOW)
        .unwrap();
    assert!(received(&dl));
    let income = dl.expected_income(&id("salario")).unwrap().clone();

    let version_events = dl.take_events().len();
    assert!(version_events > 0);
    dl.apply_counterparty_identified(identified("ACME LTDA"), NOW)
        .unwrap();
    assert!(
        dl.take_events().is_empty(),
        "o mesmo evento de novo não muda nada"
    );
    assert_eq!(dl.expected_income(&id("salario")).unwrap(), &income);
}

#[test]
fn o_nome_identificado_nao_lanca_gasto_nem_mexe_na_carteira_cp4() {
    let mut dl = salary();
    dl.apply_transaction_imported(ted(None), NOW).unwrap();
    let wallet = dl.wallet();
    let spent = dl.today_limit().spent();
    let mut out = identified("ACME LTDA");
    out.amount = brl(dec!(-5000));
    dl.apply_counterparty_identified(out, NOW).unwrap();
    assert!(!received(&dl), "saída não é receita");
    assert_eq!(dl.wallet(), wallet);
    assert_eq!(dl.today_limit().spent(), spent);
}

#[test]
fn transferencia_interna_ou_saque_nao_viram_receita_pelo_nome_cp4() {
    for (internal, withdrawal) in [(true, false), (true, true)] {
        let mut dl = salary();
        let mut e = identified("ACME LTDA");
        e.is_internal_transfer = internal;
        e.is_cash_withdrawal = withdrawal;
        dl.apply_counterparty_identified(e, NOW).unwrap();
        assert!(!received(&dl));
    }
}

#[test]
fn nome_identificado_de_outro_mes_nao_marca_receita_cp4() {
    let mut dl = salary();
    let mut e = identified("ACME LTDA");
    e.date = date!(2026 - 11 - 28);
    dl.apply_counterparty_identified(e, NOW).unwrap();
    assert!(!received(&dl));
}

#[test]
fn nome_identificado_em_outra_moeda_e_recusado_cp4() {
    let mut dl = salary();
    let mut e = identified("ACME LTDA");
    e.amount = daily_limit::Money::new(dec!(5000), "USD").unwrap();
    assert_eq!(
        dl.apply_counterparty_identified(e, NOW).unwrap_err(),
        DailyLimitError::CurrencyMismatch
    );
}

#[test]
fn o_debug_das_entradas_nao_mostra_o_nome_cp4() {
    let text = format!("{:?} {:?}", ted(Some("ACME LTDA")), identified("ACME LTDA"));
    assert!(!text.contains("ACME"), "{text}");
}

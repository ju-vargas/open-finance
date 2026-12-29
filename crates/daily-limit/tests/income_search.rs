//! Os depósitos de uma empresa pelo nome, para montar as receitas (SL1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::inbound::TransactionImported;
use daily_limit::income_deposits;
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 10);

fn brl_currency() -> daily_limit::Currency {
    brl(dec!(1)).currency()
}

fn ids(found: &[TransactionImported]) -> Vec<&str> {
    found.iter().map(|t| t.transaction_id.as_str()).collect()
}

fn history() -> Vec<TransactionImported> {
    vec![
        income(
            "o1",
            date!(2026 - 10 - 05),
            dec!(2000),
            "PIX RECEBIDO ACME LTDA",
        ),
        income(
            "o2",
            date!(2026 - 10 - 20),
            dec!(3000),
            "PIX RECEBIDO ACME LTDA",
        ),
        income(
            "n2",
            date!(2026 - 11 - 20),
            dec!(3100),
            "Pix recebido Acme Ltda",
        ),
        income(
            "n1",
            date!(2026 - 11 - 05),
            dec!(2100),
            "PIX RECEBIDO ACME LTDA",
        ),
        income(
            "d1",
            date!(2026 - 12 - 05),
            dec!(2200),
            "PIX RECEBIDO ACME LTDA",
        ),
        income("x", date!(2026 - 11 - 10), dec!(500), "PIX RECEBIDO FULANO"),
    ]
}

#[test]
fn acha_as_partes_do_mes_anterior_em_ordem_de_data() {
    let found = income_deposits("acme", &history(), TODAY, brl_currency());
    assert_eq!(ids(&found), ["n1", "n2"]);
}

#[test]
fn sem_deposito_no_mes_anterior_usa_o_mais_recente_antes_dele() {
    let mut txs = history();
    txs.retain(|t| !t.transaction_id.as_str().starts_with('n'));
    assert_eq!(
        ids(&income_deposits("ACME", &txs, TODAY, brl_currency())),
        ["o1", "o2"]
    );
}

#[test]
fn so_no_mes_atual_usa_o_mes_atual() {
    let txs = vec![income("d1", date!(2026 - 12 - 05), dec!(2200), "PIX ACME")];
    assert_eq!(
        ids(&income_deposits("ACME", &txs, TODAY, brl_currency())),
        ["d1"]
    );
}

#[test]
fn ignora_saidas_transferencias_saques_outra_moeda_e_o_futuro() {
    let mut out = income("s", date!(2026 - 11 - 06), dec!(-100), "PIX ENVIADO ACME");
    out.amount = brl(dec!(-100));
    let mut internal = income("i", date!(2026 - 11 - 07), dec!(100), "TED ACME");
    internal.is_internal_transfer = true;
    let mut withdrawal = income("w", date!(2026 - 11 - 08), dec!(100), "SAQUE ACME");
    withdrawal.is_cash_withdrawal = true;
    let mut usd = income("u", date!(2026 - 11 - 09), dec!(100), "ACME US");
    usd.amount = daily_limit::Money::new(dec!(100), "USD").unwrap();
    let future = income("f", date!(2026 - 12 - 20), dec!(100), "PIX ACME");
    let txs = vec![out, internal, withdrawal, usd, future];
    assert!(income_deposits("ACME", &txs, TODAY, brl_currency()).is_empty());
}

#[test]
fn nome_vazio_nao_acha_nada() {
    assert!(income_deposits("  ", &history(), TODAY, brl_currency()).is_empty());
}

#[test]
fn nome_desconhecido_nao_acha_nada() {
    assert!(income_deposits("OUTRA", &history(), TODAY, brl_currency()).is_empty());
}

//! Value Objects próprios de Ingestion: Money e identidades.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use ingestion::{AccountId, InvestmentPositionId, Money, MoneyError, TransactionId};
use rust_decimal_macros::dec;

#[test]
fn money_tem_valor_e_moeda_iso_de_tres_letras() {
    let m = Money::new(dec!(10.5), "BRL").unwrap();
    assert_eq!(m.amount(), dec!(10.5));
    assert_eq!(m.currency().as_str(), "BRL");
}

#[test]
fn moeda_invalida_e_recusada() {
    for bad in ["", "BR", "brl", "BRLL", "R$1"] {
        assert_eq!(
            Money::new(dec!(1), bad),
            Err(MoneyError::InvalidCurrency),
            "{bad}"
        );
    }
}

#[test]
fn somar_moedas_diferentes_e_recusado() {
    let brl = Money::new(dec!(1), "BRL").unwrap();
    let usd = Money::new(dec!(1), "USD").unwrap();
    assert_eq!(brl.checked_add(usd), Err(MoneyError::CurrencyMismatch));
}

#[test]
fn negar_troca_o_sinal() {
    let m = Money::new(dec!(-50), "BRL").unwrap();
    assert_eq!(m.negated().amount(), dec!(50));
    assert!(m.is_negative());
    assert!(m.negated().is_positive());
}

#[test]
fn identificadores_vazios_longos_ou_com_controle_sao_recusados() {
    assert!(TransactionId::new("").is_err());
    assert!(TransactionId::new("   ").is_err());
    assert!(AccountId::new(&"x".repeat(129)).is_err());
    assert!(InvestmentPositionId::new("a\u{0}b").is_err());
    assert_eq!(AccountId::new("conta-1").unwrap().as_str(), "conta-1");
}

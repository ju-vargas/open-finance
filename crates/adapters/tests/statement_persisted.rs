//! A data dos dados do banco (EX3) e as parcelas futuras (PI1) sobrevivem a
//! fechar o app.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::ConnectionSettings;
use common::*;
use ingestion::{Card, CardId, CardRepository, FutureInstallment};
use rust_decimal_macros::dec;
use time::macros::{date, datetime};

#[test]
fn a_data_do_banco_e_guardada() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("financas.db");
    let at = datetime!(2026-12-17 10:05:07 UTC);
    {
        let store = open(&path);
        assert_eq!(store.bank_updated_at().unwrap(), None);
        store.set_bank_updated_at(at).unwrap();
        assert!(store.open_finance_connections().unwrap().is_empty());
    }
    assert_eq!(open(&path).bank_updated_at().unwrap(), Some(at));
}

#[test]
fn as_parcelas_futuras_do_cartao_sao_guardadas() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("financas.db");
    let installment = FutureInstallment::new(
        date!(2027 - 01 - 10),
        ing_brl(dec!(-50)),
        "TENIS 2/3",
        "Vestuário",
    )
    .unwrap();
    {
        let store = open(&path);
        for (id, list) in [("a", vec![installment.clone()]), ("b", vec![])] {
            let id = CardId::new(id).unwrap();
            let mut card = Card::fetched(id, "Cartão", ing_brl(dec!(400)), NOW).unwrap();
            card.replace_future_installments(list);
            CardRepository::add(&store, &mut card).unwrap();
        }
    }
    let mut cards = open(&path).all_cards().unwrap();
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].future_installments(), [installment]);
    assert!(cards[1].future_installments().is_empty());

    // A versão lida vale para a gravação seguinte.
    cards[0].replace_future_installments(vec![]);
    CardRepository::save(&open(&path), &mut cards[0]).unwrap();
    assert!(
        open(&path).all_cards().unwrap()[0]
            .future_installments()
            .is_empty()
    );
}

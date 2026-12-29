//! Aggregates Account, Card e InvestmentPosition (I2, D11, I7).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{
    Account, AccountId, AccountKind, AccountRepository, AssetClass, Card, CardId, CardRepository,
    FetchedPosition, IngestionError, IngestionEvent, InvestmentPosition, InvestmentPositionId,
    InvestmentPositionRepository, Money, RepositoryError, in_memory::InMemoryIngestionStore,
};
use rust_decimal_macros::dec;

fn acc_id() -> AccountId {
    AccountId::new("conta").unwrap()
}

fn card_id() -> CardId {
    CardId::new("cartao").unwrap()
}

fn pos_id() -> InvestmentPositionId {
    InvestmentPositionId::new("cdb-1").unwrap()
}

// ---------- Account ----------

#[test]
fn conta_nova_levanta_account_balance_updated_com_saldo_e_tipo() {
    let mut acc = Account::fetched(
        acc_id(),
        "Nubank",
        AccountKind::Checking,
        brl(dec!(3000)),
        NOW,
    )
    .unwrap();
    assert_eq!(acc.version(), 0);
    assert!(matches!(
        acc.take_events().as_slice(),
        [IngestionEvent::AccountBalanceUpdated { balance, kind: AccountKind::Checking, .. }]
            if balance.amount() == dec!(3000)
    ));
}

#[test]
fn conta_so_levanta_evento_quando_saldo_ou_tipo_mudam_i7() {
    let mut acc = Account::fetched(
        acc_id(),
        "Nubank",
        AccountKind::Checking,
        brl(dec!(3000)),
        NOW,
    )
    .unwrap();
    acc.take_events();

    acc.update_from_source("Nubank", AccountKind::Checking, brl(dec!(3000)), NOW)
        .unwrap();
    assert!(acc.take_events().is_empty());

    acc.update_from_source("Nubank PF", AccountKind::Checking, brl(dec!(3000)), NOW)
        .unwrap();
    assert!(acc.take_events().is_empty(), "só o nome mudou");
    assert_eq!(acc.name(), "Nubank PF");

    acc.update_from_source("Nubank PF", AccountKind::Checking, brl(dec!(2950)), NOW)
        .unwrap();
    assert_eq!(acc.take_events().len(), 1);

    acc.update_from_source("Nubank PF", AccountKind::Savings, brl(dec!(2950)), NOW)
        .unwrap();
    assert_eq!(acc.take_events().len(), 1);
}

#[test]
fn conta_recusa_nome_invalido_e_moeda_diferente() {
    assert_eq!(
        Account::fetched(acc_id(), "", AccountKind::Checking, brl(dec!(1)), NOW).unwrap_err(),
        IngestionError::InvalidText
    );
    let mut acc =
        Account::fetched(acc_id(), "N", AccountKind::Checking, brl(dec!(1)), NOW).unwrap();
    let usd = Money::new(dec!(1), "USD").unwrap();
    assert_eq!(
        acc.update_from_source("N", AccountKind::Checking, usd, NOW)
            .unwrap_err(),
        IngestionError::CurrencyMismatch
    );
}

// ---------- Card ----------

#[test]
fn cartao_novo_levanta_card_fetched_com_a_fatura_em_aberto_d11() {
    let mut card = Card::fetched(card_id(), "Nubank Visa", brl(dec!(850)), NOW).unwrap();
    assert!(matches!(
        card.take_events().as_slice(),
        [IngestionEvent::CardFetched { name, open_bill, .. }]
            if name == "Nubank Visa" && open_bill.amount() == dec!(850)
    ));
}

#[test]
fn cartao_so_levanta_evento_quando_algo_muda() {
    let mut card = Card::fetched(card_id(), "Visa", brl(dec!(850)), NOW).unwrap();
    card.take_events();
    card.update_from_source("Visa", brl(dec!(850)), NOW)
        .unwrap();
    assert!(card.take_events().is_empty());
    card.update_from_source("Visa", brl(dec!(900)), NOW)
        .unwrap();
    assert_eq!(card.take_events().len(), 1);
    card.update_from_source("Visa Gold", brl(dec!(900)), NOW)
        .unwrap();
    assert_eq!(card.take_events().len(), 1);
}

#[test]
fn fatura_negativa_e_aceita_pagamento_a_mais() {
    assert!(Card::fetched(card_id(), "Visa", brl(dec!(-20)), NOW).is_ok());
}

// ---------- InvestmentPosition ----------

#[test]
fn posicao_nova_levanta_investment_position_updated() {
    let mut pos =
        InvestmentPosition::fetched(pos_id(), "CDB Banco X", "", dec!(1), brl(dec!(5000)), NOW)
            .unwrap();
    assert!(matches!(
        pos.take_events().as_slice(),
        [IngestionEvent::InvestmentPositionUpdated { asset_name, ticker, value, .. }]
            if asset_name == "CDB Banco X" && ticker.is_empty() && value.amount() == dec!(5000)
    ));
}

#[test]
fn posicao_so_levanta_evento_quando_o_valor_ou_o_ativo_mudam() {
    let mut pos =
        InvestmentPosition::fetched(pos_id(), "Itaú", "ITUB4", dec!(100), brl(dec!(3500)), NOW)
            .unwrap();
    pos.take_events();
    pos.update_from_source("Itaú", "ITUB4", dec!(100), brl(dec!(3500)), NOW)
        .unwrap();
    assert!(pos.take_events().is_empty());
    pos.update_from_source("Itaú", "ITUB4", dec!(100), brl(dec!(3600)), NOW)
        .unwrap();
    assert_eq!(pos.take_events().len(), 1);
}

fn itau() -> InvestmentPosition {
    let mut pos =
        InvestmentPosition::fetched(pos_id(), "Itaú", "ITUB4", dec!(100), brl(dec!(3500)), NOW)
            .unwrap();
    pos.take_events();
    pos
}

const DAY_1: time::Date = time::macros::date!(2026 - 12 - 17);
const DAY_2: time::Date = time::macros::date!(2026 - 12 - 18);
const DAY_3: time::Date = time::macros::date!(2026 - 12 - 19);

#[test]
fn posicao_que_falta_em_dois_dias_nao_e_zerada_cx1() {
    let mut pos = itau();
    pos.mark_missing(DAY_1, NOW);
    pos.mark_missing(DAY_2, NOW);
    assert!(pos.take_events().is_empty());
    assert_eq!(pos.value().amount(), dec!(3500), "mantém o último valor");
    assert_eq!(pos.quantity(), dec!(100));
}

#[test]
fn posicao_que_falta_no_terceiro_dia_vira_zero_uma_vez_so_cx1() {
    let mut pos = itau();
    for day in [DAY_1, DAY_2, DAY_3] {
        pos.mark_missing(day, NOW);
    }
    assert!(matches!(
        pos.take_events().as_slice(),
        [IngestionEvent::InvestmentPositionUpdated { value, .. }] if value.amount() == dec!(0)
    ));
    assert_eq!(pos.quantity(), dec!(0));
    pos.mark_missing(time::macros::date!(2026 - 12 - 20), NOW);
    assert!(pos.take_events().is_empty());
}

#[test]
fn faltar_varias_vezes_no_mesmo_dia_conta_um_dia_cx1() {
    let mut pos = itau();
    for _ in 0..5 {
        pos.mark_missing(DAY_1, NOW);
    }
    pos.mark_missing(DAY_2, NOW);
    assert!(pos.take_events().is_empty());
    assert_eq!(pos.value().amount(), dec!(3500));
}

#[test]
fn posicao_que_volta_recomeca_a_contagem_cx1() {
    let mut pos = itau();
    pos.mark_missing(DAY_1, NOW);
    pos.mark_missing(DAY_2, NOW);
    pos.update_from_source("Itaú", "ITUB4", dec!(100), brl(dec!(3500)), NOW)
        .unwrap();
    pos.mark_missing(DAY_3, NOW);
    pos.mark_missing(time::macros::date!(2026 - 12 - 20), NOW);
    assert!(pos.take_events().is_empty());
    assert_eq!(pos.value().amount(), dec!(3500));
}

#[test]
fn posicao_recusa_quantidade_ou_valor_negativos_e_nome_vazio() {
    assert_eq!(
        InvestmentPosition::fetched(pos_id(), "X", "", dec!(-1), brl(dec!(1)), NOW).unwrap_err(),
        IngestionError::NegativeAmount
    );
    assert_eq!(
        InvestmentPosition::fetched(pos_id(), "X", "", dec!(1), brl(dec!(-1)), NOW).unwrap_err(),
        IngestionError::NegativeAmount
    );
    assert_eq!(
        InvestmentPosition::fetched(pos_id(), " ", "", dec!(1), brl(dec!(1)), NOW).unwrap_err(),
        IngestionError::InvalidText
    );
}

// ---------- Repositórios ----------

#[test]
fn repositorios_usam_concorrencia_otimista_e_unicidade_por_id() {
    let store = InMemoryIngestionStore::default();

    let mut acc =
        Account::fetched(acc_id(), "N", AccountKind::Checking, brl(dec!(1)), NOW).unwrap();
    AccountRepository::add(&store, &mut acc).unwrap();
    let mut dup =
        Account::fetched(acc_id(), "N", AccountKind::Checking, brl(dec!(1)), NOW).unwrap();
    assert_eq!(
        AccountRepository::add(&store, &mut dup),
        Err(RepositoryError::AlreadyExists)
    );
    let mut a = store.account_by_id(&acc_id()).unwrap().unwrap();
    let mut b = store.account_by_id(&acc_id()).unwrap().unwrap();
    a.update_from_source("N", AccountKind::Checking, brl(dec!(2)), NOW)
        .unwrap();
    AccountRepository::save(&store, &mut a).unwrap();
    assert_eq!(
        AccountRepository::save(&store, &mut b),
        Err(RepositoryError::Conflict)
    );

    let mut card = Card::fetched(card_id(), "V", brl(dec!(1)), NOW).unwrap();
    CardRepository::add(&store, &mut card).unwrap();
    let mut c1 = store.card_by_id(&card_id()).unwrap().unwrap();
    let mut c2 = store.card_by_id(&card_id()).unwrap().unwrap();
    CardRepository::save(&store, &mut c1).unwrap();
    assert_eq!(
        CardRepository::save(&store, &mut c2),
        Err(RepositoryError::Conflict)
    );

    let mut pos =
        InvestmentPosition::fetched(pos_id(), "X", "", dec!(1), brl(dec!(1)), NOW).unwrap();
    InvestmentPositionRepository::add(&store, &mut pos).unwrap();
    assert_eq!(store.all_positions().unwrap().len(), 1);
    let mut p1 = store.position_by_id(&pos_id()).unwrap().unwrap();
    let mut p2 = store.position_by_id(&pos_id()).unwrap().unwrap();
    InvestmentPositionRepository::save(&store, &mut p1).unwrap();
    assert_eq!(
        InvestmentPositionRepository::save(&store, &mut p2),
        Err(RepositoryError::Conflict)
    );

    // conta nova, saldo 1→2, cartão novo, posição nova
    assert_eq!(store.outbox().unwrap().len(), 4);
}

// ---------- valor aplicado (CX6) ----------

fn cdb(applied: Option<rust_decimal::Decimal>) -> InvestmentPosition {
    InvestmentPosition::fetched_from(
        pos_id(),
        &FetchedPosition {
            asset_name: "CDB Banco X",
            ticker: "",
            quantity: dec!(1),
            value: brl(dec!(1050)),
            applied: applied.map(brl),
            asset_class: None,
        },
        NOW,
    )
    .unwrap()
}

#[test]
fn o_valor_aplicado_vem_no_evento_cx6() {
    let mut pos = cdb(Some(dec!(1000)));
    assert_eq!(pos.applied().amount(), dec!(1000));
    assert!(matches!(
        pos.take_events().as_slice(),
        [IngestionEvent::InvestmentPositionUpdated { applied: Some(a), .. }] if a.amount() == dec!(1000)
    ));
}

#[test]
fn sem_valor_aplicado_vale_o_saldo_do_primeiro_dia_cx6() {
    let mut pos = cdb(None);
    assert_eq!(pos.applied().amount(), dec!(1050));
    pos.take_events();
    pos.update_from(
        &FetchedPosition {
            asset_name: "CDB Banco X",
            ticker: "",
            quantity: dec!(1),
            value: brl(dec!(1060)),
            applied: None,
            asset_class: None,
        },
        NOW,
    )
    .unwrap();
    assert_eq!(
        pos.applied().amount(),
        dec!(1050),
        "o que cresceu é rendimento"
    );
    assert!(matches!(
        pos.take_events().as_slice(),
        [IngestionEvent::InvestmentPositionUpdated { applied: Some(a), value, .. }]
            if a.amount() == dec!(1050) && value.amount() == dec!(1060)
    ));
}

#[test]
fn valor_aplicado_que_deixa_de_vir_fica_o_ultimo_cx6() {
    let mut pos = cdb(Some(dec!(1000)));
    pos.update_from_source("CDB Banco X", "", dec!(1), brl(dec!(1055)), NOW)
        .unwrap();
    assert_eq!(pos.applied().amount(), dec!(1000));
}

#[test]
fn so_o_valor_aplicado_mudar_levanta_evento_cx6() {
    let mut pos = cdb(Some(dec!(1000)));
    pos.take_events();
    pos.update_from(
        &FetchedPosition {
            asset_name: "CDB Banco X",
            ticker: "",
            quantity: dec!(1),
            value: brl(dec!(1050)),
            applied: Some(brl(dec!(600))),
            asset_class: None,
        },
        NOW,
    )
    .unwrap();
    assert_eq!(pos.take_events().len(), 1);
    assert_eq!(pos.applied().amount(), dec!(600));
}

#[test]
fn valor_aplicado_negativo_ou_em_outra_moeda_e_recusado_cx6() {
    let err = InvestmentPosition::fetched_from(
        pos_id(),
        &FetchedPosition {
            asset_name: "CDB",
            ticker: "",
            quantity: dec!(1),
            value: brl(dec!(10)),
            applied: Some(brl(dec!(-1))),
            asset_class: None,
        },
        NOW,
    )
    .unwrap_err();
    assert_eq!(err, IngestionError::NegativeAmount);
    let mut pos = cdb(Some(dec!(1000)));
    let usd = ingestion::Money::new(dec!(5), "USD").unwrap();
    assert_eq!(
        pos.update_from(
            &FetchedPosition {
                asset_name: "CDB",
                ticker: "",
                quantity: dec!(1),
                value: brl(dec!(1)),
                applied: Some(usd),
                asset_class: None
            },
            NOW
        )
        .unwrap_err(),
        IngestionError::CurrencyMismatch
    );
    assert_eq!(pos.applied().amount(), dec!(1000), "nada mudou");
}

// ---------- a classe do investimento (AC1–AC4) ----------

fn stock(asset_class: Option<AssetClass>) -> FetchedPosition<'static> {
    FetchedPosition {
        asset_name: "Itaú Unibanco",
        ticker: "ITUB4",
        quantity: dec!(10),
        value: brl(dec!(300)),
        applied: None,
        asset_class,
    }
}

/// A classe de cada evento de posição levantado.
fn event_classes(pos: &mut InvestmentPosition) -> Vec<Option<AssetClass>> {
    pos.take_events()
        .iter()
        .filter_map(|e| match e {
            IngestionEvent::InvestmentPositionUpdated { asset_class, .. } => Some(*asset_class),
            _ => None,
        })
        .collect()
}

#[test]
fn the_class_is_kept_and_goes_in_the_event_ac4() {
    let mut pos =
        InvestmentPosition::fetched_from(pos_id(), &stock(Some(AssetClass::Stock)), NOW).unwrap();
    assert_eq!(pos.asset_class(), Some(AssetClass::Stock));
    assert_eq!(event_classes(&mut pos), [Some(AssetClass::Stock)]);
}

#[test]
fn an_unclassified_position_gains_its_class_with_a_single_event_ac4() {
    let mut pos = InvestmentPosition::fetched_from(pos_id(), &stock(None), NOW).unwrap();
    assert_eq!(event_classes(&mut pos), [None]);
    // Só a classe muda; a segunda leitura igual não levanta nada.
    for _ in 0..2 {
        pos.update_from(&stock(Some(AssetClass::Stock)), NOW)
            .unwrap();
    }
    assert_eq!(event_classes(&mut pos), [Some(AssetClass::Stock)]);
}

#[test]
fn a_class_that_stops_coming_keeps_the_last_one_ac3() {
    let mut pos =
        InvestmentPosition::fetched_from(pos_id(), &stock(Some(AssetClass::Stock)), NOW).unwrap();
    pos.take_events();
    pos.update_from(&stock(None), NOW).unwrap();
    assert_eq!(pos.asset_class(), Some(AssetClass::Stock));
    assert!(event_classes(&mut pos).is_empty());
}

#[test]
fn a_refused_reading_does_not_change_the_class() {
    let mut pos =
        InvestmentPosition::fetched_from(pos_id(), &stock(Some(AssetClass::Stock)), NOW).unwrap();
    let mut wrong = stock(Some(AssetClass::Other));
    wrong.value = brl(dec!(-1));
    assert!(pos.update_from(&wrong, NOW).is_err());
    assert_eq!(pos.asset_class(), Some(AssetClass::Stock));
}

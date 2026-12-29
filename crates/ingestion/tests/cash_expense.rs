//! Aggregate CashExpense e comando RecordCashExpense (I9).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use ingestion::{
    CashExpense, CashExpenseId, CashExpenseRepository, IngestionError, IngestionEvent,
    NewCashExpense, RecordCashExpenseError, RecordOutcome, RepositoryError,
    in_memory::InMemoryIngestionStore, record_cash_expense,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn new_cash(id: &str, date: Date, amount: Decimal) -> NewCashExpense {
    NewCashExpense {
        cash_expense_id: CashExpenseId::new(id).unwrap(),
        date,
        amount: brl(amount),
        description: "Feira".into(),
        category: "Mercado".into(),
    }
}

#[test]
fn registrar_levanta_cash_expense_recorded() {
    let mut cash = CashExpense::record(new_cash("c1", TODAY, dec!(30)), TODAY, NOW).unwrap();
    assert_eq!(cash.version(), 0);
    assert!(matches!(
        cash.take_events().as_slice(),
        [IngestionEvent::CashExpenseRecorded { cash_expense_id, date, amount, category, .. }]
            if cash_expense_id.as_str() == "c1" && *date == TODAY
                && amount.amount() == dec!(30) && category == "Mercado"
    ));
}

#[test]
fn dois_gastos_iguais_com_ids_diferentes_sao_aceitos_sem_deduplicacao() {
    let store = InMemoryIngestionStore::default();
    for id in ["c1", "c2"] {
        let outcome =
            record_cash_expense(&store, new_cash(id, TODAY, dec!(30)), TODAY, NOW).unwrap();
        assert_eq!(outcome, RecordOutcome::Recorded);
    }
    assert_eq!(store.outbox().unwrap().len(), 2);
}

#[test]
fn o_mesmo_envio_repetido_nao_cria_dois_gastos_i9() {
    let store = InMemoryIngestionStore::default();
    record_cash_expense(&store, new_cash("c1", TODAY, dec!(30)), TODAY, NOW).unwrap();
    let again = record_cash_expense(&store, new_cash("c1", TODAY, dec!(30)), TODAY, NOW).unwrap();
    assert_eq!(again, RecordOutcome::AlreadyRecorded);
    assert_eq!(store.outbox().unwrap().len(), 1);
}

#[test]
fn dois_envios_simultaneos_com_o_mesmo_id_gravam_um_so() {
    let store = InMemoryIngestionStore::default();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let (store, barrier) = (&store, &barrier);
                s.spawn(move || {
                    let mut cash =
                        CashExpense::record(new_cash("c1", TODAY, dec!(30)), TODAY, NOW).unwrap();
                    barrier.wait();
                    store.add(&mut cash)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(RepositoryError::AlreadyExists))
            .count(),
        1
    );
}

#[test]
fn valor_zero_ou_negativo_e_recusado() {
    for amount in [dec!(0), dec!(-5)] {
        assert_eq!(
            CashExpense::record(new_cash("c", TODAY, amount), TODAY, NOW).unwrap_err(),
            IngestionError::NonPositiveAmount
        );
    }
}

#[test]
fn data_no_futuro_e_recusada_mas_hoje_e_o_passado_valem() {
    assert_eq!(
        CashExpense::record(new_cash("c", date!(2026 - 12 - 18), dec!(1)), TODAY, NOW).unwrap_err(),
        IngestionError::DateInFuture
    );
    assert!(CashExpense::record(new_cash("c", date!(2026 - 11 - 30), dec!(1)), TODAY, NOW).is_ok());
}

#[test]
fn descricao_ou_categoria_vazias_longas_ou_com_controle_sao_recusadas() {
    let cases = [
        ("", "Mercado"),
        ("Feira", "  "),
        ("Fei\u{7}ra", "Mercado"),
        ("Feira", "Merca\ndo"),
    ];
    for (description, category) in cases {
        let mut new = new_cash("c", TODAY, dec!(1));
        new.description = description.into();
        new.category = category.into();
        assert_eq!(
            CashExpense::record(new, TODAY, NOW).unwrap_err(),
            IngestionError::InvalidText,
            "{description:?} / {category:?}"
        );
    }
    let mut long = new_cash("c", TODAY, dec!(1));
    long.description = "x".repeat(201);
    assert_eq!(
        CashExpense::record(long, TODAY, NOW).unwrap_err(),
        IngestionError::InvalidText
    );
}

#[test]
fn erro_de_validacao_chega_pelo_comando() {
    let store = InMemoryIngestionStore::default();
    let err = record_cash_expense(&store, new_cash("c", TODAY, dec!(0)), TODAY, NOW).unwrap_err();
    assert_eq!(
        err,
        RecordCashExpenseError::Invalid(IngestionError::NonPositiveAmount)
    );
    assert!(store.outbox().unwrap().is_empty());
}

#[test]
fn trocar_a_categoria_do_gasto_em_dinheiro_tc1() {
    let store = ingestion::in_memory::InMemoryIngestionStore::default();
    let new = ingestion::NewCashExpense {
        cash_expense_id: CashExpenseId::new("troca").unwrap(),
        date: time::macros::date!(2026 - 12 - 17),
        amount: ingestion::Money::new(rust_decimal_macros::dec!(7), "BRL").unwrap(),
        description: "Pipoca".into(),
        category: "Lazer".into(),
    };
    let now = time::macros::datetime!(2026-12-17 13:00 UTC);
    let mut cash = CashExpense::record(new, time::macros::date!(2026 - 12 - 17), now).unwrap();
    CashExpenseRepository::add(&store, &mut cash).unwrap();
    let mut late = cash.clone();

    cash.change_category(" lazer ", now).unwrap();
    assert!(cash.take_events().is_empty(), "é a mesma categoria");
    assert_eq!(
        cash.change_category("  ", now),
        Err(IngestionError::InvalidText)
    );
    cash.change_category("Mercado", now).unwrap();
    CashExpenseRepository::save(&store, &mut cash).unwrap();
    assert!(matches!(
        store.outbox().unwrap().last(),
        Some(IngestionEvent::CategoryChanged { previous_category, category, .. })
            if previous_category == "Lazer" && category == "Mercado"
    ));

    late.change_category("Farmácia", now).unwrap();
    assert_eq!(
        CashExpenseRepository::save(&store, &mut late),
        Err(ingestion::RepositoryError::Conflict)
    );
}

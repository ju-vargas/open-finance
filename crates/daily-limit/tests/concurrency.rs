//! Concorrência otimista e unicidade com duas chamadas simultâneas (AGENTS.md, E1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use daily_limit::{
    AccountKind, DailyLimit, DailyLimitId, DailyLimitRepository, RepositoryError, SpendingCategory,
    SpendingCategoryId, SpendingCategoryRepository,
    in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository},
};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

#[test]
fn duas_gravacoes_simultaneas_da_mesma_versao_so_uma_vence() {
    let repo = InMemoryDailyLimitRepository::default();
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    repo.add(&mut dl).unwrap();

    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = [dec!(1000), dec!(2000)]
            .into_iter()
            .map(|balance| {
                let (repo, barrier) = (&repo, &barrier);
                s.spawn(move || {
                    let mut loaded = repo.by_month(december()).unwrap().unwrap();
                    loaded
                        .update_account_balance(account(), AccountKind::Checking, brl(balance), NOW)
                        .unwrap();
                    barrier.wait();
                    repo.save(&mut loaded)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(RepositoryError::Conflict))
            .count(),
        1
    );
    assert_eq!(repo.by_month(december()).unwrap().unwrap().version(), 2);
}

#[test]
fn gravar_versao_antiga_e_recusado() {
    let repo = InMemoryDailyLimitRepository::default();
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    repo.add(&mut dl).unwrap();
    let mut a = repo.by_month(december()).unwrap().unwrap();
    let mut b = repo.by_month(december()).unwrap().unwrap();
    repo.save(&mut a).unwrap();
    assert_eq!(repo.save(&mut b), Err(RepositoryError::Conflict));
}

#[test]
fn dois_daily_limit_para_o_mesmo_mes_ao_mesmo_tempo_so_um_e_criado_d9() {
    let repo = InMemoryDailyLimitRepository::default();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let (repo, barrier) = (&repo, &barrier);
                s.spawn(move || {
                    let mut dl = DailyLimit::start(
                        DailyLimitId::for_month(december()),
                        december(),
                        TODAY,
                        "BRL",
                        NOW,
                    )
                    .unwrap();
                    barrier.wait();
                    repo.add(&mut dl)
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
fn duas_categorias_com_o_mesmo_nome_ao_mesmo_tempo_so_uma_e_criada() {
    let repo = InMemorySpendingCategoryRepository::default();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["id-a", "id-b"]
            .into_iter()
            .map(|id| {
                let (repo, barrier) = (&repo, &barrier);
                s.spawn(move || {
                    let mut cat = SpendingCategory::new(
                        SpendingCategoryId::new(id).unwrap(),
                        "Mercado",
                        "BRL",
                    )
                    .unwrap();
                    barrier.wait();
                    repo.add(&mut cat)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(
        repo.by_name("mercado").unwrap().is_some(),
        "nome sem diferenciar maiúsculas"
    );
}

#[test]
fn categoria_tambem_usa_concorrencia_otimista() {
    let repo = InMemorySpendingCategoryRepository::default();
    let mut cat =
        SpendingCategory::new(SpendingCategoryId::new("m").unwrap(), "Mercado", "BRL").unwrap();
    repo.add(&mut cat).unwrap();
    let mut a = repo.by_name("Mercado").unwrap().unwrap();
    let mut b = repo.by_name("Mercado").unwrap().unwrap();
    a.apply_transaction_imported(spend("t1", TODAY, dec!(10)), TODAY, NOW)
        .unwrap();
    b.apply_transaction_imported(spend("t2", TODAY, dec!(10)), TODAY, NOW)
        .unwrap();
    repo.save(&mut a).unwrap();
    assert_eq!(repo.save(&mut b), Err(RepositoryError::Conflict));
}

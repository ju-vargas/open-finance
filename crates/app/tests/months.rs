//! DailyLimit do mês de hoje: criação sob demanda, virada do dia e do mês (D9).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{current_daily_limit, spending_category_named};
use common::*;
use daily_limit::{
    AccountId, AccountKind, DailyLimit, DailyLimitId, DailyLimitRepository, Money,
    SpendingCategoryRepository, YearMonth,
    in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository},
};
use rust_decimal_macros::dec;
use time::{Month, macros::date};

fn brl(amount: rust_decimal::Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

fn store_month(
    repo: &InMemoryDailyLimitRepository,
    month: YearMonth,
    today: time::Date,
    balance: rust_decimal::Decimal,
) {
    let mut dl =
        DailyLimit::start(DailyLimitId::for_month(month), month, today, "BRL", NOW).unwrap();
    dl.update_account_balance(
        AccountId::new("c").unwrap(),
        AccountKind::Checking,
        brl(balance),
        NOW,
    )
    .unwrap();
    repo.add(&mut dl).unwrap();
}

#[test]
fn cria_o_mes_de_hoje_quando_nao_existe() {
    let repo = InMemoryDailyLimitRepository::default();
    let dl = current_daily_limit(&repo, TODAY, NOW).unwrap();
    assert_eq!(dl.month(), december());
    assert_eq!(dl.today(), TODAY);
    assert!(repo.by_month(december()).unwrap().is_some(), "foi gravado");
}

#[test]
fn vira_o_dia_quando_hoje_mudou() {
    let repo = InMemoryDailyLimitRepository::default();
    store_month(&repo, december(), date!(2026 - 12 - 10), dec!(2200));
    let dl = current_daily_limit(&repo, TODAY, NOW).unwrap();
    assert_eq!(dl.today(), TODAY);
    // 2200 / 15 dias restantes (17 a 31)
    assert_eq!(dl.today_limit().limit().amount(), dec!(146.66));
    assert_eq!(repo.by_month(december()).unwrap().unwrap().today(), TODAY);
}

#[test]
fn mes_novo_parte_do_mais_recente_anterior() {
    let repo = InMemoryDailyLimitRepository::default();
    // Novembro existe; dezembro, não.
    store_month(
        &repo,
        YearMonth::new(2026, Month::November),
        date!(2026 - 11 - 30),
        dec!(3100),
    );
    let dl = current_daily_limit(&repo, date!(2027 - 01 - 01), NOW).unwrap();
    assert_eq!(dl.month(), YearMonth::new(2027, Month::January));
    assert_eq!(dl.balance().amount(), dec!(3100));
    assert_eq!(dl.today_limit().limit().amount(), dec!(100));
}

#[test]
fn um_so_daily_limit_por_mes_com_duas_chamadas_simultaneas() {
    let repo = InMemoryDailyLimitRepository::default();
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| current_daily_limit(&repo, TODAY, NOW));
        let b = s.spawn(|| current_daily_limit(&repo, TODAY, NOW));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert!(
        results.iter().all(Result::is_ok),
        "a segunda chamada usa o que a primeira criou"
    );
    assert_eq!(repo.outbox().unwrap().len(), 1, "um só DailyLimit criado");
}

#[test]
fn uma_so_categoria_por_nome_com_duas_chamadas_simultaneas() {
    let repo = InMemorySpendingCategoryRepository::default();
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| spending_category_named(&repo, "Mercado"));
        let b = s.spawn(|| spending_category_named(&repo, " mercado "));
        [a.join().unwrap(), b.join().unwrap()]
    });
    let ids: Vec<_> = results
        .into_iter()
        .map(|r| r.unwrap().id().clone())
        .collect();
    assert_eq!(ids[0], ids[1]);
    assert!(repo.by_name("MERCADO").unwrap().is_some());
}

//! O mesmo contrato dos repositórios, rodado na memória e no SQLite (P3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::EventLog;
use common::*;
use daily_limit::{
    AccountKind, DailyLimitRepository, SpendingCategory, SpendingCategoryId,
    SpendingCategoryRepository,
    in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository},
};
use ingestion::{
    Account, AccountRepository, Card, CardId, CardRepository, CashExpense, CashExpenseId,
    CashExpenseRepository, IngestionEvent, InvestmentPosition, InvestmentPositionId,
    InvestmentPositionRepository, NewCashExpense, RepositoryError, TransactionId,
    TransactionRepository, in_memory::InMemoryIngestionStore,
};
use rust_decimal_macros::dec;
use time::macros::date;

fn ingestion_events(log: &dyn EventLog) -> Vec<(u64, IngestionEvent)> {
    log.read_after(0, 10_000).unwrap()
}

// ---------- Transaction ----------

fn transaction_contract<R: TransactionRepository + EventLog>(repo: &R) {
    let mut tx = transaction("t1", TODAY, dec!(-10), "PADARIA");
    repo.add(&mut tx).unwrap();
    assert_eq!(tx.version(), 1);
    assert!(tx.take_events().is_empty(), "eventos foram para a outbox");
    let events = ingestion_events(repo);
    assert_eq!(events.len(), 1);
    assert!(matches!(
        events[0].1,
        IngestionEvent::TransactionImported { .. }
    ));

    let stored = repo
        .transaction_by_id(&TransactionId::new("t1").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot(), tx.snapshot());
    assert_eq!(stored.version(), 1);
    assert!(repo.contains_hash(tx.hash()).unwrap());

    // Mesmo id, ou outro id com o mesmo hash: duplicata.
    let mut same_id = transaction("t1", TODAY, dec!(-99), "OUTRA");
    assert_eq!(repo.add(&mut same_id), Err(RepositoryError::AlreadyExists));
    let mut same_hash = transaction("t2", TODAY, dec!(-10), "PADARIA");
    assert_eq!(
        repo.add(&mut same_hash),
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        ingestion_events(repo).len(),
        1,
        "duplicata não grava evento"
    );

    // Concorrência otimista: quem leu antes perde.
    let mut a = repo
        .transaction_by_id(tx.transaction_id())
        .unwrap()
        .unwrap();
    let mut b = repo
        .transaction_by_id(tx.transaction_id())
        .unwrap()
        .unwrap();
    a.correct_internal_transfer(true, NOW).unwrap();
    repo.save(&mut a).unwrap();
    assert_eq!(a.version(), 2);
    b.correct_internal_transfer(true, NOW).unwrap();
    assert_eq!(repo.save(&mut b), Err(RepositoryError::Conflict));
    assert_eq!(b.version(), 1, "a versão só muda depois de gravar");
    assert!(
        !b.take_events().is_empty(),
        "o evento não gravado continua no Aggregate"
    );
    assert_eq!(ingestion_events(repo).len(), 2);

    let mut unknown = transaction("nunca", TODAY, dec!(-1), "X");
    assert_eq!(repo.save(&mut unknown), Err(RepositoryError::NotFound));

    let mut other_day = transaction("t3", date!(2026 - 12 - 20), dec!(-5), "BANCA");
    repo.add(&mut other_day).unwrap();
    let between = repo
        .transactions_between(date!(2026 - 12 - 17), date!(2026 - 12 - 19))
        .unwrap();
    assert_eq!(between.len(), 1);
    assert_eq!(between[0].transaction_id().as_str(), "t1");

    // A data corrigida vale para o hash e para a busca por dia (HR4).
    let old_hash = other_day.hash().clone();
    other_day.correct_date(date!(2026 - 12 - 19), NOW);
    repo.save(&mut other_day).unwrap();
    assert!(!repo.contains_hash(&old_hash).unwrap());
    assert!(repo.contains_hash(other_day.hash()).unwrap());
    let on = |day| repo.transactions_between(day, day).unwrap();
    assert!(on(date!(2026 - 12 - 20)).is_empty());
    let found = on(date!(2026 - 12 - 19));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].snapshot(), other_day.snapshot());

    let mut twin = transaction("t4", date!(2026 - 12 - 20), dec!(-5), "BANCA");
    repo.add(&mut twin).unwrap();
    let recorded = ingestion_events(repo).len();
    twin.correct_date(date!(2026 - 12 - 19), NOW);
    assert_eq!(repo.save(&mut twin), Err(RepositoryError::AlreadyExists));
    assert_eq!(on(date!(2026 - 12 - 20)).len(), 1);
    assert_eq!(ingestion_events(repo).len(), recorded);

    // Números crescentes, na ordem em que os eventos foram gravados.
    let seqs: Vec<u64> = ingestion_events(repo).iter().map(|(s, _)| *s).collect();
    assert!(seqs.windows(2).all(|w| w[0] < w[1]), "{seqs:?}");
    assert_eq!(
        repo.read_after(seqs[0], 10).unwrap().len(),
        seqs.len().saturating_sub(1)
    );
}

#[test]
fn contrato_de_transacoes_na_memoria() {
    transaction_contract(&InMemoryIngestionStore::default());
}

#[test]
fn contrato_de_transacoes_no_sqlite() {
    let (_dir, path) = temp_db();
    transaction_contract(&open(&path));
}

// ---------- Account, Card, InvestmentPosition, CashExpense ----------

fn others_contract<R>(repo: &R)
where
    R: AccountRepository + CardRepository + InvestmentPositionRepository + CashExpenseRepository,
{
    let mut account = Account::fetched(
        ingestion::AccountId::new("c").unwrap(),
        "Conta",
        ingestion::AccountKind::Checking,
        ing_brl(dec!(100)),
        NOW,
    )
    .unwrap();
    AccountRepository::add(repo, &mut account).unwrap();
    account
        .update_from_source(
            "Conta",
            ingestion::AccountKind::Checking,
            ing_brl(dec!(90)),
            NOW,
        )
        .unwrap();
    AccountRepository::save(repo, &mut account).unwrap();
    let stored = repo
        .account_by_id(&ingestion::AccountId::new("c").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(stored.snapshot(), account.snapshot());
    assert_eq!(stored.version(), 2);

    let mut card =
        Card::fetched(CardId::new("nu").unwrap(), "Nubank", ing_brl(dec!(10)), NOW).unwrap();
    CardRepository::add(repo, &mut card).unwrap();
    let mut again = card.clone();
    assert_eq!(
        CardRepository::add(repo, &mut again),
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repo.card_by_id(&CardId::new("nu").unwrap())
            .unwrap()
            .unwrap()
            .snapshot(),
        card.snapshot()
    );

    for id in ["p1", "p2"] {
        let mut p = InvestmentPosition::fetched(
            InvestmentPositionId::new(id).unwrap(),
            "CDB",
            "",
            dec!(1),
            ing_brl(dec!(1000)),
            NOW,
        )
        .unwrap();
        InvestmentPositionRepository::add(repo, &mut p).unwrap();
    }
    assert_eq!(repo.all_positions().unwrap().len(), 2);

    let new = NewCashExpense {
        cash_expense_id: CashExpenseId::new("c1").unwrap(),
        date: TODAY,
        amount: ing_brl(dec!(30)),
        description: "Feira".into(),
        category: "Mercado".into(),
    };
    let mut cash = CashExpense::record(new, TODAY, NOW).unwrap();
    CashExpenseRepository::add(repo, &mut cash).unwrap();
    let mut twice = cash.clone();
    assert_eq!(
        CashExpenseRepository::add(repo, &mut twice),
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        repo.cash_expense_by_id(&CashExpenseId::new("c1").unwrap())
            .unwrap()
            .unwrap()
            .snapshot(),
        cash.snapshot()
    );
}

#[test]
fn contrato_de_contas_cartoes_posicoes_e_gastos_na_memoria() {
    others_contract(&InMemoryIngestionStore::default());
}

#[test]
fn contrato_de_contas_cartoes_posicoes_e_gastos_no_sqlite() {
    let (_dir, path) = temp_db();
    others_contract(&open(&path));
}

// ---------- DailyLimit e SpendingCategory ----------

fn daily_limit_contract<R: DailyLimitRepository>(repo: &R) {
    assert!(repo.by_month(december()).unwrap().is_none());
    let mut dl = daily_limit(TODAY);
    repo.add(&mut dl).unwrap();
    assert_eq!(dl.version(), 1);
    let mut twice = daily_limit(TODAY);
    assert_eq!(
        repo.add(&mut twice),
        Err(daily_limit::RepositoryError::AlreadyExists)
    );

    let mut a = repo.by_month(december()).unwrap().unwrap();
    let mut b = repo.by_month(december()).unwrap().unwrap();
    let balance = daily_limit::Money::new(dec!(3000), "BRL").unwrap();
    a.update_account_balance(
        daily_limit::AccountId::new("c").unwrap(),
        AccountKind::Checking,
        balance,
        NOW,
    )
    .unwrap();
    repo.save(&mut a).unwrap();
    b.update_account_balance(
        daily_limit::AccountId::new("c").unwrap(),
        AccountKind::Checking,
        balance,
        NOW,
    )
    .unwrap();
    assert_eq!(
        repo.save(&mut b),
        Err(daily_limit::RepositoryError::Conflict)
    );

    let stored = repo.by_month(december()).unwrap().unwrap();
    assert_eq!(stored.snapshot(), a.snapshot());
    assert_eq!(stored.today_limit(), a.today_limit());
    assert_eq!(stored.version(), 2);
}

#[test]
fn contrato_do_daily_limit_na_memoria() {
    daily_limit_contract(&InMemoryDailyLimitRepository::default());
}

#[test]
fn contrato_do_daily_limit_no_sqlite() {
    let (_dir, path) = temp_db();
    daily_limit_contract(&open(&path));
}

fn category_contract<R: SpendingCategoryRepository>(repo: &R) {
    let mut agua =
        SpendingCategory::new(SpendingCategoryId::new("agua").unwrap(), "Água", "BRL").unwrap();
    repo.add(&mut agua).unwrap();
    // Sem diferenciar maiúsculas, também nas letras acentuadas.
    let mut upper =
        SpendingCategory::new(SpendingCategoryId::new("agua2").unwrap(), "ÁGUA", "BRL").unwrap();
    assert_eq!(
        repo.add(&mut upper),
        Err(daily_limit::RepositoryError::AlreadyExists)
    );
    let stored = repo.by_name(" água ").unwrap().unwrap();
    assert_eq!(stored.snapshot(), agua.snapshot());

    // A lista traz todas, restauradas e com a versão (DV2).
    let mut lazer =
        SpendingCategory::new(SpendingCategoryId::new("lazer").unwrap(), "Lazer", "BRL").unwrap();
    repo.add(&mut lazer).unwrap();
    repo.save(&mut lazer).unwrap();
    let mut all: Vec<(String, u64)> = repo
        .all()
        .unwrap()
        .iter()
        .map(|c| (c.name().to_owned(), c.version()))
        .collect();
    all.sort();
    assert_eq!(all, vec![("Lazer".to_owned(), 2), ("Água".to_owned(), 1)]);
}

#[test]
fn contrato_das_categorias_na_memoria() {
    category_contract(&InMemorySpendingCategoryRepository::default());
}

#[test]
fn contrato_das_categorias_no_sqlite() {
    let (_dir, path) = temp_db();
    category_contract(&open(&path));
}

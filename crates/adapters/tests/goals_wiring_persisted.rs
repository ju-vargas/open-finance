//! A ligação do Goals no banco local (GW3, GW5, GW6): empates, dia padrão do
//! aporte, limpeza da fila do Goals, migração do formato 4 e o caminho
//! inteiro reaberto.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use adapters::SqliteStore;
use app::{
    App, Clock, Consumer, DeliveryStore, FixedBillInput, GoalsSettings, PendingTie,
    SavingsBoxInput, TieStore,
};
use common::*;
use goals::{Candidate, FixedBillId, MatchKind, TransactionId};
use ingestion::{
    AccountKind, OpenFinanceSource, SourceAccount, SourceError, SourceSnapshot, SourceTransaction,
};
use rust_decimal_macros::dec;
use time::macros::date;
use time::{Date, OffsetDateTime};

fn sql(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn outbox_rows(path: &std::path::Path, context: &str) -> i64 {
    sql(path)
        .query_row(
            "SELECT count(*) FROM outbox WHERE context = ?1",
            [context],
            |r| r.get(0),
        )
        .unwrap()
}

fn tie(id: &str) -> PendingTie {
    PendingTie {
        transaction_id: TransactionId::new(id).unwrap(),
        how: MatchKind::AmountAndDate,
        candidates: vec![
            Candidate::FixedBill(FixedBillId::new("agua").unwrap()),
            Candidate::FixedBill(FixedBillId::new("luz").unwrap()),
        ],
    }
}

// ---- Empates (GW5) ----

#[test]
fn a_tie_is_kept_once_and_survives_reopening() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        store.add_tie(&tie("t1")).unwrap();
        let mut other = tie("t1");
        other.how = MatchKind::Keyword;
        store.add_tie(&other).unwrap();
    }
    let store = open(&path);
    assert_eq!(store.ties().unwrap(), vec![tie("t1")]);
    let taken = store.take_tie(&TransactionId::new("t1").unwrap()).unwrap();
    assert_eq!(taken, Some(tie("t1")));
    assert!(store.ties().unwrap().is_empty());
    assert_eq!(
        store.take_tie(&TransactionId::new("t1").unwrap()).unwrap(),
        None
    );
}

#[test]
fn two_simultaneous_takes_of_the_same_tie_give_it_to_one() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    store.add_tie(&tie("t1")).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let taken: Vec<_> = (0..2)
        .map(|_| {
            let (store, barrier) = (store.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                store.take_tie(&TransactionId::new("t1").unwrap()).unwrap()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(taken.iter().filter(|t| t.is_some()).count(), 1);
}

#[test]
fn a_tampered_tie_is_refused_when_read() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        store.add_tie(&tie("t1")).unwrap();
    }
    sql(&path)
        .execute(
            "UPDATE goal_ties SET state = '{\"how\":\"Keyword\",\"candidates\":[{\"FixedBill\":\"luz\"}]}'",
            [],
        )
        .unwrap();
    let store = open(&path);
    assert!(store.ties().is_err());
}

// ---- Dia padrão do aporte (GW6) ----

#[test]
fn the_default_day_is_10_until_changed_and_survives_reopening() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        assert_eq!(store.default_contribution_day().unwrap(), 10);
        assert!(store.set_default_contribution_day(0).is_err());
        assert!(store.set_default_contribution_day(32).is_err());
        store.set_default_contribution_day(25).unwrap();
    }
    assert_eq!(open(&path).default_contribution_day().unwrap(), 25);
    sql(&path)
        .execute(
            "UPDATE settings SET value = '40' WHERE name = 'default_contribution_day'",
            [],
        )
        .unwrap();
    assert!(open(&path).default_contribution_day().is_err());
}

// ---- Migração ----

#[test]
fn a_format_4_database_gets_the_ties_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    sql(&path)
        .execute_batch(
            "DROP TABLE goal_ties; DROP TABLE dismissed_bill_suggestions; DROP TABLE avatars; \
             DROP TABLE savings_groups; DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 4;",
        )
        .unwrap();
    let store = open(&path);
    store.add_tie(&tie("t1")).unwrap();
    drop(store);
    let version: i64 = sql(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

// ---- Caminho inteiro e limpeza da fila (GW1, GW3) ----

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

fn app_on(store: Arc<SqliteStore>) -> App<FixedClock> {
    App::with_storage(store, Arc::new(FakeKeychain::default()), FixedClock)
}

struct Contribution;

impl OpenFinanceSource for Contribution {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(SourceSnapshot {
            accounts: vec![SourceAccount {
                id: "a".into(),
                name: "Conta".into(),
                kind: AccountKind::Checking,
                balance: dec!(1000),
                currency: "BRL".into(),
            }],
            cards: vec![],
            transactions: vec![SourceTransaction {
                id: "t1".into(),
                account_id: Some("a".into()),
                card_id: None,
                date: TODAY,
                amount: dec!(-500),
                currency: "BRL".into(),
                description: "PIX CAIXINHA VIAGEM".into(),
                category: Some("Transferência".into()),
                counterparty_is_self: None,
                counterparty_name: None,
            }],
            positions: Some(vec![]),
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
        })
    }
}

fn trip<'a>() -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(1500),
        deadline: date!(2027 - 02 - 28),
        contribution_day: None,
        match_keyword: Some("caixinha viagem"),
    }
}

#[test]
fn a_recognized_contribution_survives_reopening_and_the_queue_empties() {
    let (_dir, path) = temp_db();
    let before = {
        let app = app_on(Arc::new(open(&path)));
        app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
        app.register_fixed_bill(
            "aluguel",
            FixedBillInput {
                description: "Aluguel",
                amount: dec!(150),
                due_day: 5,
                match_keyword: None,
            },
        )
        .unwrap();
        app.sync_open_finance(&Contribution).unwrap();
        assert!(app.refusals().is_empty());
        let view = app.today_limit().unwrap();
        assert_eq!(view.spent, "0.00");
        view.limit
    };
    // (1000 − 150 da conta) / 15 = 56,66: o aporte já saiu da conta.
    assert_eq!(before, "56.66");
    assert_eq!(outbox_rows(&path, "goals"), 0);
    assert_eq!(outbox_rows(&path, "ingestion"), 0);

    let store = Arc::new(open(&path));
    assert!(store.cursor(Consumer::DailyLimitFromGoals).unwrap() > 0);
    let app = app_on(store);
    assert_eq!(app.today_limit().unwrap().limit, before);
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "500.00");
    assert_eq!(app.dispatch().delivered, 0, "nada é entregue de novo");
}

#[test]
fn goals_events_wait_in_the_queue_until_delivered() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        let mut b = goals::SavingsBox::create(
            goals::SavingsBoxId::new("viagem").unwrap(),
            goals::SavingsBoxDetails {
                name: "Viagem",
                goal: goals::Money::new(dec!(1500), "BRL").unwrap(),
                deadline: date!(2027 - 02 - 28),
                contribution_day: None,
                match_keyword: None,
            },
            goals::Money::new(dec!(0), "BRL").unwrap(),
            TODAY,
            NOW,
        )
        .unwrap();
        goals::SavingsBoxRepository::add(&store, &mut b).unwrap();
        // Ninguém recebeu ainda: a limpeza não tira, nem depois de 30 dias.
        let later = OffsetDateTime::now_utc() + time::Duration::days(31);
        DeliveryStore::prune(&store, later).unwrap();
    }
    assert_eq!(outbox_rows(&path, "goals"), 1);
    {
        let store = open(&path);
        store.advance(Consumer::DailyLimitFromGoals, 1_000).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(
        outbox_rows(&path, "goals"),
        1,
        "o GoalsCatchUp ainda não recebeu"
    );
    {
        let store = open(&path);
        store.advance(Consumer::GoalsCatchUp, 1_000).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(
        outbox_rows(&path, "goals"),
        1,
        "o AvatarFromGoals ainda não recebeu"
    );
    {
        let store = open(&path);
        store.advance(Consumer::AvatarFromGoals, 1_000).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "goals"), 0);
}

#[test]
fn ingestion_events_leave_the_queue_even_with_no_goals_events() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        let mut tx = transaction("t1", TODAY, dec!(-1), "LOJA");
        ingestion::TransactionRepository::add(&store, &mut tx).unwrap();
        for consumer in Consumer::OF_INGESTION {
            store.advance(consumer, 1_000).unwrap();
        }
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "ingestion"), 0);
}

// ---- Formato gravado (formato 5) ----
//
// Se um destes testes falhar, o formato mudou: as linhas que já estão nos
// bancos das pessoas deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva
// uma migração que reescreva as linhas antes de mudar a string esperada.

#[test]
fn tie_row_format() {
    let (_dir, path) = temp_db();
    open(&path).add_tie(&tie("t1")).unwrap();
    let state: String = sql(&path)
        .query_row("SELECT state FROM goal_ties", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        state,
        r#"{"how":"AmountAndDate","candidates":[{"FixedBill":"agua"},{"FixedBill":"luz"}]}"#
    );
}

#[test]
fn goals_refusal_format() {
    let refusal = app::RefusalReason::Goals(goals::GoalsError::AlreadyLinkedThisMonth);
    let json = serde_json::to_string(&refusal).unwrap();
    assert_eq!(json, r#"{"Goals":"AlreadyLinkedThisMonth"}"#);
    assert_eq!(
        serde_json::from_str::<app::RefusalReason>(&json).unwrap(),
        refusal
    );
}

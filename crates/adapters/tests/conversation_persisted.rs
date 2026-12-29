//! A Conversation no banco local: formato 16, concorrência otimista, a
//! outbox na mesma transação, as últimas 20 e o formato da linha (CC2, CC6).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use adapters::SqliteStore;
use ai_advisor::{
    Conversation, ConversationId, ConversationRepository, FinancialSummary, LimitFigures,
    RepositoryError, SavingsBoxFigures, SummaryNames,
};
use common::*;
use rust_decimal_macros::dec;
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};

const AT: OffsetDateTime = datetime!(2026-12-28 15:00 UTC);

fn sql(path: &std::path::Path) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn number(path: &std::path::Path, query: &str) -> i64 {
    sql(path).query_row(query, [], |r| r.get(0)).unwrap()
}

fn ask(c: &mut Conversation) {
    let q = c.prepare("A viagem cabe?").unwrap();
    c.record(&q, "Sim.", AT).unwrap();
}

fn conversation(id: &str, minutes: i64) -> Conversation {
    let summary = FinancialSummary {
        today: date!(2026 - 12 - 28),
        limit: LimitFigures {
            limit: dec!(80),
            spent: dec!(30),
            remaining_days: 4,
        },
        months: vec![],
        categories: vec![],
        savings_boxes: vec![SavingsBoxFigures {
            goal: dec!(8000),
            saved: dec!(0),
            deadline: date!(2027 - 06 - 30),
            monthly_contribution: dec!(400),
        }],
        fixed_bills: vec![],
        wealth_total: dec!(0),
        positions: vec![],
        retirement: None,
    };
    let names = SummaryNames {
        savings_boxes: vec!["Viagem".into()],
        fixed_bills: vec![],
    };
    let mut c = Conversation::start(
        ConversationId::new(id).unwrap(),
        &summary,
        &names,
        AT + Duration::minutes(minutes),
    )
    .unwrap();
    ask(&mut c);
    c
}

fn recent(store: &SqliteStore) -> Vec<Conversation> {
    ConversationRepository::recent(store).unwrap()
}

#[test]
fn a_conversation_survives_reopening_with_its_event() {
    let (_dir, path) = temp_db();
    let mut c = conversation("c1", 0);
    {
        let store = open(&path);
        store.add(&mut c).unwrap();
        ask(&mut c);
        store.save(&mut c).unwrap();
        assert_eq!(
            store.add(&mut conversation("c1", 1)),
            Err(RepositoryError::AlreadyExists)
        );
    }
    let read = recent(&open(&path));
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].snapshot(), c.snapshot());
    assert_eq!(read[0].version(), 2);
    assert_eq!(
        number(
            &path,
            "SELECT count(*) FROM outbox WHERE context = 'conversation'"
        ),
        2
    );
}

#[test]
fn simultaneous_new_conversations_leave_20() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    for n in 0..19 {
        store
            .add(&mut conversation(&format!("c{n:02}"), n))
            .unwrap();
    }
    let barrier = Arc::new(Barrier::new(4));
    let handles: Vec<_> = (19..23)
        .map(|n| {
            let (store, barrier) = (store.clone(), barrier.clone());
            thread::spawn(move || {
                let mut c = conversation(&format!("c{n:02}"), n);
                barrier.wait();
                store.add(&mut c)
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap().unwrap();
    }
    let kept = recent(&store);
    assert_eq!(kept.len(), 20);
    assert_eq!(kept[0].id().as_str(), "c22");
}

#[test]
fn a_simultaneous_answer_conflicts() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    let mut c = conversation("c1", 0);
    store.add(&mut c).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let (store, barrier, mut c) = (store.clone(), barrier.clone(), c.clone());
            thread::spawn(move || {
                ask(&mut c);
                barrier.wait();
                store.save(&mut c)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(results.contains(&Ok(())) && results.contains(&Err(RepositoryError::Conflict)));
}

#[test]
fn a_tampered_row_is_not_read() {
    let (_dir, path) = temp_db();
    open(&path).add(&mut conversation("c1", 0)).unwrap();
    let changed = sql(&path)
        .execute(
            "UPDATE conversations SET state = replace(state, 'cabe?', 'CPF 123.456.789-09')",
            [],
        )
        .unwrap();
    assert_eq!(changed, 1);
    assert!(matches!(
        ConversationRepository::recent(&open(&path)),
        Err(RepositoryError::Unavailable)
    ));
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn conversation_row_and_event_format() {
    let mut c = conversation("c1", 0);
    let summary = serde_json::to_string(c.summary()).unwrap();
    assert_eq!(
        serde_json::to_string(&c.snapshot()).unwrap(),
        format!(
            "{{\"id\":\"c1\",\"started_at\":\"2026-12-28 15:00:00.0 +00:00:00\",\
\"summary\":{summary},\
\"legend\":[{{\"label\":\"Caixinha 1\",\"name\":\"Viagem\"}}],\
\"turns\":[{{\"question\":\"A Caixinha 1 cabe?\",\"answer\":\"Sim.\",\
\"answered_at\":\"2026-12-28 15:00:00.0 +00:00:00\"}}]}}"
        )
    );
    assert_eq!(
        serde_json::to_string(&c.take_events()).unwrap(),
        "[{\"QuestionAnswered\":{\"conversation_id\":\"c1\",\
\"occurred_on\":\"2026-12-28 15:00:00.0 +00:00:00\"}}]"
    );
}

#[test]
fn a_database_in_format_15_gains_the_conversations_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    sql(&path)
        .execute_batch(
            "DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 15;",
        )
        .unwrap();
    open(&path).add(&mut conversation("c1", 0)).unwrap();
    assert_eq!(number(&path, "PRAGMA user_version"), 21);
}

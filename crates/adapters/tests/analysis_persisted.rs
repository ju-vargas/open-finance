//! O AnalysisRequest no banco local: formato 11, concorrência otimista, a
//! outbox na mesma transação, os últimos 20 e o formato da linha (AI7–AI12).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use ai_advisor::{
    AnalysisData, AnalysisRequest, AnalysisRequestId, AnalysisRequestRepository, LocalNames,
    PositionFigures, RepositoryError, SavingsBoxFigures,
};
use app::{AnalysisType, App, Clock, DeliveryStore};
use common::*;
use rust_decimal_macros::dec;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};

const AT: OffsetDateTime = datetime!(2026-12-22 12:00 UTC);

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        AT.date()
    }
    fn now(&self) -> OffsetDateTime {
        AT
    }
}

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

fn id(s: &str) -> AnalysisRequestId {
    AnalysisRequestId::new(s).unwrap()
}

fn stocks() -> AnalysisData {
    AnalysisData::StockResearch {
        positions: vec![PositionFigures {
            ticker: Some("VALE3".into()),
            value: dec!(1),
        }],
    }
}

fn request_at(name: &str, minutes: i64) -> AnalysisRequest {
    AnalysisRequest::request(
        id(name),
        &stocks(),
        &LocalNames::default(),
        AT + Duration::minutes(minutes),
    )
    .unwrap()
}

fn sample() -> AnalysisRequest {
    let data = AnalysisData::SavingsBoxBudget {
        reference_month: date!(2026 - 12 - 22),
        savings_boxes: vec![SavingsBoxFigures {
            goal: dec!(1000),
            saved: dec!(0),
            deadline: date!(2027 - 06 - 30),
            monthly_contribution: dec!(167),
        }],
        fixed_bills: vec![],
    };
    let names = LocalNames {
        savings_boxes: vec!["Viagem".into()],
        fixed_bills: vec![],
    };
    AnalysisRequest::request(id("r1"), &data, &names, AT).unwrap()
}

fn ids(store: &impl AnalysisRequestRepository) -> Vec<String> {
    store
        .recent()
        .unwrap()
        .iter()
        .map(|r| r.id().as_str().to_owned())
        .collect()
}

#[test]
fn a_request_is_saved_read_back_and_versioned() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut r = sample();
    store.add(&mut r).unwrap();
    assert_eq!(r.version(), 1);
    let mut read = store.by_id(&id("r1")).unwrap().unwrap();
    assert_eq!(read.snapshot(), sample().snapshot());
    assert_eq!(read.version(), 1);
    read.answer("ok", AT).unwrap();
    store.save(&mut read).unwrap();
    assert_eq!(read.version(), 2);
    drop(store);
    let again = open(&path).by_id(&id("r1")).unwrap().unwrap();
    assert_eq!(again.response(), Some("ok"));
    assert_eq!(again.version(), 2);
    assert_eq!(again.legend().len(), 1);
}

#[test]
fn adding_twice_or_saving_an_unknown_request_fails() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    store.add(&mut sample()).unwrap();
    assert_eq!(
        store.add(&mut sample()),
        Err(RepositoryError::AlreadyExists)
    );
    assert_eq!(
        store.save(&mut request_at("nope", 0)),
        Err(RepositoryError::NotFound)
    );
}

#[test]
fn the_events_go_to_the_queue_with_the_request_and_not_on_a_conflict() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    store.add(&mut sample()).unwrap();
    let mut a = store.by_id(&id("r1")).unwrap().unwrap();
    let mut b = store.by_id(&id("r1")).unwrap().unwrap();
    a.answer("a", AT).unwrap();
    b.answer("b", AT).unwrap();
    store.save(&mut a).unwrap();
    assert_eq!(store.save(&mut b), Err(RepositoryError::Conflict));
    drop(store);
    assert_eq!(outbox_rows(&path, "analysis"), 2);
    assert_eq!(
        open(&path).by_id(&id("r1")).unwrap().unwrap().response(),
        Some("a")
    );
}

#[test]
fn two_simultaneous_saves_of_the_same_version_let_only_one_through() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    store.add(&mut sample()).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|text| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let mut r = store.by_id(&id("r1")).unwrap().unwrap();
                r.answer(text, AT).unwrap();
                barrier.wait();
                store.save(&mut r)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
}

#[test]
fn recent_is_newest_first_by_time() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    store.add(&mut request_at("z", 1)).unwrap();
    store.add(&mut request_at("a", 3)).unwrap();
    store.add(&mut request_at("m", 2)).unwrap();
    assert_eq!(ids(&store), ["a", "m", "z"]);
}

#[test]
fn only_the_last_20_are_kept() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    for n in 1..=22 {
        store.add(&mut request_at(&format!("r{n:02}"), n)).unwrap();
    }
    let kept = ids(&store);
    assert_eq!(kept.len(), 20);
    assert_eq!(kept[0], "r22");
    assert_eq!(kept[19], "r03");
    assert!(store.by_id(&id("r01")).unwrap().is_none());
    drop(store);
    let rows: i64 = sql(&path)
        .query_row("SELECT count(*) FROM analysis_requests", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 20);
}

#[test]
fn the_oldest_by_time_is_dropped_even_with_a_larger_id() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    for n in 2..=21 {
        store.add(&mut request_at(&format!("a{n:02}"), n)).unwrap();
    }
    store.add(&mut request_at("zzz", 1)).unwrap();
    let kept = ids(&store);
    assert_eq!(kept.len(), 20);
    assert!(!kept.contains(&"zzz".to_owned()));
}

#[test]
fn two_simultaneous_requests_on_a_full_history_still_leave_20() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    for n in 1..=20 {
        store.add(&mut request_at(&format!("r{n:02}"), n)).unwrap();
    }
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = [21, 22]
        .into_iter()
        .map(|n| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let mut r = request_at(&format!("r{n:02}"), n);
                barrier.wait();
                store.add(&mut r)
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap().unwrap();
    }
    let kept = ids(&*store);
    assert_eq!(kept.len(), 20);
    assert_eq!(&kept[..2], ["r22", "r21"]);
}

fn tampered_is_not_read(from: &str, to: &str) {
    let (_dir, path) = temp_db();
    open(&path).add(&mut sample()).unwrap();
    sql(&path)
        .execute(
            "UPDATE analysis_requests SET state = replace(state, ?1, ?2)",
            [from, to],
        )
        .unwrap();
    let state: String = sql(&path)
        .query_row("SELECT state FROM analysis_requests", [], |r| r.get(0))
        .unwrap();
    assert!(state.contains(to), "o trecho {from} não estava no estado");
    assert_eq!(
        open(&path).by_id(&id("r1")).map(|r| r.is_some()),
        Err(RepositoryError::Unavailable)
    );
}

#[test]
fn a_stored_text_with_a_cpf_is_not_read() {
    tampered_is_not_read("Mês de referência", "CPF 123.456.789-09");
}

#[test]
fn a_stored_unknown_type_is_not_read() {
    tampered_is_not_read("savings_box_budget", "other");
}

#[test]
fn a_stored_bad_legend_name_is_not_read() {
    tampered_is_not_read("\"Viagem\"", "\"\"");
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn analysis_request_row_format() {
    let mut r = sample();
    r.answer("ok", AT).unwrap();
    let json = serde_json::to_string(&r.snapshot()).unwrap();
    let text = serde_json::to_string(r.aggregated_data()).unwrap();
    assert_eq!(
        json,
        format!(
            "{{\"id\":\"r1\",\"type\":\"savings_box_budget\",\
\"requested_at\":\"2026-12-22 12:00:00.0 +00:00:00\",\
\"aggregated_data\":{text},\
\"legend\":[{{\"label\":\"Caixinha 1\",\"name\":\"Viagem\"}}],\
\"response\":\"ok\"}}"
        ),
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

#[test]
fn analysis_request_event_format() {
    let mut r = sample();
    r.answer("ok", AT).unwrap();
    let events = r.take_events();
    assert_eq!(
        serde_json::to_string(&events[0]).unwrap(),
        "{\"AnalysisRequested\":{\"analysis_request_id\":\"r1\",\
\"occurred_on\":\"2026-12-22 12:00:00.0 +00:00:00\",\"type\":\"savings_box_budget\"}}"
    );
    assert_eq!(
        serde_json::to_string(&events[1]).unwrap(),
        "{\"AnalysisAnswered\":{\"analysis_request_id\":\"r1\",\
\"occurred_on\":\"2026-12-22 12:00:00.0 +00:00:00\",\"response\":\"ok\"}}"
    );
}

#[test]
fn a_database_in_format_10_gains_the_analysis_requests_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    sql(&path)
        .execute_batch(
            "DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 10;",
        )
        .unwrap();
    let store = open(&path);
    store.add(&mut sample()).unwrap();
    drop(store);
    let version: i64 = sql(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn analysis_events_leave_the_queue_after_30_days() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        store.add(&mut sample()).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "analysis"), 1);
    {
        let store = open(&path);
        let later = OffsetDateTime::now_utc() + Duration::days(31);
        DeliveryStore::prune(&store, later).unwrap();
    }
    assert_eq!(outbox_rows(&path, "analysis"), 0);
}

// ---------- pela fachada ----------

#[test]
fn requests_and_answers_persist_through_the_app() {
    let (_dir, path) = temp_db();
    {
        let app = App::with_storage(
            Arc::new(open(&path)),
            Arc::new(FakeKeychain::default()),
            FixedClock,
        );
        app.create_savings_box(
            "b1",
            app::SavingsBoxInput {
                name: "Viagem",
                goal: dec!(1000),
                deadline: date!(2027 - 06 - 30),
                contribution_day: None,
                match_keyword: None,
            },
            dec!(0),
        )
        .unwrap();
        app.request_analysis("r1", AnalysisType::SavingsBoxBudget)
            .unwrap();
        app.record_analysis_answer("r1", "resposta").unwrap();
    }
    let app = App::with_storage(
        Arc::new(open(&path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    );
    let history = app.analysis_requests().unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].response.as_deref(), Some("resposta"));
    assert_eq!(history[0].legend[0].name, "Viagem");
    assert_eq!(history[0].requested_at, "2026-12-22 12:00");
}

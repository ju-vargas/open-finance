//! O RetirementPlan no banco local: formato 10, concorrência otimista, a
//! outbox na mesma transação e o formato da linha (RP1, RP2, RP7, RP10, RP12).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use app::{App, AppError, Clock, DeliveryStore, RetirementQuestionnaireInput};
use common::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::datetime;
use time::{Date, OffsetDateTime};
use wealth::{
    Money, Questionnaire, QuestionnaireInput, RepositoryError, RetirementPlan, RetirementPlanId,
    RetirementPlanRepository,
};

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

fn app_on(path: &std::path::Path) -> App<FixedClock> {
    App::with_storage(
        Arc::new(open(path)),
        Arc::new(FakeKeychain::default()),
        FixedClock,
    )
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

fn questionnaire(rate: Decimal) -> Questionnaire {
    Questionnaire::new(QuestionnaireInput {
        current_age: 30,
        retirement_age: 33,
        desired_monthly_income: dec!(5000),
        monthly_contribution: dec!(1000),
        annual_real_return: dec!(10),
        withdrawal_rate: rate,
    })
    .unwrap()
}

fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

fn sample() -> RetirementPlan {
    RetirementPlan::answered(
        RetirementPlanId::single(),
        questionnaire(dec!(4)),
        brl(dec!(10000)),
        AT,
    )
    .unwrap()
}

fn read(path: &std::path::Path) -> Result<Option<RetirementPlan>, RepositoryError> {
    RetirementPlanRepository::by_id(&open(path), &RetirementPlanId::single())
}

#[test]
fn the_plan_is_saved_read_back_and_versioned() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut plan = sample();
    RetirementPlanRepository::add(&store, &mut plan).unwrap();
    assert_eq!(plan.version(), 1);
    assert_eq!(
        RetirementPlanRepository::add(&store, &mut sample()),
        Err(RepositoryError::AlreadyExists)
    );

    let id = RetirementPlanId::single();
    let mut first = RetirementPlanRepository::by_id(&store, &id)
        .unwrap()
        .unwrap();
    let mut stale = RetirementPlanRepository::by_id(&store, &id)
        .unwrap()
        .unwrap();
    first
        .answer_questionnaire(questionnaire(dec!(5)), brl(dec!(10000)), AT)
        .unwrap();
    RetirementPlanRepository::save(&store, &mut first).unwrap();
    assert_eq!(first.version(), 2);
    stale
        .answer_questionnaire(questionnaire(dec!(3)), brl(dec!(10000)), AT)
        .unwrap();
    assert_eq!(
        RetirementPlanRepository::save(&store, &mut stale),
        Err(RepositoryError::Conflict)
    );
    drop(store);

    let read = read(&path).unwrap().unwrap();
    assert_eq!(read.version(), 2);
    assert_eq!(read.snapshot(), first.snapshot());
    assert_eq!(read.result().target_amount(), dec!(1200000));
}

#[test]
fn saving_a_plan_never_added_is_not_found() {
    let (_dir, path) = temp_db();
    assert_eq!(
        RetirementPlanRepository::save(&open(&path), &mut sample()),
        Err(RepositoryError::NotFound)
    );
}

#[test]
fn the_events_go_to_the_queue_with_the_plan_and_not_on_a_conflict() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let mut plan = sample();
    RetirementPlanRepository::add(&store, &mut plan).unwrap();
    assert!(plan.take_events().is_empty());
    let mut stale = RetirementPlanRepository::by_id(&store, &RetirementPlanId::single())
        .unwrap()
        .unwrap();
    plan.answer_questionnaire(questionnaire(dec!(5)), brl(dec!(1)), AT)
        .unwrap();
    RetirementPlanRepository::save(&store, &mut plan).unwrap();
    stale
        .answer_questionnaire(questionnaire(dec!(3)), brl(dec!(1)), AT)
        .unwrap();
    assert!(RetirementPlanRepository::save(&store, &mut stale).is_err());
    drop(store);
    assert_eq!(outbox_rows(&path, "retirement"), 2);
}

#[test]
fn two_simultaneous_first_answers_keep_a_single_plan() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let store = store.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut plan = sample();
                barrier.wait();
                RetirementPlanRepository::add(&*store, &mut plan)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
    drop(store);
    assert_eq!(outbox_rows(&path, "retirement"), 1);
}

#[test]
fn two_simultaneous_saves_of_the_same_version_let_only_one_through() {
    let (_dir, path) = temp_db();
    let store = Arc::new(open(&path));
    RetirementPlanRepository::add(&*store, &mut sample()).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = [dec!(3), dec!(5)]
        .into_iter()
        .map(|rate| {
            let store = store.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut plan =
                    RetirementPlanRepository::by_id(&*store, &RetirementPlanId::single())
                        .unwrap()
                        .unwrap();
                plan.answer_questionnaire(questionnaire(rate), brl(dec!(1)), AT)
                    .unwrap();
                barrier.wait();
                RetirementPlanRepository::save(&*store, &mut plan)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
    drop(store);
    assert_eq!(outbox_rows(&path, "retirement"), 2);
}

/// Troca um trecho do estado gravado e confere que a linha não é lida.
fn tampered_is_not_read(from: &str, to: &str) {
    let (_dir, path) = temp_db();
    RetirementPlanRepository::add(&open(&path), &mut sample()).unwrap();
    let changed = sql(&path)
        .execute(
            "UPDATE retirement_plans SET state = replace(state, ?1, ?2)",
            [from, to],
        )
        .unwrap();
    assert_eq!(changed, 1);
    let state: String = sql(&path)
        .query_row("SELECT state FROM retirement_plans", [], |r| r.get(0))
        .unwrap();
    assert!(state.contains(to), "o trecho {from} não estava no estado");
    assert_eq!(read(&path).unwrap_err(), RepositoryError::Unavailable);
}

#[test]
fn a_withdrawal_rate_different_from_the_answer_is_not_read() {
    tampered_is_not_read("\"withdrawal_rate\":\"4\"}", "\"withdrawal_rate\":\"5\"}");
}

#[test]
fn a_result_not_computed_from_the_answers_is_not_read() {
    tampered_is_not_read(
        "\"projected_amount\":\"53030",
        "\"projected_amount\":\"99999",
    );
}

#[test]
fn a_changed_answer_is_not_read() {
    // A taxa continua 4, mas a meta gravada não bate mais com a renda.
    tampered_is_not_read("\"answer\":\"5000\"", "\"answer\":\"6000\"");
}

#[test]
fn an_unknown_question_is_not_read() {
    tampered_is_not_read("\"question\":\"current_age\"", "\"question\":\"age\"");
}

#[test]
fn a_repeated_question_is_not_read() {
    tampered_is_not_read(
        "\"question\":\"retirement_age\",\"answer\":\"33\"",
        "\"question\":\"current_age\",\"answer\":\"33\"",
    );
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn retirement_plan_row_format() {
    assert_eq!(
        serde_json::to_string(&sample().snapshot()).unwrap(),
        "{\"id\":\"retirement\",\"questionnaire\":{\"answers\":[\
{\"question\":\"current_age\",\"answer\":\"30\"},\
{\"question\":\"retirement_age\",\"answer\":\"33\"},\
{\"question\":\"desired_monthly_income\",\"answer\":\"5000\"},\
{\"question\":\"monthly_contribution\",\"answer\":\"1000\"},\
{\"question\":\"annual_real_return\",\"answer\":\"10\"},\
{\"question\":\"withdrawal_rate\",\"answer\":\"4\"}\
],\"withdrawal_rate\":\"4\"},\
\"result\":{\"target_amount\":\"1500000.00\",\"monthly_withdrawal\":\"5000.00\",\
\"projected_amount\":\"53030.00\",\"reaches_target\":false,\
\"wealth_used\":{\"amount\":\"10000\",\"currency\":\"BRL\"},\
\"calculated_at\":\"2026-12-22 12:00:00.0 +00:00:00\"}}",
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

#[test]
fn retirement_plan_event_format() {
    let mut plan = sample();
    assert_eq!(
        serde_json::to_string(&plan.take_events()[0]).unwrap(),
        "{\"RetirementPlanGenerated\":{\"retirement_plan_id\":\"retirement\",\
\"occurred_on\":\"2026-12-22 12:00:00.0 +00:00:00\",\
\"result\":{\"target_amount\":\"1500000.00\",\"monthly_withdrawal\":\"5000.00\",\
\"projected_amount\":\"53030.00\",\"reaches_target\":false,\
\"wealth_used\":{\"amount\":\"10000\",\"currency\":\"BRL\"},\
\"calculated_at\":\"2026-12-22 12:00:00.0 +00:00:00\"}}}"
    );
}

#[test]
fn a_database_in_format_9_gains_the_retirement_plans_table() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    sql(&path)
        .execute_batch(
            "DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 9;",
        )
        .unwrap();
    let store = open(&path);
    RetirementPlanRepository::add(&store, &mut sample()).unwrap();
    drop(store);
    let version: i64 = sql(&path)
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn retirement_events_leave_the_queue_after_30_days() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        RetirementPlanRepository::add(&store, &mut sample()).unwrap();
        DeliveryStore::prune(&store, OffsetDateTime::now_utc()).unwrap();
    }
    assert_eq!(outbox_rows(&path, "retirement"), 1);
    {
        let store = open(&path);
        let later = OffsetDateTime::now_utc() + time::Duration::days(31);
        DeliveryStore::prune(&store, later).unwrap();
    }
    assert_eq!(outbox_rows(&path, "retirement"), 0);
}

// ---------- pela fachada ----------

fn input() -> RetirementQuestionnaireInput {
    RetirementQuestionnaireInput {
        current_age: 30,
        retirement_age: 33,
        desired_monthly_income: dec!(5000),
        monthly_contribution: dec!(1000),
        annual_real_return: dec!(10),
        withdrawal_rate: dec!(4),
    }
}

#[test]
fn the_plan_persists_through_the_app() {
    let (_dir, path) = temp_db();
    let answered = app_on(&path)
        .answer_retirement_questionnaire(input())
        .unwrap();
    assert_eq!(answered.projected_amount, "39720.00");
    let app = app_on(&path);
    let view = app.retirement_plan().unwrap().unwrap();
    assert!(view == answered);
    let again = app.recalculate_retirement_plan().unwrap();
    assert_eq!(again.target_amount, "1500000.00");
    drop(app);
    assert_eq!(outbox_rows(&path, "retirement"), 2);
}

#[test]
fn without_the_wealth_the_answer_is_storage_unavailable() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    // A criação do Wealth falha sempre: ele não existe depois da entrega.
    sql(&path)
        .execute_batch(
            "CREATE TRIGGER no_wealth BEFORE INSERT ON wealth \
             BEGIN SELECT RAISE(ABORT, 'sem patrimônio'); END;",
        )
        .unwrap();
    let app = app_on(&path);
    assert_eq!(
        app.answer_retirement_questionnaire(input()).err(),
        Some(AppError::StorageUnavailable)
    );
    assert!(app.retirement_plan().unwrap().is_none());
}

/// O instante do cálculo é UTC; a data mostrada é a de São Paulo.
struct LateEveningInSaoPaulo(adapters::SystemClock);

impl Clock for LateEveningInSaoPaulo {
    fn today(&self) -> Date {
        self.0.date_of(self.now())
    }
    fn now(&self) -> OffsetDateTime {
        datetime!(2026-12-23 01:00 UTC)
    }
    fn date_of(&self, instant: OffsetDateTime) -> Date {
        self.0.date_of(instant)
    }
}

#[test]
fn the_calculation_date_is_the_local_date() {
    let (_dir, path) = temp_db();
    let app = App::with_storage(
        Arc::new(open(&path)),
        Arc::new(FakeKeychain::default()),
        LateEveningInSaoPaulo(adapters::SystemClock::new().unwrap()),
    );
    let view = app.answer_retirement_questionnaire(input()).unwrap();
    assert_eq!(view.calculated_at, "2026-12-22");
    assert_eq!(
        app.retirement_plan().unwrap().unwrap().calculated_at,
        "2026-12-22"
    );
}

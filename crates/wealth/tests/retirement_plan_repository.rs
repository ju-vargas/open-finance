//! Repository em memória do RetirementPlan: concorrência otimista, um plano
//! só e a outbox gravada junto com o Aggregate (E1, E2, RP1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::sync::{Arc, Barrier};
use std::thread;

use rust_decimal_macros::dec;
use time::OffsetDateTime;
use time::macros::datetime;
use wealth::in_memory::InMemoryRetirementPlanRepository;
use wealth::{
    Money, Questionnaire, QuestionnaireInput, RepositoryError, RetirementPlan, RetirementPlanEvent,
    RetirementPlanId, RetirementPlanRepository,
};

const NOW: OffsetDateTime = datetime!(2026-12-22 12:00 UTC);

fn questionnaire(rate: rust_decimal::Decimal) -> Questionnaire {
    Questionnaire::new(QuestionnaireInput {
        current_age: 30,
        retirement_age: 60,
        desired_monthly_income: dec!(5000),
        monthly_contribution: dec!(1000),
        annual_real_return: dec!(4),
        withdrawal_rate: rate,
    })
    .unwrap()
}

fn brl() -> Money {
    Money::new(dec!(100), "BRL").unwrap()
}

fn new_plan() -> RetirementPlan {
    RetirementPlan::answered(
        RetirementPlanId::single(),
        questionnaire(dec!(4)),
        brl(),
        NOW,
    )
    .unwrap()
}

#[test]
fn add_then_read_gives_version_one_and_the_event_goes_to_the_outbox() {
    let repo = InMemoryRetirementPlanRepository::default();
    let mut plan = new_plan();
    repo.add(&mut plan).unwrap();
    assert_eq!(plan.version(), 1);
    assert!(plan.take_events().is_empty());
    let read = repo.by_id(&RetirementPlanId::single()).unwrap().unwrap();
    assert_eq!(read.version(), 1);
    assert_eq!(read.snapshot(), plan.snapshot());
    assert_eq!(repo.outbox().unwrap().len(), 1);
}

#[test]
fn save_appends_the_new_events() {
    let repo = InMemoryRetirementPlanRepository::default();
    let mut plan = new_plan();
    repo.add(&mut plan).unwrap();
    plan.answer_questionnaire(questionnaire(dec!(5)), brl(), NOW)
        .unwrap();
    repo.save(&mut plan).unwrap();
    assert_eq!(plan.version(), 2);
    let outbox = repo.outbox().unwrap();
    assert_eq!(outbox.len(), 2);
    let RetirementPlanEvent::RetirementPlanGenerated { result, .. } = &outbox[1];
    assert_eq!(result.target_amount(), dec!(1200000.00));
}

#[test]
fn saving_a_stale_copy_is_a_conflict_and_writes_no_event() {
    let repo = InMemoryRetirementPlanRepository::default();
    let mut plan = new_plan();
    repo.add(&mut plan).unwrap();
    let mut first = repo.by_id(&RetirementPlanId::single()).unwrap().unwrap();
    let mut second = repo.by_id(&RetirementPlanId::single()).unwrap().unwrap();
    first
        .answer_questionnaire(questionnaire(dec!(5)), brl(), NOW)
        .unwrap();
    repo.save(&mut first).unwrap();
    second
        .answer_questionnaire(questionnaire(dec!(3)), brl(), NOW)
        .unwrap();
    assert_eq!(repo.save(&mut second), Err(RepositoryError::Conflict));
    assert_eq!(repo.outbox().unwrap().len(), 2);
    let stored = repo.by_id(&RetirementPlanId::single()).unwrap().unwrap();
    assert_eq!(stored.questionnaire().withdrawal_rate(), dec!(5));
}

#[test]
fn saving_a_plan_never_added_is_not_found() {
    let repo = InMemoryRetirementPlanRepository::default();
    assert_eq!(repo.save(&mut new_plan()), Err(RepositoryError::NotFound));
}

#[test]
fn two_simultaneous_first_answers_keep_a_single_plan() {
    let repo = Arc::new(InMemoryRetirementPlanRepository::default());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let repo = repo.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut plan = new_plan();
                barrier.wait();
                repo.add(&mut plan)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
    assert_eq!(repo.outbox().unwrap().len(), 1);
}

#[test]
fn two_simultaneous_saves_of_the_same_version_let_only_one_through() {
    let repo = Arc::new(InMemoryRetirementPlanRepository::default());
    let mut plan = new_plan();
    repo.add(&mut plan).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = [dec!(3), dec!(5)]
        .into_iter()
        .map(|rate| {
            let repo = repo.clone();
            let barrier = barrier.clone();
            thread::spawn(move || {
                let mut p = repo.by_id(&RetirementPlanId::single()).unwrap().unwrap();
                p.answer_questionnaire(questionnaire(rate), brl(), NOW)
                    .unwrap();
                barrier.wait();
                repo.save(&mut p)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
    assert_eq!(repo.outbox().unwrap().len(), 2);
}

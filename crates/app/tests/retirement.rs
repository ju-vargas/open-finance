//! Os serviços do plano de aposentadoria (RP8, RP9, RP11): responder o
//! questionário com o patrimônio de agora, recalcular e consultar.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{App, AppError, RetirementPlanView, RetirementQuestionnaireInput};
use common::*;
use ingestion::SourcePosition;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Duration;

fn src_position(id: &str, value: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: format!("Ativo {id}"),
        ticker: None,
        quantity: dec!(1),
        value,
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    }
}

fn with_positions(positions: Vec<SourcePosition>) -> ingestion::SourceSnapshot {
    let mut s = snapshot(vec![src_account("c", dec!(1000))], vec![]);
    s.positions = Some(positions);
    s
}

/// 30 → 33 anos, renda 5000, aporte 1000, 10% ao ano, taxa de 4%.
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

fn app_with_wealth(total: Decimal) -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_positions(vec![src_position("p1", total)]));
    app.sync_open_finance(&source).unwrap();
    (app, source)
}

fn plan(app: &App<ManualClock>) -> RetirementPlanView {
    app.retirement_plan().unwrap().expect("plano")
}

#[test]
fn a_new_app_has_no_plan() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert!(app.retirement_plan().unwrap().is_none());
}

#[test]
fn answering_uses_the_current_wealth_and_shows_the_plan() {
    let (app, _source) = app_with_wealth(dec!(10000));
    let view = app.answer_retirement_questionnaire(input()).unwrap();
    assert_eq!(view.target_amount, "1500000.00");
    assert_eq!(view.monthly_withdrawal, "5000.00");
    // 10000 → 23000 → 37300 → 53030
    assert_eq!(view.projected_amount, "53030.00");
    assert!(!view.reaches_target);
    assert_eq!(view.wealth_used, "10000.00");
    assert_eq!(view.calculated_at, "2026-12-17");
    // As respostas voltam para o formulário vir preenchido.
    assert_eq!(view.current_age, 30);
    assert_eq!(view.retirement_age, 33);
    assert_eq!(view.desired_monthly_income, "5000.00");
    assert_eq!(view.monthly_contribution, "1000.00");
    assert_eq!(view.annual_real_return, "10");
    assert_eq!(view.withdrawal_rate, "4");
    assert_eq!(
        view.yearly_balances,
        ["10000.00", "23000.00", "37300.00", "53030.00"]
    );
    assert!(plan(&app) == view);
}

#[test]
fn a_zero_wealth_is_accepted() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let view = app.answer_retirement_questionnaire(input()).unwrap();
    assert_eq!(view.wealth_used, "0.00");
    // 0 → 12000 → 25200 → 39720
    assert_eq!(view.projected_amount, "39720.00");
}

#[test]
fn the_wealth_used_is_shown_like_the_wealth_tab() {
    let (app, _source) = app_with_wealth(dec!(1234.565));
    let view = app.answer_retirement_questionnaire(input()).unwrap();
    assert_eq!(view.wealth_used, app.wealth().unwrap().total);
}

#[test]
fn an_invalid_questionnaire_is_refused_and_changes_nothing() {
    let (app, _source) = app_with_wealth(dec!(10000));
    let bad = RetirementQuestionnaireInput {
        withdrawal_rate: dec!(0),
        ..input()
    };
    assert_eq!(
        app.answer_retirement_questionnaire(bad).err(),
        Some(AppError::InvalidRetirementQuestionnaire)
    );
    assert!(app.retirement_plan().unwrap().is_none());

    let first = app.answer_retirement_questionnaire(input()).unwrap();
    let older = RetirementQuestionnaireInput {
        current_age: 50,
        retirement_age: 40,
        ..input()
    };
    assert_eq!(
        app.answer_retirement_questionnaire(older).err(),
        Some(AppError::InvalidRetirementQuestionnaire)
    );
    assert!(plan(&app) == first);
}

#[test]
fn a_calculation_that_would_overflow_is_an_invalid_questionnaire() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let huge = RetirementQuestionnaireInput {
        desired_monthly_income: Decimal::MAX.trunc(),
        withdrawal_rate: dec!(0.0001),
        ..input()
    };
    assert_eq!(
        app.answer_retirement_questionnaire(huge).err(),
        Some(AppError::InvalidRetirementQuestionnaire)
    );
}

#[test]
fn answering_again_replaces_the_plan() {
    let (app, _source) = app_with_wealth(dec!(10000));
    app.answer_retirement_questionnaire(input()).unwrap();
    let view = app
        .answer_retirement_questionnaire(RetirementQuestionnaireInput {
            withdrawal_rate: dec!(5),
            ..input()
        })
        .unwrap();
    assert_eq!(view.target_amount, "1200000.00");
    assert_eq!(view.withdrawal_rate, "5");
    assert!(plan(&app) == view);
}

#[test]
fn the_plan_is_not_recalculated_when_the_wealth_changes() {
    let (app, source) = app_with_wealth(dec!(10000));
    app.answer_retirement_questionnaire(input()).unwrap();
    source.set(with_positions(vec![src_position("p1", dec!(20000))]));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(app.wealth().unwrap().total, "20000.00");
    assert_eq!(plan(&app).wealth_used, "10000.00");
}

#[test]
fn recalculating_uses_the_stored_answers_and_the_wealth_of_now() {
    let (app, source) = app_with_wealth(dec!(10000));
    app.answer_retirement_questionnaire(RetirementQuestionnaireInput {
        withdrawal_rate: dec!(5),
        monthly_contribution: dec!(0),
        ..input()
    })
    .unwrap();
    source.set(with_positions(vec![src_position("p1", dec!(20000))]));
    app.clock().move_to(TODAY + Duration::days(10));
    app.sync_open_finance(&source).unwrap();
    let view = app.recalculate_retirement_plan().unwrap();
    assert_eq!(view.wealth_used, "20000.00");
    // 20000 → 22000 → 24200 → 26620
    assert_eq!(view.projected_amount, "26620.00");
    assert_eq!(view.target_amount, "1200000.00");
    assert_eq!(view.withdrawal_rate, "5");
    assert_eq!(view.monthly_contribution, "0.00");
    assert_eq!(view.calculated_at, "2026-12-27");
    assert!(plan(&app) == view);
}

#[test]
fn recalculating_without_a_plan_is_unknown() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert_eq!(
        app.recalculate_retirement_plan().err(),
        Some(AppError::UnknownRetirementPlan)
    );
    assert!(app.retirement_plan().unwrap().is_none());
}

#[test]
fn two_simultaneous_first_answers_leave_a_single_consistent_plan() {
    for _ in 0..20 {
        let (app, _source) = app_with_wealth(dec!(10000));
        let rates = [dec!(4), dec!(5)];
        let results: Vec<_> = std::thread::scope(|s| {
            let handles: Vec<_> = rates
                .iter()
                .map(|rate| {
                    let app = &app;
                    s.spawn(move || {
                        app.answer_retirement_questionnaire(RetirementQuestionnaireInput {
                            withdrawal_rate: *rate,
                            ..input()
                        })
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        assert!(results.iter().all(Result::is_ok));
        let view = plan(&app);
        // O resultado é o das respostas que ficaram, nunca uma mistura.
        let pair = (view.withdrawal_rate.as_str(), view.target_amount.as_str());
        assert!(
            pair == ("4", "1500000.00") || pair == ("5", "1200000.00"),
            "{pair:?}"
        );
    }
}

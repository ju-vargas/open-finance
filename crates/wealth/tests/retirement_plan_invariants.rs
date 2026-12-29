//! Aggregate RetirementPlan: as invariantes do modelo, as contas conferidas à
//! mão e as regras do questionário (RP1–RP10).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::OffsetDateTime;
use time::macros::datetime;
use wealth::{
    Money, Questionnaire, QuestionnaireInput, RetirementPlan, RetirementPlanError,
    RetirementPlanEvent, RetirementPlanId, RetirementPlanSnapshot,
};

const NOW: OffsetDateTime = datetime!(2026-12-22 12:00 UTC);
const LATER: OffsetDateTime = datetime!(2027-01-05 09:30 UTC);

fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

/// 30 → 33 anos, renda 5000, aporte 1000, 10% ao ano, taxa de 4%.
fn input() -> QuestionnaireInput {
    QuestionnaireInput {
        current_age: 30,
        retirement_age: 33,
        desired_monthly_income: dec!(5000),
        monthly_contribution: dec!(1000),
        annual_real_return: dec!(10),
        withdrawal_rate: dec!(4),
    }
}

fn questionnaire(input: QuestionnaireInput) -> Questionnaire {
    Questionnaire::new(input).unwrap()
}

fn plan_with(input: QuestionnaireInput, wealth: Decimal) -> RetirementPlan {
    RetirementPlan::answered(
        RetirementPlanId::single(),
        questionnaire(input),
        brl(wealth),
        NOW,
    )
    .unwrap()
}

fn refused(input: QuestionnaireInput) -> RetirementPlanError {
    Questionnaire::new(input).unwrap_err()
}

// ---------- as contas, conferidas à mão (RP4, RP5) ----------

#[test]
fn the_plan_is_computed_from_the_answers_with_annual_compounding() {
    let plan = plan_with(input(), dec!(10000));
    let r = plan.result();
    // 5000 × 12 ÷ 0,04
    assert_eq!(r.target_amount(), dec!(1500000.00));
    assert_eq!(r.monthly_withdrawal(), dec!(5000.00));
    // 10000 → 23000 → 37300 → 53030
    assert_eq!(r.projected_amount(), dec!(53030.00));
    assert!(!r.reaches_target());
    assert_eq!(r.wealth_used(), brl(dec!(10000)));
    assert_eq!(r.calculated_at(), NOW);
}

#[test]
fn the_rate_used_is_the_one_answered() {
    for (rate, target) in [
        (dec!(3), dec!(2000000.00)),
        (dec!(4), dec!(1500000.00)),
        (dec!(5), dec!(1200000.00)),
        (dec!(100), dec!(60000.00)),
    ] {
        let plan = plan_with(
            QuestionnaireInput {
                withdrawal_rate: rate,
                ..input()
            },
            dec!(0),
        );
        assert_eq!(plan.questionnaire().withdrawal_rate(), rate);
        assert_eq!(plan.result().target_amount(), target, "taxa {rate}");
        assert_eq!(plan.result().monthly_withdrawal(), dec!(5000.00));
    }
}

#[test]
fn zero_wealth_grows_only_with_the_contributions() {
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 30,
            retirement_age: 31,
            monthly_contribution: dec!(100),
            annual_real_return: dec!(5),
            ..input()
        },
        dec!(0),
    );
    assert_eq!(plan.result().projected_amount(), dec!(1200.00));
    assert_eq!(plan.result().wealth_used(), brl(dec!(0)));
}

#[test]
fn reaching_exactly_the_target_counts_as_reaching_it() {
    // renda 100, taxa 100% → meta 1200; um ano de aporte de 100.
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 64,
            retirement_age: 65,
            desired_monthly_income: dec!(100),
            monthly_contribution: dec!(100),
            annual_real_return: dec!(0),
            withdrawal_rate: dec!(100),
        },
        dec!(0),
    );
    assert_eq!(plan.result().target_amount(), dec!(1200.00));
    assert_eq!(plan.result().projected_amount(), dec!(1200.00));
    assert!(plan.result().reaches_target());
}

#[test]
fn a_negative_real_return_shrinks_the_wealth_and_rounds_half_up() {
    // 0,05 × 0,5 = 0,025: metade para cima dá 0,03 (o do banqueiro daria 0,02).
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 40,
            retirement_age: 41,
            monthly_contribution: dec!(0),
            annual_real_return: dec!(-50),
            ..input()
        },
        dec!(0.05),
    );
    assert_eq!(plan.result().projected_amount(), dec!(0.03));
}

#[test]
fn the_balance_is_rounded_every_year() {
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 40,
            retirement_age: 42,
            monthly_contribution: dec!(0),
            annual_real_return: dec!(50),
            ..input()
        },
        dec!(0.01),
    );
    // Ano 1: 0,015 → 0,02. Ano 2: 0,03. Arredondando só no fim: 0,0225 → 0,02.
    assert_eq!(plan.result().projected_amount(), dec!(0.03));
}

#[test]
fn the_target_is_rounded_half_up_once_at_the_end() {
    // 0,01 × 12 ÷ 0,96 = 0,125 → 0,13; a retirada usa a meta sem arredondar.
    let plan = plan_with(
        QuestionnaireInput {
            desired_monthly_income: dec!(0.01),
            withdrawal_rate: dec!(96),
            ..input()
        },
        dec!(0),
    );
    assert_eq!(plan.result().target_amount(), dec!(0.13));
    assert_eq!(plan.result().monthly_withdrawal(), dec!(0.01));
}

#[test]
fn the_longest_horizon_is_accepted() {
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 0,
            retirement_age: 120,
            monthly_contribution: dec!(0),
            annual_real_return: dec!(0),
            ..input()
        },
        dec!(7),
    );
    assert_eq!(plan.result().projected_amount(), dec!(7.00));
}

#[test]
fn a_projection_that_would_overflow_is_refused() {
    let q = questionnaire(QuestionnaireInput {
        current_age: 0,
        retirement_age: 120,
        annual_real_return: dec!(100),
        ..input()
    });
    let result = RetirementPlan::answered(
        RetirementPlanId::single(),
        q,
        brl(Decimal::MAX / dec!(4)),
        NOW,
    );
    assert_eq!(result.unwrap_err(), RetirementPlanError::Overflow);
}

#[test]
fn a_target_that_would_overflow_is_refused() {
    let q = questionnaire(QuestionnaireInput {
        desired_monthly_income: Decimal::MAX.trunc(),
        withdrawal_rate: dec!(0.0001),
        ..input()
    });
    let result = RetirementPlan::answered(RetirementPlanId::single(), q, brl(dec!(0)), NOW);
    assert_eq!(result.unwrap_err(), RetirementPlanError::Overflow);
}

// ---------- o patrimônio usado (RP8) ----------

#[test]
fn the_wealth_used_must_be_in_reais_and_not_negative() {
    let q = questionnaire(input());
    for (wealth, error) in [
        (
            Money::new(dec!(10), "USD").unwrap(),
            RetirementPlanError::InvalidWealth,
        ),
        (brl(dec!(-0.01)), RetirementPlanError::InvalidWealth),
    ] {
        let result = RetirementPlan::answered(RetirementPlanId::single(), q.clone(), wealth, NOW);
        assert_eq!(result.unwrap_err(), error);
    }
}

#[test]
fn the_wealth_used_keeps_its_exact_amount() {
    let plan = plan_with(
        QuestionnaireInput {
            current_age: 30,
            retirement_age: 31,
            monthly_contribution: dec!(0),
            annual_real_return: dec!(0),
            ..input()
        },
        dec!(10.123456),
    );
    assert_eq!(plan.result().wealth_used().amount(), dec!(10.123456));
    assert_eq!(plan.result().projected_amount(), dec!(10.12));
}

// ---------- as respostas (RP2, RP3) ----------

#[test]
fn the_answers_are_the_six_questions_with_fixed_keys() {
    let q = questionnaire(QuestionnaireInput {
        desired_monthly_income: dec!(5000.50),
        annual_real_return: dec!(3.25),
        withdrawal_rate: dec!(4.0),
        ..input()
    });
    let pairs: Vec<(&str, &str)> = q
        .answers()
        .iter()
        .map(|a| (a.question(), a.answer()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("current_age", "30"),
            ("retirement_age", "33"),
            ("desired_monthly_income", "5000.5"),
            ("monthly_contribution", "1000"),
            ("annual_real_return", "3.25"),
            ("withdrawal_rate", "4"),
        ]
    );
    assert_eq!(q.withdrawal_rate(), dec!(4));
    assert_eq!(q.input().desired_monthly_income, dec!(5000.5));
}

#[test]
fn ages_go_from_0_to_120_and_retirement_comes_after_the_current_age() {
    let bad = [
        (121, 125, RetirementPlanError::InvalidAge),
        (30, 121, RetirementPlanError::InvalidAge),
        (40, 40, RetirementPlanError::RetirementAgeNotAfterCurrent),
        (41, 40, RetirementPlanError::RetirementAgeNotAfterCurrent),
    ];
    for (current, retirement, error) in bad {
        let e = refused(QuestionnaireInput {
            current_age: current,
            retirement_age: retirement,
            ..input()
        });
        assert_eq!(e, error, "{current} → {retirement}");
    }
    for (current, retirement) in [(0, 1), (119, 120)] {
        Questionnaire::new(QuestionnaireInput {
            current_age: current,
            retirement_age: retirement,
            ..input()
        })
        .unwrap();
    }
}

#[test]
fn the_income_is_positive_with_at_most_two_places() {
    for income in [dec!(0), dec!(-1), dec!(100.001)] {
        let e = refused(QuestionnaireInput {
            desired_monthly_income: income,
            ..input()
        });
        assert_eq!(e, RetirementPlanError::InvalidIncome, "{income}");
    }
    Questionnaire::new(QuestionnaireInput {
        desired_monthly_income: dec!(0.01),
        ..input()
    })
    .unwrap();
}

#[test]
fn the_contribution_is_zero_or_more_with_at_most_two_places() {
    for contribution in [dec!(-0.01), dec!(1.005)] {
        let e = refused(QuestionnaireInput {
            monthly_contribution: contribution,
            ..input()
        });
        assert_eq!(
            e,
            RetirementPlanError::InvalidContribution,
            "{contribution}"
        );
    }
    Questionnaire::new(QuestionnaireInput {
        monthly_contribution: dec!(0),
        ..input()
    })
    .unwrap();
}

#[test]
fn the_return_is_above_minus_100_up_to_100_with_four_places() {
    for r in [dec!(-100), dec!(-150), dec!(100.0001), dec!(1.00001)] {
        let e = refused(QuestionnaireInput {
            annual_real_return: r,
            ..input()
        });
        assert_eq!(e, RetirementPlanError::InvalidReturn, "{r}");
    }
    for r in [dec!(-99.9999), dec!(0), dec!(100)] {
        Questionnaire::new(QuestionnaireInput {
            annual_real_return: r,
            ..input()
        })
        .unwrap();
    }
}

#[test]
fn the_withdrawal_rate_is_above_0_up_to_100_with_four_places() {
    for rate in [dec!(0), dec!(-1), dec!(100.0001), dec!(4.00001)] {
        let e = refused(QuestionnaireInput {
            withdrawal_rate: rate,
            ..input()
        });
        assert_eq!(e, RetirementPlanError::InvalidWithdrawalRate, "{rate}");
    }
    for rate in [dec!(0.0001), dec!(100)] {
        Questionnaire::new(QuestionnaireInput {
            withdrawal_rate: rate,
            ..input()
        })
        .unwrap();
    }
}

// ---------- o comando e o evento (RP1, RP10) ----------

#[test]
fn answering_raises_retirement_plan_generated_with_the_result() {
    let mut plan = plan_with(input(), dec!(10000));
    assert_eq!(plan.id(), &RetirementPlanId::single());
    assert_eq!(plan.id().as_str(), "retirement");
    let events = plan.take_events();
    assert_eq!(events.len(), 1);
    let RetirementPlanEvent::RetirementPlanGenerated {
        retirement_plan_id,
        occurred_on,
        result,
    } = &events[0];
    assert_eq!(retirement_plan_id, &RetirementPlanId::single());
    assert_eq!(*occurred_on, NOW);
    assert_eq!(result, plan.result());
}

#[test]
fn answering_again_replaces_the_questionnaire_and_the_whole_result() {
    let mut plan = plan_with(input(), dec!(10000));
    plan.take_events();
    let new = QuestionnaireInput {
        withdrawal_rate: dec!(5),
        monthly_contribution: dec!(0),
        ..input()
    };
    plan.answer_questionnaire(questionnaire(new), brl(dec!(20000)), LATER)
        .unwrap();
    assert_eq!(plan.questionnaire(), &questionnaire(new));
    let r = plan.result();
    assert_eq!(r.target_amount(), dec!(1200000.00));
    // 20000 → 22000 → 24200 → 26620
    assert_eq!(r.projected_amount(), dec!(26620.00));
    assert_eq!(r.wealth_used(), brl(dec!(20000)));
    assert_eq!(r.calculated_at(), LATER);
    assert_eq!(plan.take_events().len(), 1);
}

#[test]
fn the_same_answers_again_still_raise_a_new_calculation() {
    let mut plan = plan_with(input(), dec!(10000));
    plan.take_events();
    plan.answer_questionnaire(questionnaire(input()), brl(dec!(10000)), LATER)
        .unwrap();
    let events = plan.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(plan.result().calculated_at(), LATER);
}

#[test]
fn a_refused_answer_changes_nothing_and_raises_nothing() {
    let mut plan = plan_with(input(), dec!(10000));
    plan.take_events();
    let before = plan.snapshot();
    let huge = questionnaire(QuestionnaireInput {
        current_age: 0,
        retirement_age: 120,
        annual_real_return: dec!(100),
        ..input()
    });
    assert_eq!(
        plan.answer_questionnaire(huge, brl(Decimal::MAX / dec!(4)), LATER),
        Err(RetirementPlanError::Overflow)
    );
    assert_eq!(plan.snapshot(), before);
    assert!(plan.take_events().is_empty());
}

// ---------- restore (RP2, RP7) ----------

#[test]
fn restore_gives_back_the_same_plan_without_events() {
    let plan = plan_with(input(), dec!(10000));
    let mut restored = RetirementPlan::restore(plan.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), plan.snapshot());
    assert_eq!(restored.version(), 0);
    assert!(restored.take_events().is_empty());
}

#[test]
fn restore_refuses_a_result_not_computed_from_the_answers() {
    let a = plan_with(input(), dec!(10000));
    let b = plan_with(
        QuestionnaireInput {
            withdrawal_rate: dec!(5),
            ..input()
        },
        dec!(10000),
    );
    let mixed = RetirementPlanSnapshot {
        result: b.snapshot().result,
        ..a.snapshot()
    };
    assert_eq!(
        RetirementPlan::restore(mixed).unwrap_err(),
        RetirementPlanError::InvalidSnapshot
    );
}

// ---------- a curva ano a ano (VS3) ----------

#[test]
fn the_yearly_balances_go_from_the_wealth_used_to_the_projected_amount() {
    let plan = plan_with(input(), dec!(10000));
    assert_eq!(
        plan.yearly_balances().unwrap(),
        vec![
            dec!(10000.00),
            dec!(23000.00),
            dec!(37300.00),
            dec!(53030.00)
        ]
    );
}

#[test]
fn the_yearly_balances_have_one_point_per_age_and_end_like_the_projection() {
    let mut i = input();
    i.current_age = 0;
    i.retirement_age = 120;
    i.annual_real_return = dec!(-1.5);
    // Mais de 2 casas no patrimônio: a conta usa o valor sem arredondar.
    let plan = plan_with(i, dec!(1234.5678));
    let balances = plan.yearly_balances().unwrap();
    assert_eq!(balances.len(), 121);
    assert_eq!(balances[0], dec!(1234.57));
    assert_eq!(balances[120], plan.result().projected_amount());
}

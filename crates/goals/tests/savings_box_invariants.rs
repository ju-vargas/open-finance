//! Invariantes e regras da SavingsBox (G1, G3, G10, G11, G12, G14).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod common;

use common::*;
use goals::{GoalsError, GoalsEvent, MatchKind, MovementKind, SavingsBox, SavingsBoxStatus};
use rust_decimal_macros::dec;
use time::macros::date;

// ---- Invariante: toda caixinha tem meta e prazo ----

#[test]
fn a_box_needs_a_positive_goal() {
    for goal in [dec!(0), dec!(-10)] {
        let result = SavingsBox::create(
            box_id("x"),
            details(goal, date!(2027 - 06 - 30)),
            brl(dec!(0)),
            TODAY,
            NOW,
        );
        assert_eq!(result.err(), Some(GoalsError::NonPositiveGoal), "{goal}");
    }
}

#[test]
fn the_deadline_cannot_be_in_an_earlier_month() {
    let result = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), date!(2026 - 11 - 30)),
        brl(dec!(0)),
        TODAY,
        NOW,
    );
    assert_eq!(result.err(), Some(GoalsError::DeadlineInPast));
    // Um prazo no mês atual, mesmo num dia que já passou, vale (G1: 1 mês).
    let ok = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), date!(2026 - 12 - 01)),
        brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    assert_eq!(ok.monthly_contribution(), brl(dec!(1000)));
}

#[test]
fn name_keyword_day_and_initial_amount_are_validated() {
    let deadline = date!(2027 - 06 - 30);
    let create = |d| SavingsBox::create(box_id("x"), d, brl(dec!(0)), TODAY, NOW);
    let long = "a".repeat(201);
    for name in ["", "   ", long.as_str(), "Via\u{7}gem"] {
        let mut d = details(dec!(1000), deadline);
        d.name = name;
        assert_eq!(create(d).err(), Some(GoalsError::InvalidText), "{name:?}");
    }
    let long_keyword = "K".repeat(65);
    let mut d = details(dec!(1000), deadline);
    d.match_keyword = Some(long_keyword.as_str());
    assert_eq!(create(d).err(), Some(GoalsError::InvalidText));
    for day in [0, 32] {
        let mut d = details(dec!(1000), deadline);
        d.contribution_day = Some(day);
        assert_eq!(create(d).err(), Some(GoalsError::InvalidDay), "{day}");
    }
    let negative = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), deadline),
        brl(dec!(-1)),
        TODAY,
        NOW,
    );
    assert_eq!(negative.err(), Some(GoalsError::NegativeAmount));
    let dollars = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), deadline),
        goals::Money::new(dec!(0), "USD").unwrap(),
        TODAY,
        NOW,
    );
    assert_eq!(dollars.err(), Some(GoalsError::CurrencyMismatch));
}

#[test]
fn the_keyword_is_trimmed_and_kept_in_uppercase() {
    let mut d = details(dec!(1000), date!(2027 - 06 - 30));
    d.match_keyword = Some("  caixinha viagem ");
    let b = SavingsBox::create(box_id("x"), d, brl(dec!(0)), TODAY, NOW).unwrap();
    assert_eq!(b.match_keyword(), Some("CAIXINHA VIAGEM"));
    let mut d = details(dec!(1000), date!(2027 - 06 - 30));
    d.match_keyword = Some("   ");
    let b = SavingsBox::create(box_id("x"), d, brl(dec!(0)), TODAY, NOW).unwrap();
    assert_eq!(b.match_keyword(), None);
}

#[test]
fn creating_announces_goal_deadline_and_monthly_contribution() {
    let mut b = trip_box();
    let events = b.take_events();
    assert_eq!(
        events,
        vec![GoalsEvent::SavingsBoxCreated {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
            goal: brl(dec!(1200)),
            deadline: date!(2027 - 06 - 30),
            monthly_contribution: brl(dec!(171.43)),
        }]
    );
    assert!(b.take_events().is_empty());
}

// ---- Invariante: aporte = (meta − guardado) / meses restantes (G1) ----

#[test]
fn the_monthly_contribution_counts_both_months_and_rounds_up() {
    let b = trip_box();
    // 1200 / 7 = 171,428... → 171,43
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
    assert_eq!(b.month(), december());

    let with_savings = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), date!(2027 - 01 - 15)),
        brl(dec!(400)),
        TODAY,
        NOW,
    )
    .unwrap();
    // (1000 − 400) / 2 = 300
    assert_eq!(with_savings.monthly_contribution(), brl(dec!(300)));

    let next_year = SavingsBox::create(
        box_id("y"),
        details(dec!(100), date!(2027 - 12 - 31)),
        brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    // 13 meses (dez/2026 a dez/2027): 7,692... → 7,70
    assert_eq!(next_year.monthly_contribution(), brl(dec!(7.70)));
}

#[test]
fn an_initial_amount_that_covers_the_goal_creates_a_concluded_box() {
    let b = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), date!(2027 - 06 - 30)),
        brl(dec!(1000)),
        TODAY,
        NOW,
    )
    .unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
}

#[test]
fn the_contribution_is_recalculated_when_the_month_turns() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(171.43)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.take_events();
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    // (1200 − 171,43) / 6 = 171,428... → 171,43
    assert_eq!(b.month(), january());
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::MonthlyContributionRecalculated {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
            monthly_contribution: brl(dec!(171.43)),
        }]
    );
    // Virar para o mesmo mês de novo não faz nada.
    b.turn_month(date!(2027 - 01 - 20), NOW).unwrap();
    assert!(b.take_events().is_empty());
}

#[test]
fn a_missed_month_raises_the_next_contribution() {
    let mut b = trip_box();
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    // Nada guardado em dezembro: 1200 / 6 = 200.
    assert_eq!(b.monthly_contribution(), brl(dec!(200)));
}

#[test]
fn a_passed_deadline_means_no_contribution() {
    let mut b = SavingsBox::create(
        box_id("x"),
        details(dec!(1000), date!(2026 - 12 - 31)),
        brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(b.status(), SavingsBoxStatus::DeadlinePassed);
}

// ---- G10: a base é o guardado no começo do mês ----

#[test]
fn contributions_in_the_month_do_not_change_that_months_contribution() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(100)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
    // Editar o nome recalcula sobre a mesma base: o aporte não cai.
    let mut d = details(dec!(1200), date!(2027 - 06 - 30));
    d.name = "Viagem ao Chile";
    b.update(d, NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
    assert_eq!(b.name(), "Viagem ao Chile");
}

#[test]
fn updating_goal_or_deadline_recalculates_and_announces() {
    let mut b = trip_box();
    b.take_events();
    b.update(details(dec!(1400), date!(2027 - 06 - 30)), NOW)
        .unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(200)));
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::SavingsBoxUpdated {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
            monthly_contribution: brl(dec!(200)),
        }]
    );
    let err = b.update(details(dec!(1400), date!(2026 - 11 - 30)), NOW);
    assert_eq!(err, Err(GoalsError::DeadlineInPast));
    assert_eq!(b.deadline(), date!(2027 - 06 - 30));
}

// ---- G3: cumprido quando a soma do mês chega ao aporte ----

#[test]
fn partial_contributions_add_up_to_fulfil_the_month() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 05),
        brl(dec!(100)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::InProgress);
    b.record_contribution(
        tx("t2"),
        date!(2026 - 12 - 15),
        brl(dec!(71.43)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    assert_eq!(b.contributed_in(december()), brl(dec!(171.43)));
    assert_eq!(b.status(), SavingsBoxStatus::FulfilledThisMonth);
    assert_eq!(b.saved_amount(), brl(dec!(171.43)));
}

#[test]
fn a_contribution_is_announced_with_its_transaction() {
    let mut b = trip_box();
    b.take_events();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(50)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::ContributionRecorded {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
            amount: brl(dec!(50)),
            transaction_id: tx("t1"),
            month: december(),
        }]
    );
}

#[test]
fn the_same_transaction_never_counts_twice() {
    let mut b = trip_box();
    for _ in 0..2 {
        b.record_contribution(
            tx("t1"),
            date!(2026 - 12 - 10),
            brl(dec!(50)),
            MatchKind::Keyword,
            NOW,
        )
        .unwrap();
    }
    assert_eq!(b.saved_amount(), brl(dec!(50)));
    let events = b.take_events();
    let recorded = events
        .iter()
        .filter(|e| matches!(e, GoalsEvent::ContributionRecorded { .. }))
        .count();
    assert_eq!(recorded, 1);
}

#[test]
fn a_contribution_must_be_positive() {
    let mut b = trip_box();
    for amount in [dec!(0), dec!(-5)] {
        let r = b.record_contribution(
            tx("t1"),
            date!(2026 - 12 - 10),
            brl(amount),
            MatchKind::Keyword,
            NOW,
        );
        assert_eq!(r, Err(GoalsError::NonPositiveAmount), "{amount}");
    }
}

// ---- G12: por valor e data, uma vez por mês; pela palavra-chave, várias ----

#[test]
fn amount_and_date_links_only_once_a_month() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(171.43)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
    let second = b.record_contribution(
        tx("t2"),
        date!(2026 - 12 - 11),
        brl(dec!(171.43)),
        MatchKind::AmountAndDate,
        NOW,
    );
    assert_eq!(second, Err(GoalsError::AlreadyLinkedThisMonth));
    assert_eq!(b.saved_amount(), brl(dec!(171.43)));
    // No mês seguinte vale de novo.
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    b.record_contribution(
        tx("t3"),
        date!(2027 - 01 - 10),
        brl(dec!(171.43)),
        MatchKind::AmountAndDate,
        NOW,
    )
    .unwrap();
}

// ---- G2 e G14: resgates e rendimentos ----

#[test]
fn a_withdrawal_lowers_the_saved_amount_but_not_the_months_contributions() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 05),
        brl(dec!(171.43)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.take_events();
    b.record_withdrawal(tx("t2"), date!(2026 - 12 - 15), brl(dec!(100)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount(), brl(dec!(71.43)));
    // Um resgate não desfaz o aporte cumprido (G2).
    assert_eq!(b.status(), SavingsBoxStatus::FulfilledThisMonth);
    let events = b.take_events();
    assert_eq!(events.len(), 1);
    match &events[0] {
        GoalsEvent::SavingsBoxBalanceUpdated {
            movement,
            saved_amount,
            ..
        } => {
            assert_eq!(movement.kind, MovementKind::Withdrawal);
            assert_eq!(movement.amount, brl(dec!(100)));
            assert_eq!(movement.month, december());
            assert_eq!(*saved_amount, brl(dec!(71.43)));
        }
        other => panic!("evento inesperado: {other:?}"),
    }
    // A mesma transação não resgata duas vezes.
    b.record_withdrawal(tx("t2"), date!(2026 - 12 - 15), brl(dec!(100)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount(), brl(dec!(71.43)));
}

#[test]
fn a_withdrawal_cannot_take_more_than_was_saved() {
    let mut b = trip_box();
    let r = b.record_withdrawal(tx("t2"), date!(2026 - 12 - 15), brl(dec!(1)), NOW);
    assert_eq!(r, Err(GoalsError::NegativeSavedAmount));
}

#[test]
fn a_yield_can_be_a_gain_or_a_loss_but_not_zero() {
    let mut b = trip_box();
    b.record_yield(brl(dec!(10)), TODAY, NOW).unwrap();
    assert_eq!(b.saved_amount(), brl(dec!(10)));
    b.record_yield(brl(dec!(-4)), TODAY, NOW).unwrap();
    assert_eq!(b.saved_amount(), brl(dec!(6)));
    assert_eq!(
        b.record_yield(brl(dec!(0)), TODAY, NOW),
        Err(GoalsError::ZeroYield)
    );
    assert_eq!(
        b.record_yield(brl(dec!(-7)), TODAY, NOW),
        Err(GoalsError::NegativeSavedAmount)
    );
    assert_eq!(b.saved_amount(), brl(dec!(6)));
    let kinds: Vec<_> = b
        .take_events()
        .into_iter()
        .filter_map(|e| match e {
            GoalsEvent::SavingsBoxBalanceUpdated { movement, .. } => Some(movement.kind),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, vec![MovementKind::Yield, MovementKind::Yield]);
}

#[test]
fn reaching_the_goal_concludes_the_box() {
    let mut b = SavingsBox::create(
        box_id("x"),
        details(dec!(100), date!(2027 - 06 - 30)),
        brl(dec!(90)),
        TODAY,
        NOW,
    )
    .unwrap();
    b.record_yield(brl(dec!(10)), TODAY, NOW).unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
}

// ---- G9: encerrar ----

#[test]
fn a_closed_box_has_no_contribution_and_accepts_nothing() {
    let mut b = trip_box();
    b.take_events();
    b.close(NOW).unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Closed);
    assert!(b.is_closed());
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::SavingsBoxClosed {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
        }]
    );
    // Encerrar de novo não levanta outro evento.
    b.close(NOW).unwrap();
    assert!(b.take_events().is_empty());
    let r = b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 10),
        brl(dec!(50)),
        MatchKind::Keyword,
        NOW,
    );
    assert_eq!(r, Err(GoalsError::Closed));
    assert_eq!(
        b.update(details(dec!(10), date!(2027 - 06 - 30)), NOW),
        Err(GoalsError::Closed)
    );
    assert_eq!(
        b.record_yield(brl(dec!(1)), TODAY, NOW),
        Err(GoalsError::Closed)
    );
    // A virada do mês não reabre nem anuncia nada.
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    assert!(b.take_events().is_empty());
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
}

#[test]
fn withdrawals_and_yields_in_the_month_do_not_change_the_base() {
    let mut b = trip_box();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 05),
        brl(dec!(171.43)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    b.record_withdrawal(tx("t2"), date!(2026 - 12 - 15), brl(dec!(100)), NOW)
        .unwrap();
    b.record_yield(brl(dec!(3)), TODAY, NOW).unwrap();
    // Editar recalcula sobre o guardado no começo do mês, que era zero.
    b.update(details(dec!(1200), date!(2027 - 06 - 30)), NOW)
        .unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
}

#[test]
fn a_box_below_the_goal_with_no_contribution_due_is_not_fulfilled() {
    let mut b = SavingsBox::create(
        box_id("x"),
        details(dec!(100), date!(2027 - 06 - 30)),
        brl(dec!(100)),
        START_OF_MONTH,
        NOW,
    )
    .unwrap();
    let mut d = details(dec!(100), date!(2027 - 06 - 30));
    d.match_keyword = Some("CAIXINHA");
    b.update(d, NOW).unwrap();
    b.record_withdrawal(tx("t1"), date!(2026 - 12 - 15), brl(dec!(10)), NOW)
        .unwrap();
    // Aporte zero neste mês (a base era a meta), mas nada foi aportado.
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(b.status(), SavingsBoxStatus::InProgress);
}

#[test]
fn a_late_contribution_is_announced_with_its_own_month() {
    let mut b = trip_box();
    b.turn_month(date!(2027 - 01 - 02), NOW).unwrap();
    b.take_events();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 28),
        brl(dec!(50)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    // G16: o aporte é de dezembro, mesmo chegando em janeiro.
    match b.take_events().as_slice() {
        [GoalsEvent::ContributionRecorded { month, .. }] => assert_eq!(*month, december()),
        other => panic!("eventos inesperados: {other:?}"),
    }
    assert_eq!(b.contributed_in(january()), brl(dec!(0)));
}

// ---- Só depois da criação (SL5) ----

/// A caixinha de viagem criada hoje, sem o evento da criação.
fn new_trip_box() -> SavingsBox {
    let mut b = SavingsBox::create(
        box_id("viagem"),
        details(dec!(1200), date!(2027 - 06 - 30)),
        brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    b.take_events();
    b
}

#[test]
fn a_contribution_dated_before_the_creation_is_refused() {
    let mut b = new_trip_box();
    let err = b
        .record_contribution(
            tx("old"),
            date!(2026 - 12 - 19),
            brl(dec!(100)),
            MatchKind::Keyword,
            NOW,
        )
        .unwrap_err();
    assert_eq!(err, GoalsError::BeforeCreation);
    assert_eq!(b.saved_amount().amount(), dec!(0));
    assert!(b.take_events().is_empty());
}

#[test]
fn a_withdrawal_dated_before_the_creation_is_refused() {
    let mut b = new_trip_box();
    b.record_contribution(tx("t1"), TODAY, brl(dec!(100)), MatchKind::Keyword, NOW)
        .unwrap();
    let err = b
        .record_withdrawal(tx("old"), date!(2026 - 11 - 30), brl(dec!(50)), NOW)
        .unwrap_err();
    assert_eq!(err, GoalsError::BeforeCreation);
}

#[test]
fn a_contribution_on_the_creation_day_counts() {
    let mut b = new_trip_box();
    let before = b.saved_amount().amount();
    b.record_contribution(tx("t1"), TODAY, brl(dec!(100)), MatchKind::Keyword, NOW)
        .unwrap();
    assert_eq!(b.saved_amount().amount(), before + dec!(100));
}

// ---- CO1: caixinha concluída não tem aporte a fazer ----

fn recalculated_to_zero() -> GoalsEvent {
    GoalsEvent::MonthlyContributionRecalculated {
        savings_box_id: box_id("viagem"),
        occurred_on: NOW,
        monthly_contribution: brl(dec!(0)),
    }
}

#[test]
fn a_yield_that_reaches_the_goal_clears_the_contribution_cc1() {
    let mut b = trip_box();
    b.take_events();
    b.record_yield(brl(dec!(1199.99)), TODAY, NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)), "falta 0,01");
    assert_eq!(b.take_events().len(), 1);

    b.record_yield(brl(dec!(0.01)), TODAY, NOW).unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    let events = b.take_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events.last(), Some(&recalculated_to_zero()));

    // Já está em zero: um rendimento a mais não avisa de novo.
    b.record_yield(brl(dec!(1)), TODAY, NOW).unwrap();
    assert_eq!(b.take_events().len(), 1);
}

#[test]
fn lowering_the_goal_to_what_is_saved_clears_the_contribution_cc1() {
    let mut b = trip_box();
    b.record_yield(brl(dec!(16.20)), TODAY, NOW).unwrap();
    b.take_events();
    b.update(details(dec!(16.20), date!(2027 - 06 - 30)), NOW)
        .unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(
        b.take_events(),
        vec![GoalsEvent::SavingsBoxUpdated {
            savings_box_id: box_id("viagem"),
            occurred_on: NOW,
            monthly_contribution: brl(dec!(0)),
        }]
    );
}

#[test]
fn a_partial_contribution_that_reaches_the_goal_clears_the_rest_cc1() {
    let mut b = trip_box();
    b.record_yield(brl(dec!(1100)), TODAY, NOW).unwrap();
    b.take_events();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 20),
        brl(dec!(100)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    assert_eq!(b.take_events().last(), Some(&recalculated_to_zero()));
}

#[test]
fn a_fulfilled_contribution_stays_when_the_box_concludes_cc1() {
    let mut b = trip_box();
    b.take_events();
    b.record_contribution(
        tx("t1"),
        date!(2026 - 12 - 20),
        brl(dec!(1200)),
        MatchKind::Keyword,
        NOW,
    )
    .unwrap();
    assert_eq!(b.status(), SavingsBoxStatus::Concluded);
    assert_eq!(b.monthly_contribution(), brl(dec!(171.43)));
    assert_eq!(b.take_events().len(), 1);
}

#[test]
fn a_loss_after_concluding_waits_for_the_next_month_cc1() {
    let mut b = trip_box();
    b.record_yield(brl(dec!(1200)), TODAY, NOW).unwrap();
    b.record_yield(brl(dec!(-60)), TODAY, NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(0)));
    b.turn_month(date!(2027 - 01 - 01), NOW).unwrap();
    assert_eq!(b.monthly_contribution(), brl(dec!(10)), "60 / 6");
}

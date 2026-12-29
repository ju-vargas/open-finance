//! Invariantes do Avatar e as regras das reações (A1–A3, AV2, AV3, AV11–AV13).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use avatar::{Avatar, AvatarId, AvatarState, FixedBillId, SavingsBoxId, YearMonth};
use time::{Date, Month, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn december() -> YearMonth {
    YearMonth::new(2026, Month::December)
}

fn november() -> YearMonth {
    YearMonth::new(2026, Month::November)
}

fn bill(id: &str) -> FixedBillId {
    FixedBillId::new(id).unwrap()
}

fn sbox(id: &str) -> SavingsBoxId {
    SavingsBoxId::new(id).unwrap()
}

fn fresh() -> Avatar {
    Avatar::start(AvatarId::single(), TODAY)
}

fn limit_failed(a: &mut Avatar) {
    a.record_daily_limit(TODAY, false, TODAY);
}

fn bill_failed(a: &mut Avatar) {
    a.fixed_bill_overdue(bill("aluguel"), december(), TODAY);
}

// ---------- invariantes ----------

#[test]
fn the_avatar_has_three_states_each_with_its_color() {
    let all = [AvatarState::Bem, AvatarState::Atencao, AvatarState::Mal];
    let values: Vec<_> = all.iter().map(AvatarState::value).collect();
    let colors: Vec<_> = all.iter().map(AvatarState::color).collect();
    assert_eq!(values, ["bem", "atenção", "mal"]);
    assert_eq!(colors, ["verde", "amarelo", "vermelho"]);
}

#[test]
fn a_new_avatar_is_bem() {
    let a = fresh();
    assert_eq!(a.state(), AvatarState::Bem);
    assert!(a.daily_limit_met());
    assert!(a.goals_and_bills_met());
}

#[test]
fn it_is_atencao_when_only_the_daily_limit_failed() {
    let mut a = fresh();
    limit_failed(&mut a);
    assert!(!a.daily_limit_met());
    assert!(a.goals_and_bills_met());
    assert_eq!(a.state(), AvatarState::Atencao);
}

#[test]
fn it_is_atencao_when_only_the_goals_and_bills_failed() {
    let mut a = fresh();
    bill_failed(&mut a);
    assert!(a.daily_limit_met());
    assert!(!a.goals_and_bills_met());
    assert_eq!(a.state(), AvatarState::Atencao);
}

#[test]
fn it_is_mal_when_both_failed() {
    let mut a = fresh();
    limit_failed(&mut a);
    bill_failed(&mut a);
    assert_eq!(a.state(), AvatarState::Mal);
}

#[test]
fn it_is_bem_again_when_both_are_met_again() {
    let mut a = fresh();
    limit_failed(&mut a);
    bill_failed(&mut a);
    a.record_daily_limit(TODAY, true, TODAY);
    a.fixed_bill_paid(bill("aluguel"), december(), TODAY);
    assert_eq!(a.state(), AvatarState::Bem);
}

// ---------- limite do dia (AV2, AV11) ----------

#[test]
fn a_result_for_another_day_changes_nothing() {
    let mut a = fresh();
    a.record_daily_limit(date!(2026 - 12 - 16), false, TODAY);
    assert!(a.daily_limit_met());
}

#[test]
fn the_latest_result_of_the_day_wins() {
    let mut a = fresh();
    limit_failed(&mut a);
    a.record_daily_limit(TODAY, true, TODAY);
    assert!(a.daily_limit_met());
}

// ---------- pendências (AV2) ----------

#[test]
fn a_missed_contribution_is_a_pendency_until_it_is_recorded() {
    let mut a = fresh();
    a.contribution_missed(sbox("viagem"), december(), TODAY);
    assert!(!a.goals_and_bills_met());
    assert_eq!(a.missed_contributions().len(), 1);
    a.contribution_recorded(sbox("viagem"), december(), TODAY);
    assert!(a.goals_and_bills_met());
}

#[test]
fn the_payment_of_another_item_does_not_clear_the_pendency() {
    let mut a = fresh();
    bill_failed(&mut a);
    a.fixed_bill_paid(bill("luz"), december(), TODAY);
    a.contribution_recorded(sbox("aluguel"), december(), TODAY);
    assert!(!a.goals_and_bills_met());
}

#[test]
fn a_bill_and_a_box_with_the_same_id_are_different_pendencies() {
    let mut a = fresh();
    a.fixed_bill_overdue(bill("x"), december(), TODAY);
    a.contribution_missed(sbox("x"), december(), TODAY);
    a.fixed_bill_paid(bill("x"), december(), TODAY);
    assert!(!a.goals_and_bills_met());
    assert_eq!(a.missed_contributions().len(), 1);
    assert!(a.overdue_fixed_bills().is_empty());
}

#[test]
fn events_of_another_month_change_nothing() {
    let mut a = fresh();
    a.fixed_bill_overdue(bill("aluguel"), november(), TODAY);
    a.contribution_missed(sbox("viagem"), november(), TODAY);
    assert!(a.goals_and_bills_met());

    bill_failed(&mut a);
    a.fixed_bill_paid(bill("aluguel"), november(), TODAY);
    assert!(!a.goals_and_bills_met());
    a.contribution_missed(sbox("viagem"), december(), TODAY);
    a.contribution_recorded(sbox("viagem"), november(), TODAY);
    assert_eq!(a.missed_contributions().len(), 1);
}

#[test]
fn removing_the_bill_or_closing_the_box_clears_its_pendency() {
    let mut a = fresh();
    bill_failed(&mut a);
    a.contribution_missed(sbox("viagem"), december(), TODAY);
    a.fixed_bill_removed(bill("aluguel"), TODAY);
    assert!(a.overdue_fixed_bills().is_empty());
    a.savings_box_closed(sbox("viagem"), TODAY);
    assert!(a.goals_and_bills_met());
}

#[test]
fn the_same_event_twice_gives_the_same_state() {
    let mut once = fresh();
    bill_failed(&mut once);
    limit_failed(&mut once);
    let mut twice = fresh();
    for _ in 0..2 {
        bill_failed(&mut twice);
        limit_failed(&mut twice);
    }
    assert_eq!(once.snapshot(), twice.snapshot());

    once.fixed_bill_paid(bill("aluguel"), december(), TODAY);
    twice.fixed_bill_paid(bill("aluguel"), december(), TODAY);
    twice.fixed_bill_paid(bill("aluguel"), december(), TODAY);
    assert_eq!(once.snapshot(), twice.snapshot());
}

// ---------- viradas (AV3, AV13) ----------

#[test]
fn a_new_day_resets_the_daily_limit() {
    let mut a = fresh();
    limit_failed(&mut a);
    a.turn(date!(2026 - 12 - 18));
    assert!(a.daily_limit_met());
    assert_eq!(a.day(), date!(2026 - 12 - 18));
}

#[test]
fn a_new_day_keeps_the_pendencies_of_the_month() {
    let mut a = fresh();
    bill_failed(&mut a);
    a.turn(date!(2026 - 12 - 31));
    assert!(!a.goals_and_bills_met());
}

#[test]
fn a_new_month_clears_the_pendencies() {
    let mut a = fresh();
    bill_failed(&mut a);
    a.contribution_missed(sbox("viagem"), december(), TODAY);
    a.turn(date!(2027 - 01 - 01));
    assert!(a.goals_and_bills_met());
    assert_eq!(a.state(), AvatarState::Bem);
}

#[test]
fn every_command_turns_the_day_first() {
    let mut a = fresh();
    limit_failed(&mut a);
    bill_failed(&mut a);
    let tomorrow = date!(2026 - 12 - 18);
    a.contribution_missed(sbox("viagem"), december(), tomorrow);
    assert!(a.daily_limit_met());
    assert_eq!(a.day(), tomorrow);

    let mut b = fresh();
    bill_failed(&mut b);
    // O aporte de janeiro chega com o dia de janeiro: a pendência de
    // dezembro já saiu na virada, e a de janeiro entra.
    b.contribution_missed(
        sbox("viagem"),
        YearMonth::new(2027, Month::January),
        date!(2027 - 01 - 11),
    );
    assert!(b.overdue_fixed_bills().is_empty());
    assert_eq!(b.missed_contributions().len(), 1);
}

#[test]
fn yesterdays_result_arriving_today_changes_nothing() {
    let mut a = fresh();
    a.record_daily_limit(TODAY, false, date!(2026 - 12 - 18));
    assert!(a.daily_limit_met());
}

#[test]
fn a_clock_going_back_does_not_turn() {
    let mut a = fresh();
    limit_failed(&mut a);
    bill_failed(&mut a);
    a.turn(date!(2026 - 11 - 30));
    assert_eq!(a.day(), TODAY);
    assert_eq!(a.state(), AvatarState::Mal);
}

// ---------- estado guardado (AV12) ----------

#[test]
fn restore_gives_back_the_same_avatar() {
    let mut a = fresh();
    limit_failed(&mut a);
    a.contribution_missed(sbox("viagem"), december(), TODAY);
    a.set_version(4);
    let mut b = Avatar::restore(a.snapshot());
    b.set_version(4);
    assert_eq!(b.snapshot(), a.snapshot());
    assert_eq!(b.state(), AvatarState::Mal);
    assert_eq!(b.id(), &AvatarId::single());
}

#[test]
fn ids_are_validated() {
    assert!(FixedBillId::new("").is_err());
    assert!(SavingsBoxId::new("  ").is_err());
    assert!(FixedBillId::new("a\nb").is_err());
    assert!(SavingsBoxId::new(&"x".repeat(129)).is_err());
    assert!(AvatarId::new("").is_err());
    assert!(FixedBillId::new("aluguel").is_ok());
}

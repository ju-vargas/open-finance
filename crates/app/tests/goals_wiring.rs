//! Goals ligado a Ingestion e ao Daily Limit (GW1–GW8): reconhecimento,
//! empates, virada do mês, reações do limite e os serviços para a tela.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::{Arc, Barrier};
use std::thread;

use app::{
    App, AppError, FixedBillInput, GoalCandidateKind, SavingsBoxInput, SavingsBoxStatusView,
};
use common::*;
use rust_decimal_macros::dec;
use time::macros::date;

/// R$ 1.500,00 na conta em 17/12: 15 dias, R$ 100,00 por dia.
fn app_with_balance() -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(1500))], vec![]));
    app.sync_open_finance(&source).unwrap();
    (app, source)
}

fn limit(app: &App<ManualClock>) -> String {
    app.today_limit().unwrap().limit
}

/// Meta de R$ 1.500,00 até fevereiro: dezembro, janeiro e fevereiro, R$ 500,00
/// por mês (G1).
fn trip<'a>() -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(1500),
        deadline: date!(2027 - 02 - 28),
        contribution_day: None,
        match_keyword: Some("caixinha viagem"),
    }
}

fn bill<'a>(
    description: &'a str,
    amount: rust_decimal::Decimal,
    due_day: u8,
) -> FixedBillInput<'a> {
    FixedBillInput {
        description,
        amount,
        due_day,
        match_keyword: None,
    }
}

fn sync(
    source: &FakeSource,
    app: &App<ManualClock>,
    balance: rust_decimal::Decimal,
    txs: Vec<ingestion::SourceTransaction>,
) {
    source.set(snapshot(vec![src_account("c", balance)], txs));
    app.sync_open_finance(source).unwrap();
}

// ---- Caixinha e conta fixa entram no limite (GW1) ----

#[test]
fn a_new_box_takes_its_monthly_contribution_out_of_the_limit() {
    let (app, _) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    // (1500 − 500) / 15 = 66,66
    assert_eq!(limit(&app), "66.66");
    let boxes = app.savings_boxes().unwrap();
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].monthly_contribution, "500.00");
    assert_eq!(boxes[0].status, SavingsBoxStatusView::InProgress);
    assert_eq!(
        app.limit_breakdown().unwrap().pending_goal_contributions,
        "500.00"
    );
}

#[test]
fn a_new_bill_takes_its_amount_out_and_editing_it_changes_the_limit() {
    let (app, _) = app_with_balance();
    app.register_fixed_bill("aluguel", bill("Aluguel", dec!(600), 20))
        .unwrap();
    assert_eq!(limit(&app), "60.00");
    app.update_fixed_bill("aluguel", bill("Aluguel", dec!(300), 20))
        .unwrap();
    assert_eq!(limit(&app), "80.00");
    assert_eq!(app.fixed_bills().unwrap()[0].amount, "300.00");
}

#[test]
fn removing_a_bill_and_closing_a_box_give_the_money_back_gw4() {
    let (app, _) = app_with_balance();
    app.register_fixed_bill("aluguel", bill("Aluguel", dec!(600), 20))
        .unwrap();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    app.remove_fixed_bill("aluguel").unwrap();
    app.close_savings_box("viagem").unwrap();
    assert_eq!(limit(&app), "100.00");
    assert!(app.fixed_bills().unwrap().is_empty());
    assert!(app.savings_boxes().unwrap().is_empty());
    // Encerrar e remover de novo não muda nada.
    app.close_savings_box("viagem").unwrap();
    app.remove_fixed_bill("aluguel").unwrap();
    assert_eq!(limit(&app), "100.00");
}

#[test]
fn invalid_input_is_refused_without_changing_anything() {
    let (app, _) = app_with_balance();
    let mut bad = trip();
    bad.goal = dec!(0);
    assert_eq!(
        app.create_savings_box("viagem", bad, dec!(0)),
        Err(AppError::InvalidSavingsBox)
    );
    assert_eq!(
        app.register_fixed_bill("luz", bill("Luz", dec!(100), 32)),
        Err(AppError::InvalidFixedBill)
    );
    assert_eq!(
        app.close_savings_box("nada"),
        Err(AppError::UnknownSavingsBox)
    );
    assert_eq!(
        app.remove_fixed_bill("nada"),
        Err(AppError::UnknownFixedBill)
    );
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    assert_eq!(
        app.create_savings_box("viagem", trip(), dec!(0)),
        Err(AppError::DuplicateId)
    );
    assert_eq!(
        app.record_savings_box_yield("viagem", dec!(0)),
        Err(AppError::InvalidYield)
    );
    assert_eq!(limit(&app), "66.66");
}

// ---- Reconhecimento (GW1, D5) ----

#[test]
fn an_imported_contribution_is_recognized_and_is_not_spending() {
    let (app, source) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    sync(
        &source,
        &app,
        dec!(1000),
        vec![src_tx("t1", "c", TODAY, dec!(-500), "PIX CAIXINHA VIAGEM")],
    );
    let view = app.today_limit().unwrap();
    assert_eq!(view.spent, "0.00");
    // (1000 − 0) / 15 = 66,66: o aporte já saiu da conta e não falta mais.
    assert_eq!(view.limit, "66.66");
    let b = &app.savings_boxes().unwrap()[0];
    assert_eq!(b.saved, "500.00");
    assert_eq!(b.contributed_this_month, "500.00");
    assert_eq!(b.status, SavingsBoxStatusView::FulfilledThisMonth);
}

#[test]
fn an_imported_bill_payment_marks_the_bill_paid() {
    let (app, source) = app_with_balance();
    app.register_fixed_bill("aluguel", bill("Aluguel", dec!(600), 17))
        .unwrap();
    sync(
        &source,
        &app,
        dec!(900),
        vec![src_tx("t1", "c", TODAY, dec!(-600), "BOLETO IMOBILIARIA")],
    );
    assert!(app.fixed_bills().unwrap()[0].paid_this_month);
    assert_eq!(app.today_limit().unwrap().spent, "0.00");
    assert_eq!(limit(&app), "60.00");
}

#[test]
fn a_withdrawal_by_keyword_lowers_what_was_saved() {
    let (app, source) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(300)).unwrap();
    sync(
        &source,
        &app,
        dec!(1600),
        vec![src_tx(
            "t1",
            "c",
            TODAY,
            dec!(100),
            "RESGATE CAIXINHA VIAGEM",
        )],
    );
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "200.00");
}

#[test]
fn a_late_contribution_from_last_month_does_not_lower_this_months_g16() {
    let (app, source) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    app.clock().set(date!(2027 - 01 - 02));
    sync(
        &source,
        &app,
        dec!(1000),
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 12 - 28),
            dec!(-500),
            "CAIXINHA VIAGEM",
        )],
    );
    // O aporte de janeiro foi calculado na virada (1500 / 2 = 750), antes de o
    // aporte atrasado de dezembro chegar, e ele não desconta janeiro.
    assert_eq!(
        app.limit_breakdown().unwrap().pending_goal_contributions,
        "750.00"
    );
    assert_eq!(
        app.savings_boxes().unwrap()[0].contributed_this_month,
        "0.00"
    );
}

#[test]
fn the_same_import_delivered_twice_links_once() {
    let (app, source) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    let tx = src_tx("t1", "c", TODAY, dec!(-200), "CAIXINHA VIAGEM");
    sync(&source, &app, dec!(1300), vec![tx.clone()]);
    sync(&source, &app, dec!(1300), vec![tx]);
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "200.00");
    assert_eq!(
        app.limit_breakdown().unwrap().pending_goal_contributions,
        "300.00"
    );
}

// ---- Virada do mês (GW2) ----

#[test]
fn the_box_recalculates_on_the_first_use_of_a_new_month() {
    let (app, _) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    app.clock().set(date!(2027 - 01 - 02));
    // Nada guardado: 1500 / 2 meses = 750.
    assert_eq!(
        app.limit_breakdown().unwrap().pending_goal_contributions,
        "750.00"
    );
    assert_eq!(
        app.savings_boxes().unwrap()[0].monthly_contribution,
        "750.00"
    );
}

// ---- Empates (GW5) ----

fn tied_app() -> (App<ManualClock>, FakeSource) {
    let (app, source) = app_with_balance();
    app.register_fixed_bill("luz", bill("Luz", dec!(100), 15))
        .unwrap();
    app.register_fixed_bill("agua", bill("Água", dec!(100), 16))
        .unwrap();
    sync(
        &source,
        &app,
        dec!(1400),
        vec![src_tx("t1", "c", TODAY, dec!(-100), "DEBITO AUTOMATICO")],
    );
    (app, source)
}

#[test]
fn a_tie_waits_for_a_choice_and_links_nothing_alone() {
    let (app, source) = tied_app();
    let ties = app.goal_ties().unwrap();
    assert_eq!(ties.len(), 1);
    assert_eq!(ties[0].transaction_id, "t1");
    assert_eq!(ties[0].amount, "-100.00");
    assert_eq!(ties[0].description, "DEBITO AUTOMATICO");
    let mut names: Vec<&str> = ties[0].candidates.iter().map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Luz", "Água"]);
    assert!(
        ties[0]
            .candidates
            .iter()
            .all(|c| c.kind == GoalCandidateKind::FixedBill)
    );
    assert!(
        app.fixed_bills()
            .unwrap()
            .iter()
            .all(|b| !b.paid_this_month)
    );
    // A mesma transação de novo não cria outro empate.
    sync(
        &source,
        &app,
        dec!(1400),
        vec![src_tx("t1", "c", TODAY, dec!(-100), "DEBITO AUTOMATICO")],
    );
    assert_eq!(app.goal_ties().unwrap().len(), 1);
}

#[test]
fn choosing_a_candidate_links_it_and_clears_the_tie() {
    let (app, _) = tied_app();
    app.resolve_goal_tie("t1", GoalCandidateKind::FixedBill, "luz")
        .unwrap();
    assert!(app.goal_ties().unwrap().is_empty());
    let bills = app.fixed_bills().unwrap();
    let luz = bills.iter().find(|b| b.id == "luz").unwrap();
    let agua = bills.iter().find(|b| b.id == "agua").unwrap();
    assert!(luz.paid_this_month);
    assert!(!agua.paid_this_month);
    assert_eq!(app.today_limit().unwrap().spent, "0.00");
    assert_eq!(
        app.resolve_goal_tie("t1", GoalCandidateKind::FixedBill, "agua"),
        Err(AppError::UnknownTie)
    );
}

#[test]
fn a_choice_outside_the_candidates_is_refused_and_the_tie_stays() {
    let (app, _) = tied_app();
    assert_eq!(
        app.resolve_goal_tie("t1", GoalCandidateKind::Contribution, "luz"),
        Err(AppError::TieChoiceRefused)
    );
    assert_eq!(app.goal_ties().unwrap().len(), 1);
}

#[test]
fn a_candidate_that_no_longer_fits_is_refused_and_the_tie_comes_back() {
    let (app, _) = tied_app();
    app.remove_fixed_bill("luz").unwrap();
    assert_eq!(
        app.resolve_goal_tie("t1", GoalCandidateKind::FixedBill, "luz"),
        Err(AppError::TieChoiceRefused)
    );
    assert_eq!(app.goal_ties().unwrap().len(), 1);
    app.resolve_goal_tie("t1", GoalCandidateKind::FixedBill, "agua")
        .unwrap();
}

#[test]
fn dismissing_a_tie_links_nothing() {
    let (app, _) = tied_app();
    app.dismiss_goal_tie("t1").unwrap();
    assert!(app.goal_ties().unwrap().is_empty());
    assert!(
        app.fixed_bills()
            .unwrap()
            .iter()
            .all(|b| !b.paid_this_month)
    );
    assert_eq!(app.dismiss_goal_tie("t1"), Err(AppError::UnknownTie));
}

#[test]
fn two_choices_at_the_same_time_link_the_transaction_once() {
    let (app, _) = tied_app();
    let app = Arc::new(app);
    let barrier = Arc::new(Barrier::new(2));
    let results: Vec<_> = ["luz", "agua"]
        .into_iter()
        .map(|id| {
            let (app, barrier) = (app.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                app.resolve_goal_tie("t1", GoalCandidateKind::FixedBill, id)
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(AppError::UnknownTie)));
    let paid = app
        .fixed_bills()
        .unwrap()
        .iter()
        .filter(|b| b.paid_this_month)
        .count();
    assert_eq!(paid, 1);
}

// ---- Dia padrão do aporte (GW6) ----

#[test]
fn the_default_contribution_day_is_10_and_can_change() {
    let (app, source) = app_with_balance();
    assert_eq!(app.default_contribution_day().unwrap(), 10);
    assert_eq!(
        app.set_default_contribution_day(0),
        Err(AppError::InvalidContributionDay)
    );
    assert_eq!(
        app.set_default_contribution_day(32),
        Err(AppError::InvalidContributionDay)
    );
    let mut no_keyword = trip();
    no_keyword.match_keyword = None;
    app.create_savings_box("viagem", no_keyword, dec!(0))
        .unwrap();
    // Dia 17 fica a 7 dias do dia 10: não bate por valor e data.
    sync(
        &source,
        &app,
        dec!(1000),
        vec![src_tx("t1", "c", TODAY, dec!(-500), "TED")],
    );
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "0.00");
    app.set_default_contribution_day(15).unwrap();
    assert_eq!(app.default_contribution_day().unwrap(), 15);
    sync(
        &source,
        &app,
        dec!(500),
        vec![
            src_tx("t1", "c", TODAY, dec!(-500), "TED"),
            src_tx("t2", "c", TODAY, dec!(-500), "TED 2"),
        ],
    );
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "500.00");
}

#[test]
fn a_manual_yield_raises_what_was_saved_but_not_this_months_contribution() {
    let (app, _) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    app.record_savings_box_yield("viagem", dec!(12.34)).unwrap();
    let b = &app.savings_boxes().unwrap()[0];
    assert_eq!(b.saved, "12.34");
    assert_eq!(b.monthly_contribution, "500.00");
}

#[test]
fn a_january_transfer_is_compared_with_januarys_contribution_gw2() {
    let (app, source) = app_with_balance();
    let mut no_keyword = trip();
    no_keyword.match_keyword = None;
    app.create_savings_box("viagem", no_keyword, dec!(0))
        .unwrap();
    // Dezembro pede 500; janeiro, sem nada guardado, pede 750.
    app.clock().set(date!(2027 - 01 - 10));
    sync(
        &source,
        &app,
        dec!(750),
        vec![src_tx("t1", "c", date!(2027 - 01 - 10), dec!(-750), "TED")],
    );
    let b = &app.savings_boxes().unwrap()[0];
    assert_eq!(b.monthly_contribution, "750.00");
    assert_eq!(b.saved, "750.00");
}

#[test]
fn a_late_bill_payment_from_last_month_does_not_pay_this_months_g16() {
    let (app, source) = app_with_balance();
    let mut rent = bill("Aluguel", dec!(600), 30);
    rent.match_keyword = Some("aluguel");
    app.register_fixed_bill("aluguel", rent).unwrap();
    sync(
        &source,
        &app,
        dec!(1500),
        vec![src_tx(
            "t1",
            "c",
            date!(2026 - 11 - 30),
            dec!(-600),
            "ALUGUEL NOV",
        )],
    );
    assert_eq!(app.limit_breakdown().unwrap().pending_fixed_bills, "600.00");
    assert!(!app.fixed_bills().unwrap()[0].paid_this_month);
}

#[test]
fn the_in_memory_tie_store_keeps_one_tie_per_transaction() {
    use app::{InMemoryTieStore, PendingTie, TieStore};
    use goals::{Candidate, FixedBillId, MatchKind, TransactionId};
    let store = InMemoryTieStore::default();
    let tie = |how| PendingTie {
        transaction_id: TransactionId::new("t1").unwrap(),
        how,
        candidates: vec![
            Candidate::FixedBill(FixedBillId::new("a").unwrap()),
            Candidate::FixedBill(FixedBillId::new("b").unwrap()),
        ],
    };
    store.add_tie(&tie(MatchKind::Keyword)).unwrap();
    store.add_tie(&tie(MatchKind::AmountAndDate)).unwrap();
    assert_eq!(store.ties().unwrap(), vec![tie(MatchKind::Keyword)]);
    let id = TransactionId::new("t1").unwrap();
    assert_eq!(store.take_tie(&id).unwrap(), Some(tie(MatchKind::Keyword)));
    assert_eq!(store.take_tie(&id).unwrap(), None);
}

// ---- Só aportes depois da criação (SL5) ----

#[test]
fn an_old_transfer_synced_after_the_box_was_created_is_not_a_contribution() {
    let (app, source) = app_with_balance();
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    let before = limit(&app);
    sync(
        &source,
        &app,
        dec!(1500),
        vec![src_tx(
            "antiga",
            "c",
            date!(2026 - 10 - 18),
            dec!(-300),
            "PIX CAIXINHA VIAGEM",
        )],
    );
    let boxes = app.savings_boxes().unwrap();
    assert_eq!(boxes[0].saved, "0.00");
    assert_eq!(
        app.limit_breakdown().unwrap().pending_goal_contributions,
        "500.00"
    );
    assert_eq!(limit(&app), before);
}

#[test]
fn a_box_concluded_by_a_yield_stops_lowering_the_limit_cc1() {
    let (app, _) = app_with_balance();
    let free = app.limit_breakdown().unwrap().today_limit;
    app.create_savings_box("viagem", trip(), dec!(0)).unwrap();
    let before = app.limit_breakdown().unwrap();
    assert_ne!(before.pending_goal_contributions, "0.00");
    assert_ne!(before.today_limit, free);

    app.record_savings_box_yield("viagem", trip().goal).unwrap();

    let after = app.limit_breakdown().unwrap();
    assert_eq!(after.pending_goal_contributions, "0.00");
    assert_eq!(after.today_limit, free);
}

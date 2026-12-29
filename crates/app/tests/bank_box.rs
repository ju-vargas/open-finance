//! A caixinha criada já ligada ao banco (NB2–NB4).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{App, AppError, BoxPlacement, SavingsBoxInput, SavingsBoxView};
use common::*;
use ingestion::SourcePosition;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const CDB: &str = "CDB BANCO X";
const LCI: &str = "LCI BANCO Y";

fn position(id: &str, name: &str, value: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: name.into(),
        ticker: None,
        quantity: dec!(1),
        value,
        applied: Some(value),
        asset_class: None,
        currency: "BRL".into(),
    }
}

/// CDB de R$ 1.000 e LCI de R$ 500, sem nenhuma caixinha.
fn app() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let mut s = snapshot(vec![src_account("c", dec!(1500))], vec![]);
    s.positions = Some(vec![
        position("p1", CDB, dec!(1000)),
        position("l1", LCI, dec!(500)),
    ]);
    app.sync_open_finance(&FakeSource::new(s)).unwrap();
    app
}

/// Meta de R$ 1.500 até fevereiro: três meses.
fn input(name: &str) -> SavingsBoxInput<'_> {
    SavingsBoxInput {
        name,
        goal: dec!(1500),
        deadline: date!(2027 - 02 - 28),
        contribution_day: None,
        match_keyword: None,
    }
}

fn find(app: &App<ManualClock>, id: &str) -> SavingsBoxView {
    app.savings_boxes()
        .unwrap()
        .into_iter()
        .find(|b| b.id == id)
        .unwrap()
}

fn places(app: &App<ManualClock>) -> Vec<(String, String, bool)> {
    app.bank_places()
        .unwrap()
        .into_iter()
        .map(|p| (p.asset_name, p.available, p.linked))
        .collect()
}

fn place(name: &str, available: &str, linked: bool) -> (String, String, bool) {
    (name.into(), available.into(), linked)
}

#[test]
fn a_new_box_in_an_unlinked_investment_creates_the_group_nb3() {
    let app = app();
    let placed = app
        .create_bank_savings_box("a", input("Reserva"), " cdb banco x ", dec!(300))
        .unwrap();
    assert_eq!(placed, BoxPlacement::InBank);
    let b = find(&app, "a");
    assert_eq!(b.saved, "300.00");
    assert_eq!(b.bank_group.as_deref(), Some(CDB));
    // O dinheiro já estava lá: não é aporte, e faltam 1.200 em 3 meses.
    assert_eq!(b.contributed_this_month, "0.00");
    assert_eq!(b.monthly_contribution, "400.00");
    assert_eq!(app.savings_groups().unwrap()[0].outside, "700.00");
}

#[test]
fn a_second_box_takes_its_share_from_the_outside_nb3() {
    let app = app();
    app.create_bank_savings_box("a", input("Reserva"), CDB, dec!(300))
        .unwrap();
    let placed = app
        .create_bank_savings_box("b", input("Viagem"), CDB, dec!(700))
        .unwrap();
    assert_eq!(placed, BoxPlacement::InBank);
    assert_eq!(find(&app, "a").saved, "300.00");
    let b = find(&app, "b");
    assert_eq!(
        (b.saved.as_str(), b.contributed_this_month.as_str()),
        ("700.00", "0.00")
    );
    assert_eq!(app.savings_groups().unwrap()[0].outside, "0.00");
}

#[test]
fn places_offer_the_outside_of_linked_and_the_total_of_the_others_nb2() {
    let app = app();
    assert_eq!(
        places(&app),
        [place(CDB, "1000.00", false), place(LCI, "500.00", false)]
    );
    app.create_bank_savings_box("a", input("Reserva"), LCI, dec!(200))
        .unwrap();
    assert_eq!(
        places(&app),
        [place(LCI, "300.00", true), place(CDB, "1000.00", false)]
    );
    app.create_bank_savings_box("b", input("Viagem"), LCI, dec!(300))
        .unwrap();
    assert_eq!(
        places(&app),
        [place(CDB, "1000.00", false)],
        "LCI já toda dividida"
    );
}

#[test]
fn a_refused_amount_or_investment_creates_nothing_nb4() {
    let app = app();
    app.create_bank_savings_box("a", input("Reserva"), LCI, dec!(200))
        .unwrap();
    for (name, amount) in [
        (CDB, dec!(1000.01)),
        (CDB, dec!(0)),
        (CDB, dec!(-1)),
        (LCI, dec!(300.01)),
        ("NÃO EXISTE", dec!(1)),
        ("", dec!(1)),
    ] {
        assert_eq!(
            app.create_bank_savings_box("b", input("Viagem"), name, amount),
            Err(AppError::InvalidSavingsGroup),
            "{name} {amount}"
        );
    }
    let mut wrong = input("Viagem");
    wrong.goal = dec!(0);
    assert_eq!(
        app.create_bank_savings_box("b", wrong, CDB, dec!(10)),
        Err(AppError::InvalidSavingsBox)
    );
    assert_eq!(app.savings_boxes().unwrap().len(), 1);
    assert_eq!(app.savings_groups().unwrap().len(), 1);
}

#[test]
fn the_same_form_sent_twice_creates_one_box_nb4() {
    let app = app();
    app.create_bank_savings_box("a", input("Reserva"), CDB, dec!(300))
        .unwrap();
    assert_eq!(
        app.create_bank_savings_box("a", input("Reserva"), CDB, dec!(300)),
        Err(AppError::DuplicateId)
    );
    assert_eq!(app.savings_boxes().unwrap().len(), 1);
    assert_eq!(find(&app, "a").saved, "300.00");
}

#[test]
fn a_manual_box_can_be_linked_later_nb3() {
    let app = app();
    app.create_savings_box("a", input("Reserva"), dec!(50))
        .unwrap();
    app.link_savings_box("a", CDB, dec!(300)).unwrap();
    let b = find(&app, "a");
    assert_eq!(
        (b.saved.as_str(), b.bank_group.as_deref()),
        ("300.00", Some(CDB))
    );
    // Já ligada: nem ao mesmo investimento, nem a outro.
    for name in [CDB, LCI] {
        assert_eq!(
            app.link_savings_box("a", name, dec!(10)),
            Err(AppError::InvalidSavingsGroup)
        );
    }
    assert_eq!(find(&app, "a").saved, "300.00");
}

#[test]
fn linking_an_unknown_or_closed_box_is_refused_nb3() {
    let app = app();
    app.create_savings_box("a", input("Reserva"), dec!(0))
        .unwrap();
    app.close_savings_box("a").unwrap();
    assert_eq!(
        app.link_savings_box("a", CDB, dec!(1)),
        Err(AppError::InvalidSavingsGroup)
    );
    assert_eq!(
        app.link_savings_box("x", CDB, dec!(1)),
        Err(AppError::UnknownSavingsBox)
    );
    assert!(app.savings_groups().unwrap().is_empty());
    // O mesmo num investimento já ligado.
    app.create_bank_savings_box("b", input("Viagem"), CDB, dec!(100))
        .unwrap();
    assert_eq!(
        app.link_savings_box("a", CDB, dec!(1)),
        Err(AppError::InvalidSavingsGroup)
    );
    let group = &app.savings_groups().unwrap()[0];
    assert_eq!((group.shares.len(), group.outside.as_str()), (1, "900.00"));
}

/// Duas caixinhas novas no mesmo investimento, ao mesmo tempo: as duas
/// entram se cabem; se não, a que perdeu fica manual ou nem é criada.
#[test]
fn two_boxes_at_once_in_the_same_investment_nb3_nb4() {
    for (amount, fits) in [(dec!(400), true), (dec!(600), false)] {
        for _ in 0..30 {
            let app = app();
            let barrier = std::sync::Barrier::new(2);
            let results: Vec<_> = std::thread::scope(|s| {
                let handles: Vec<_> = ["a", "b"]
                    .into_iter()
                    .map(|id| {
                        let (app, barrier) = (&app, &barrier);
                        s.spawn(move || {
                            barrier.wait();
                            app.create_bank_savings_box(id, input(id), CDB, amount)
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            let linked = results
                .iter()
                .filter(|r| **r == Ok(BoxPlacement::InBank))
                .count();
            assert_eq!(linked, if fits { 2 } else { 1 }, "{results:?}");
            let g = &app.savings_groups().unwrap()[0];
            assert_eq!(g.shares.len(), linked);
            let shares: Decimal = g
                .shares
                .iter()
                .map(|s| s.amount.parse::<Decimal>().unwrap())
                .sum();
            assert_eq!(shares + g.outside.parse::<Decimal>().unwrap(), dec!(1000));
            for (id, result) in ["a", "b"].into_iter().zip(&results) {
                match result {
                    Ok(placed) => {
                        let b = find(&app, id);
                        assert_eq!(b.saved.parse::<Decimal>().unwrap(), amount);
                        assert_eq!(b.bank_group.is_some(), *placed == BoxPlacement::InBank);
                    }
                    Err(e) => assert_eq!(*e, AppError::InvalidSavingsGroup),
                }
            }
        }
    }
}

//! Invariantes do Wealth: o total é a soma das posições; valor zero tira a
//! posição (I7); a reação aguenta evento repetido e fora de ordem (WL2–WL5).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use wealth::{
    AssetClass, ConsolidatedPosition, InvestmentPositionId, Money, PositionReading, Wealth,
    WealthError, WealthEvent, WealthId, WealthSnapshot,
};

const NOW: OffsetDateTime = datetime!(2026-12-21 12:00 UTC);

fn brl(amount: Decimal) -> Money {
    Money::new(amount, "BRL").unwrap()
}

fn reading(id: &str, value: Decimal) -> PositionReading {
    PositionReading {
        investment_position_id: InvestmentPositionId::new(id).unwrap(),
        asset_name: format!("Ativo {id}"),
        ticker: String::new(),
        value: brl(value),
        asset_class: None,
    }
}

fn sum(w: &Wealth) -> Decimal {
    w.positions().iter().map(|p| p.value().amount()).sum()
}

fn totals(events: &[WealthEvent]) -> Vec<Decimal> {
    events
        .iter()
        .map(|e| match e {
            WealthEvent::WealthConsolidated { total, .. } => total.amount(),
        })
        .collect()
}

fn empty() -> Wealth {
    let mut w = Wealth::seeded(WealthId::single(), Vec::new(), NOW);
    w.take_events();
    w
}

// ---------- criação a partir das posições (WL5) ----------

#[test]
fn seeding_sums_the_positions_and_raises_one_event() {
    let mut w = Wealth::seeded(
        WealthId::single(),
        vec![reading("a", dec!(100.50)), reading("b", dec!(200))],
        NOW,
    );
    assert_eq!(w.total(), brl(dec!(300.50)));
    assert_eq!(sum(&w), w.total().amount());
    assert_eq!(w.positions().len(), 2);
    let events = w.take_events();
    assert_eq!(totals(&events), vec![dec!(300.50)]);
    let WealthEvent::WealthConsolidated {
        wealth_id,
        occurred_on,
        ..
    } = &events[0];
    assert_eq!(wealth_id, &WealthId::single());
    assert_eq!(*occurred_on, NOW);
}

#[test]
fn seeding_leaves_out_zero_and_refused_positions() {
    let mut usd = reading("usd", dec!(10));
    usd.value = Money::new(dec!(10), "USD").unwrap();
    let mut nameless = reading("x", dec!(10));
    nameless.asset_name = "  ".into();
    let w = Wealth::seeded(
        WealthId::single(),
        vec![
            reading("a", dec!(50)),
            reading("zero", dec!(0)),
            reading("neg", dec!(-5)),
            usd,
            nameless,
        ],
        NOW,
    );
    assert_eq!(w.positions().len(), 1);
    assert_eq!(w.total(), brl(dec!(50)));
}

#[test]
fn an_empty_seed_is_a_zero_wealth() {
    let mut w = Wealth::seeded(WealthId::single(), Vec::new(), NOW);
    assert!(w.positions().is_empty());
    assert_eq!(w.total(), brl(dec!(0)));
    assert_eq!(totals(&w.take_events()), vec![dec!(0)]);
}

#[test]
fn a_seed_that_would_overflow_keeps_the_positions_that_fit() {
    let w = Wealth::seeded(
        WealthId::single(),
        vec![reading("a", Decimal::MAX), reading("b", Decimal::MAX)],
        NOW,
    );
    assert_eq!(w.positions().len(), 1);
    assert_eq!(sum(&w), w.total().amount());
}

// ---------- reação ao InvestmentPositionUpdated ----------

#[test]
fn a_new_position_enters_and_the_total_follows() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    w.apply_position_updated(reading("b", dec!(23.45)), NOW, NOW)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(123.45)));
    assert_eq!(sum(&w), w.total().amount());
    assert_eq!(totals(&w.take_events()), vec![dec!(100), dec!(123.45)]);
}

#[test]
fn an_update_replaces_the_value_and_the_name() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    let mut changed = reading("a", dec!(80));
    changed.asset_name = "Novo nome".into();
    changed.ticker = "PETR4".into();
    let later = NOW + Duration::days(1);
    w.apply_position_updated(changed, later, later).unwrap();
    assert_eq!(w.total(), brl(dec!(80)));
    let p = &w.positions()[0];
    assert_eq!(p.asset_name(), "Novo nome");
    assert_eq!(p.ticker(), "PETR4");
    assert_eq!(p.occurred_on(), Some(later));
}

#[test]
fn a_zero_value_removes_the_position() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    w.apply_position_updated(reading("b", dec!(50)), NOW, NOW)
        .unwrap();
    w.take_events();
    w.apply_position_updated(reading("a", dec!(0)), NOW, NOW)
        .unwrap();
    assert_eq!(w.positions().len(), 1);
    assert_eq!(w.positions()[0].investment_position_id().as_str(), "b");
    assert_eq!(w.total(), brl(dec!(50)));
    assert_eq!(totals(&w.take_events()), vec![dec!(50)]);
}

#[test]
fn a_zero_value_for_an_unknown_position_changes_nothing() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(0)), NOW, NOW)
        .unwrap();
    assert!(w.positions().is_empty());
    assert!(w.take_events().is_empty());
}

#[test]
fn the_same_event_twice_changes_nothing_the_second_time() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    let before = w.snapshot();
    w.take_events();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    assert_eq!(w.snapshot(), before);
    assert!(w.take_events().is_empty());
}

#[test]
fn an_older_event_for_the_same_position_is_ignored() {
    let mut w = empty();
    let later = NOW + Duration::hours(1);
    w.apply_position_updated(reading("a", dec!(100)), later, later)
        .unwrap();
    w.take_events();
    w.apply_position_updated(reading("a", dec!(70)), NOW, later)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(100)));
    assert!(w.take_events().is_empty());
    // Inclusive um zero antigo: a posição não sai.
    w.apply_position_updated(reading("a", dec!(0)), NOW, later)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(100)));
}

#[test]
fn an_event_with_the_same_time_is_applied() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    w.apply_position_updated(reading("a", dec!(90)), NOW, NOW)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(90)));
}

#[test]
fn an_older_event_for_another_position_still_counts() {
    let mut w = empty();
    let later = NOW + Duration::hours(1);
    w.apply_position_updated(reading("a", dec!(100)), later, later)
        .unwrap();
    w.apply_position_updated(reading("b", dec!(5)), NOW, later)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(105)));
}

#[test]
fn a_seeded_position_accepts_any_event() {
    let mut w = Wealth::seeded(WealthId::single(), vec![reading("a", dec!(100))], NOW);
    assert_eq!(w.positions()[0].occurred_on(), None);
    let earlier = NOW - Duration::days(30);
    w.apply_position_updated(reading("a", dec!(60)), earlier, NOW)
        .unwrap();
    assert_eq!(w.total(), brl(dec!(60)));
}

#[test]
fn the_total_is_always_the_sum_over_a_sequence() {
    let mut w = empty();
    let steps = [
        ("a", dec!(10)),
        ("b", dec!(20.01)),
        ("a", dec!(15)),
        ("c", dec!(0.99)),
        ("b", dec!(0)),
        ("c", dec!(3)),
        ("a", dec!(0)),
    ];
    for (i, (id, value)) in steps.into_iter().enumerate() {
        let at = NOW + Duration::minutes(i64::try_from(i).unwrap());
        w.apply_position_updated(reading(id, value), at, at)
            .unwrap();
        assert_eq!(sum(&w), w.total().amount(), "depois do passo {i}");
    }
    assert_eq!(w.total(), brl(dec!(3)));
}

#[test]
fn positions_come_ordered_by_id() {
    let mut w = empty();
    for id in ["c", "a", "b"] {
        w.apply_position_updated(reading(id, dec!(1)), NOW, NOW)
            .unwrap();
    }
    let ids: Vec<_> = w
        .positions()
        .iter()
        .map(|p| p.investment_position_id().as_str().to_owned())
        .collect();
    assert_eq!(ids, ["a", "b", "c"]);
}

// ---------- recusas (WL3) ----------

fn refused(r: PositionReading) -> WealthError {
    let mut w = empty();
    w.apply_position_updated(reading("ok", dec!(10)), NOW, NOW)
        .unwrap();
    let before = w.snapshot();
    w.take_events();
    let err = w.apply_position_updated(r, NOW, NOW).unwrap_err();
    assert_eq!(w.snapshot(), before, "a recusa não muda nada");
    assert!(w.take_events().is_empty());
    err
}

#[test]
fn another_currency_is_refused() {
    let mut r = reading("a", dec!(10));
    r.value = Money::new(dec!(10), "USD").unwrap();
    assert_eq!(refused(r), WealthError::CurrencyMismatch);
}

#[test]
fn a_negative_value_is_refused() {
    assert_eq!(
        refused(reading("a", dec!(-0.01))),
        WealthError::NegativeValue
    );
}

#[test]
fn an_invalid_asset_name_is_refused() {
    for name in ["", "   ", "a\u{0}b", &"x".repeat(201)] {
        let mut r = reading("a", dec!(1));
        r.asset_name = name.to_owned();
        assert_eq!(refused(r), WealthError::InvalidAssetName, "{name:?}");
    }
}

#[test]
fn an_invalid_ticker_is_refused() {
    for ticker in ["A\nB", &"T".repeat(21)] {
        let mut r = reading("a", dec!(1));
        r.ticker = ticker.to_owned();
        assert_eq!(refused(r), WealthError::InvalidTicker, "{ticker:?}");
    }
}

#[test]
fn names_are_trimmed() {
    let mut w = empty();
    let mut r = reading("a", dec!(1));
    r.asset_name = "  CDB  ".into();
    r.ticker = " PETR4 ".into();
    w.apply_position_updated(r, NOW, NOW).unwrap();
    assert_eq!(w.positions()[0].asset_name(), "CDB");
    assert_eq!(w.positions()[0].ticker(), "PETR4");
}

#[test]
fn a_total_that_would_overflow_is_refused() {
    let mut w = empty();
    w.apply_position_updated(reading("a", Decimal::MAX), NOW, NOW)
        .unwrap();
    let before = w.snapshot();
    assert_eq!(
        w.apply_position_updated(reading("b", Decimal::MAX), NOW, NOW),
        Err(WealthError::Overflow)
    );
    assert_eq!(w.snapshot(), before);
}

#[test]
fn invalid_ids_are_refused() {
    assert!(InvestmentPositionId::new("").is_err());
    assert!(InvestmentPositionId::new("a\u{7}").is_err());
    assert!(InvestmentPositionId::new(&"i".repeat(129)).is_err());
    assert!(Money::new(dec!(1), "brl").is_err());
}

// ---------- snapshot e restore (WL8) ----------

#[test]
fn snapshot_and_restore_round_trip() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    let mut seeded = Wealth::seeded(WealthId::single(), vec![reading("b", dec!(1))], NOW);
    seeded
        .apply_position_updated(reading("a", dec!(2)), NOW, NOW)
        .unwrap();
    for original in [w, seeded] {
        let restored = Wealth::restore(original.snapshot()).unwrap();
        assert_eq!(restored.snapshot(), original.snapshot());
        assert_eq!(restored.version(), 0);
    }
}

#[test]
fn restore_raises_no_event() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    let mut restored = Wealth::restore(w.snapshot()).unwrap();
    assert!(restored.take_events().is_empty());
}

#[test]
fn restore_refuses_a_total_that_is_not_the_sum() {
    let mut w = empty();
    w.apply_position_updated(reading("a", dec!(100)), NOW, NOW)
        .unwrap();
    let mut s = w.snapshot();
    s.total = brl(dec!(99));
    assert_eq!(
        Wealth::restore(s).unwrap_err(),
        WealthError::InvalidSnapshot
    );
}

#[test]
fn restore_refuses_invalid_positions() {
    let base = |p: ConsolidatedPosition| WealthSnapshot {
        id: WealthId::single(),
        total: p.value(),
        positions: vec![p],
    };
    let good = || {
        let mut w = empty();
        w.apply_position_updated(reading("a", dec!(5)), NOW, NOW)
            .unwrap();
        w.snapshot().positions[0].clone()
    };
    assert!(Wealth::restore(base(good())).is_ok());

    let zero = ConsolidatedPosition::new(reading("a", dec!(0)), Some(NOW));
    assert_eq!(zero.unwrap_err(), WealthError::InvalidSnapshot);

    let mut dup = base(good());
    dup.positions.push(good());
    dup.total = brl(dec!(10));
    assert_eq!(
        Wealth::restore(dup).unwrap_err(),
        WealthError::InvalidSnapshot
    );

    let mut usd = base(good());
    usd.total = Money::new(dec!(5), "USD").unwrap();
    assert_eq!(
        Wealth::restore(usd).unwrap_err(),
        WealthError::InvalidSnapshot
    );
}

// ---------- a classe do investimento (AC4, AC5) ----------

#[test]
fn a_class_change_alone_updates_the_position_and_keeps_the_total() {
    let mut w = empty();
    let mut r = reading("a", dec!(100));
    w.apply_position_updated(r.clone(), NOW, NOW).unwrap();
    assert_eq!(w.positions()[0].asset_class(), None);
    w.take_events();
    r.asset_class = Some(AssetClass::Stock);
    // A entrega repetida não levanta outro evento.
    for _ in 0..2 {
        w.apply_position_updated(r.clone(), NOW, NOW).unwrap();
    }
    assert_eq!(w.positions()[0].asset_class(), Some(AssetClass::Stock));
    assert_eq!(totals(&w.take_events()), [dec!(100)]);
}

#[test]
fn the_class_survives_the_seed_and_the_snapshot() {
    let mut r = reading("a", dec!(100));
    r.asset_class = Some(AssetClass::FixedIncome);
    let w = Wealth::seeded(WealthId::single(), vec![r], NOW);
    let restored = Wealth::restore(w.snapshot()).unwrap();
    assert_eq!(
        restored.positions()[0].asset_class(),
        Some(AssetClass::FixedIncome)
    );
}

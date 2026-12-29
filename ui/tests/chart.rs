//! A geometria dos gráficos (VS3, VS4, VS7).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::str::FromStr;

use app::LimitBreakdownView;
use rust_decimal::Decimal;
use ui::chart::{Bar, Tile, curve, fall_bars, percent_label, share, treemap};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn values(list: &[i64]) -> Vec<Decimal> {
    list.iter().map(|v| Decimal::from(*v)).collect()
}

fn near(a: Decimal, b: Decimal, slack: &str) -> bool {
    (a - b).abs() <= dec(slack)
}

fn overlap(a: &Tile, b: &Tile) -> bool {
    let slack = dec("0.01");
    a.left + a.width > b.left + slack
        && b.left + b.width > a.left + slack
        && a.top + a.height > b.top + slack
        && b.top + b.height > a.top + slack
}

// ---------- o mapa ----------

#[test]
fn each_tile_has_the_area_of_its_value() {
    for list in [
        vec![920, 610, 340, 280, 190, 160],
        vec![1, 1000, 5, 5, 5, 300, 2],
        vec![7],
        (1..=40).collect::<Vec<i64>>(),
    ] {
        let input = values(&list);
        let total: Decimal = input.iter().sum();
        let tiles = treemap(&input);
        assert_eq!(tiles.len(), input.len());
        for t in &tiles {
            let expected = input[t.index] / total * dec("10000");
            assert!(near(t.width * t.height, expected, "1"), "{list:?} {t:?}");
        }
    }
}

#[test]
fn tiles_stay_inside_and_never_overlap() {
    let tiles = treemap(&values(&[920, 610, 340, 280, 190, 160, 3, 1]));
    for (i, t) in tiles.iter().enumerate() {
        assert!(t.left >= dec("0") && t.left + t.width <= dec("100.01"));
        assert!(t.top >= dec("0") && t.top + t.height <= dec("100.01"));
        for other in &tiles[i + 1..] {
            assert!(!overlap(t, other), "{t:?} {other:?}");
        }
    }
}

#[test]
fn the_biggest_value_comes_first_at_the_top_left() {
    let tiles = treemap(&values(&[10, 90]));
    assert_eq!(tiles[0].index, 1);
    assert_eq!((tiles[0].left, tiles[0].top), (dec("0"), dec("0")));
}

#[test]
fn similar_values_do_not_become_slivers() {
    for t in treemap(&values(&[100; 12])) {
        let ratio = t.width * dec("1.55") / t.height;
        assert!(ratio > dec("0.4") && ratio < dec("2.5"), "{t:?}");
    }
}

#[test]
fn zero_and_negative_values_get_no_tile() {
    assert!(treemap(&[]).is_empty());
    assert!(treemap(&values(&[0, 0])).is_empty());
    let tiles = treemap(&values(&[0, 5, -3]));
    assert_eq!(tiles.len(), 1);
    assert_eq!(tiles[0].index, 1);
    assert_eq!(tiles[0].width, dec("100"));
}

#[test]
fn shares_are_clamped_and_never_divide_by_zero() {
    assert_eq!(share(dec("1"), dec("4")), dec("25"));
    assert_eq!(share(dec("9"), dec("4")), dec("100"));
    assert_eq!(share(dec("-1"), dec("4")), dec("0"));
    assert_eq!(share(dec("1"), dec("0")), dec("0"));
    assert_eq!(percent_label(dec("920"), dec("2500")), "36,8%");
    assert_eq!(percent_label(dec("1"), dec("1")), "100,0%");
    assert_eq!(percent_label(dec("1"), dec("0")), "0,0%");
}

// ---------- a conta do limite ----------

fn breakdown(
    base: &str,
    income: &str,
    bills: &str,
    goals: &str,
    limit: &str,
) -> LimitBreakdownView {
    LimitBreakdownView {
        balance: base.into(),
        wallet: "0.00".into(),
        pending_income: income.into(),
        pending_fixed_bills: bills.into(),
        pending_goal_contributions: goals.into(),
        remaining_days: 9,
        day_base: base.into(),
        today_limit: limit.into(),
        card_bills: None,
        two_months: None,
        before_income: None,
    }
}

fn bar(left: &str, width: &str) -> Bar {
    Bar {
        left: dec(left),
        width: dec(width),
    }
}

#[test]
fn each_bar_starts_where_the_previous_ended() {
    let bars = fall_bars(&breakdown("600.00", "400.00", "300.00", "200.00", "50.00"));
    assert_eq!(
        bars,
        [
            bar("0", "60"),
            bar("60", "40"),
            bar("70", "30"),
            bar("50", "20"),
            bar("0", "50"),
            bar("0", "5"),
        ]
    );
}

#[test]
fn a_negative_result_moves_the_zero_inside_the_track() {
    // 100 − 300 = −200: o zero fica a 200 da ponta esquerda, de 300.
    let bars = fall_bars(&breakdown("100.00", "0.00", "300.00", "0.00", "-20.00"));
    assert_eq!(bars[0], bar("66.667", "33.333"));
    assert_eq!(bars[2], bar("0", "100"));
    assert_eq!(bars[4], bar("0", "66.667"));
    assert_eq!(bars[5], bar("60", "6.667"));
}

#[test]
fn the_card_bills_fall_between_the_income_and_the_fixed_bills() {
    let mut view = breakdown("600.00", "400.00", "300.00", "200.00", "50.00");
    view.card_bills = Some("100.00".into());
    let bars = fall_bars(&view);
    assert_eq!(bars.len(), 7);
    assert_eq!(bars[2], bar("90", "10"));
    assert_eq!(bars[3], bar("60", "30"));
    assert_eq!(bars[5], bar("0", "40"));
}

#[test]
fn an_empty_breakdown_draws_nothing() {
    let bars = fall_bars(&breakdown("0.00", "0.00", "0.00", "0.00", "0.00"));
    assert!(bars.iter().all(|b| b.width == dec("0")));
}

// ---------- a curva ----------

fn balances(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_curve_goes_from_edge_to_edge_below_the_headroom() {
    let c = curve(30, &balances(&["0.00", "50.00", "100.00"]), "200.00").unwrap();
    let ages: Vec<u8> = c.points.iter().map(|p| p.age).collect();
    assert_eq!(ages, [30, 31, 32]);
    assert_eq!(c.points[0].left, dec("0"));
    assert_eq!(c.points[1].left, dec("50"));
    assert_eq!(c.points[2].left, dec("100"));
    // 200 ÷ 224 = 89,286% da altura.
    assert_eq!(c.target_top, dec("10.714"));
    assert_eq!(c.points[0].top, dec("100"));
    assert!(c.points[2].top > c.target_top);
    assert_eq!(c.area(), format!("0,100 {} 100,100", c.line()));
}

#[test]
fn a_curve_above_the_target_still_fits() {
    let c = curve(30, &balances(&["10.00", "900.00"]), "100.00").unwrap();
    assert!(c.points[1].top > dec("0"));
    assert!(c.points[1].top < c.target_top);
}

#[test]
fn a_curve_needs_two_points() {
    assert!(curve(30, &[], "1.00").is_none());
    assert!(curve(30, &balances(&["1.00"]), "1.00").is_none());
}

#[test]
fn age_labels_keep_the_ends_and_do_not_crowd() {
    let ages = |from: u8, to: u8| -> Vec<u8> {
        let list = vec!["1.00".to_owned(); usize::from(to - from) + 1];
        let c = curve(from, &list, "1.00").unwrap();
        c.labels().iter().map(|p| p.age).collect()
    };
    assert_eq!(ages(31, 60), [31, 35, 40, 45, 50, 55, 60]);
    assert_eq!(ages(64, 65), [64, 65]);
    assert_eq!(ages(29, 66), [29, 40, 50, 60, 66]);
    assert_eq!(ages(0, 120).len(), 7);
}

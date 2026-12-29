//! Valores digitados, ids de envio e a composição do limite (UI14-UI17).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use app::{BeforeIncomeView, LimitBreakdownView, TwoMonthsView};
use rust_decimal::Decimal;
use std::str::FromStr;
use time::macros::date;
use ui::entries::{
    BreakdownLine, amount_field, breakdown_lines, cash_category, horizon_notes, new_entry_id,
    parse_amount, parse_date,
};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

#[test]
fn amounts_are_typed_the_brazilian_way() {
    let cases = [
        ("1.234,56", "1234.56"),
        ("1234,56", "1234.56"),
        ("R$ 50", "50"),
        ("R$50,5", "50.5"),
        ("50", "50"),
        ("  7,05 ", "7.05"),
        ("0,99", "0.99"),
        ("1.234.567,89", "1234567.89"),
        ("12.5", "12.5"),
        ("12.50", "12.50"),
        ("1.234", "1234"),
        ("0", "0"),
    ];
    for (typed, expected) in cases {
        assert_eq!(parse_amount(typed), Some(dec(expected)), "{typed}");
    }
}

#[test]
fn text_that_is_not_an_amount_is_refused() {
    let bad = [
        "", " ", "abc", "1,2,3", "1,234", "12,345", "1.23.4", "1.2345", "12,", ",50", "-5", "+5",
        "5 reais", "1.234.56", "1..234", "R$", "١٢", "1e3",
    ];
    for typed in bad {
        assert_eq!(parse_amount(typed), None, "{typed}");
    }
}

#[test]
fn badly_grouped_thousands_are_refused() {
    for typed in ["12.34,00", "1.2345,00", ".234,00", "1234.567,00"] {
        assert_eq!(parse_amount(typed), None, "{typed}");
    }
}

#[test]
fn each_form_gets_a_random_uuid() {
    // Muitos ids: um byte sem máscara cai por acaso na faixa certa 1 vez em 4.
    let ids: Vec<String> = (0..64).map(|_| new_entry_id().unwrap()).collect();
    let distinct: std::collections::BTreeSet<&String> = ids.iter().collect();
    assert_eq!(distinct.len(), ids.len());
    for id in &ids {
        assert_eq!(id.len(), 36);
        let bytes = id.as_bytes();
        for (i, c) in id.chars().enumerate() {
            match i {
                8 | 13 | 18 | 23 => assert_eq!(c, '-'),
                _ => assert!(c.is_ascii_hexdigit() && !c.is_ascii_uppercase(), "{id}"),
            }
        }
        // Versão 4 e variante RFC 4122.
        assert_eq!(bytes[14], b'4');
        assert!(matches!(bytes[19], b'8' | b'9' | b'a' | b'b'), "{id}");
    }
}

#[test]
fn the_date_field_is_read() {
    assert_eq!(parse_date("2026-12-20"), Some(date!(2026 - 12 - 20)));
    for bad in [
        "",
        "226-12-20",
        "02026-12-20",
        "2026-1-20",
        "20/12/2026",
        "2026-13-01",
        "2026-02-30",
        "hoje",
    ] {
        assert_eq!(parse_date(bad), None, "{bad}");
    }
}

fn breakdown(fixed: &str, goals: &str, wallet: &str, days: u32) -> LimitBreakdownView {
    LimitBreakdownView {
        balance: "1800.00".into(),
        wallet: wallet.into(),
        pending_income: "1500.00".into(),
        pending_fixed_bills: fixed.into(),
        pending_goal_contributions: goals.into(),
        remaining_days: days,
        day_base: "1800.00".into(),
        today_limit: "220.00".into(),
        card_bills: None,
        two_months: None,
        before_income: None,
    }
}

fn line(label: &'static str, value: &str, note: Option<&str>) -> BreakdownLine {
    BreakdownLine {
        label,
        value: value.into(),
        note: note.map(String::from),
    }
}

#[test]
fn the_breakdown_explains_each_part() {
    assert_eq!(
        breakdown_lines(&breakdown("0.00", "0.00", "300.00", 15)),
        vec![
            line(
                "Saldo no começo do dia",
                "R$ 1.800,00",
                Some("inclui R$ 300,00 na carteira")
            ),
            line("+ Receitas a receber", "R$ 1.500,00", None),
            line("− Contas fixas a pagar", "R$ 0,00", None),
            line("− Aportes das caixinhas", "R$ 0,00", None),
            line("÷ Dias restantes, contando hoje", "15 dias", None),
            line("= Limite de hoje", "R$ 220,00", None),
        ]
    );
}

#[test]
fn values_appear_when_there_are_bills_and_goals() {
    let lines = breakdown_lines(&breakdown("900.00", "250.50", "0.00", 1));
    assert_eq!(lines[0].note, None);
    assert_eq!(lines[2].value, "R$ 900,00");
    assert_eq!(lines[3].value, "R$ 250,50");
    assert_eq!(lines[4].value, "1 dia");
}

#[test]
fn after_spending_today_the_note_shows_the_balance_now() {
    let mut view = breakdown("0.00", "0.00", "287.50", 12);
    view.balance = "1787.50".into();
    let first = &breakdown_lines(&view)[0];
    assert_eq!(first.value, "R$ 1.800,00");
    assert_eq!(
        first.note.as_deref(),
        Some("agora R$ 1.787,50; inclui R$ 287,50 na carteira")
    );
    view.wallet = "0.00".into();
    assert_eq!(
        breakdown_lines(&view)[0].note.as_deref(),
        Some("agora R$ 1.787,50")
    );
}

#[test]
fn a_saved_amount_fills_the_field_without_the_currency() {
    assert_eq!(amount_field("1234.5"), "1.234,50");
    assert_eq!(amount_field("0.00"), "0,00");
    assert_eq!(amount_field("x"), "");
    assert_eq!(parse_amount(&amount_field("5000.00")), Some(dec("5000")));
}

// ---------- salário pelo nome (SL1) ----------

fn deposit(date: &str, amount: &str, day: u8) -> app::SalaryDepositView {
    app::SalaryDepositView {
        date: date.into(),
        amount: amount.into(),
        day,
    }
}

#[test]
fn so_as_partes_marcadas_viram_receita() {
    let found = [
        deposit("2026-11-05", "2000.00", 5),
        deposit("2026-11-20", "3000.00", 20),
        deposit("2026-11-28", "9000.00", 28),
    ];
    let parts = ui::entries::salary_parts(&found, &[true, true, false]).unwrap();
    let shown: Vec<(Decimal, u8)> = parts.iter().map(|p| (p.amount, p.day)).collect();
    assert_eq!(
        shown,
        [
            (Decimal::from_str("2000.00").unwrap(), 5),
            (Decimal::from_str("3000.00").unwrap(), 20)
        ]
    );
}

#[test]
fn valor_ilegivel_ou_marcas_desencontradas_nao_viram_receita() {
    let found = [deposit("2026-11-05", "abc", 5)];
    assert!(ui::entries::salary_parts(&found, &[true]).is_none());
    let found = [deposit("2026-11-05", "2000.00", 5)];
    assert!(ui::entries::salary_parts(&found, &[true, true]).is_none());
}

#[test]
fn a_typed_category_wins_over_the_button() {
    assert_eq!(cash_category("Mercado", ""), "Mercado");
    assert_eq!(cash_category("Mercado", "  "), "Mercado");
    assert_eq!(cash_category("Mercado", " Presentes "), "Presentes");
    assert_eq!(cash_category("", ""), "");
}

#[test]
fn with_the_card_dates_the_bills_have_their_own_line() {
    let mut view = breakdown("0.00", "0.00", "0.00", 35);
    assert!(horizon_notes(&view).is_empty());
    view.card_bills = Some("3000.00".into());
    let lines = breakdown_lines(&view);
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[2], line("− Faturas do cartão", "R$ 3.000,00", None));
}

#[test]
fn the_notes_say_which_calculation_holds() {
    let mut view = breakdown("0.00", "0.00", "0.00", 35);
    let mut two = TwoMonthsView {
        until_next_month: true,
        other_limit: "250.00".into(),
        next_month_income: "5000.00".into(),
        next_month_bills: "3000.00".into(),
    };
    view.two_months = Some(two.clone());
    assert_eq!(
        horizon_notes(&view),
        [
            "Conta até o fim do mês que vem, o menor dos dois cálculos. Até o fim deste mês, daria R$ 250,00 por dia.",
            "Das receitas do mês que vem (R$ 5.000,00), R$ 3.000,00 já estão comprometidos com o cartão.",
        ]
    );
    two.until_next_month = false;
    two.next_month_bills = "0.00".into();
    view.two_months = Some(two);
    assert_eq!(
        horizon_notes(&view),
        [
            "Conta até o fim deste mês, o menor dos dois cálculos. Até o fim do mês que vem, daria R$ 250,00 por dia."
        ]
    );
}

#[test]
fn the_notes_say_which_income_the_money_must_last_until() {
    let mut view = breakdown("0.00", "0.00", "0.00", 8);
    view.before_income = Some(BeforeIncomeView {
        until: "2027-01-04".into(),
        income: "Salário".into(),
    });
    let first =
        "Conta até 04/01/2027, a véspera da receita “Salário”: o dinheiro precisa durar até lá.";
    assert_eq!(horizon_notes(&view), [first]);
    view.two_months = Some(TwoMonthsView {
        until_next_month: false,
        other_limit: "250.00".into(),
        next_month_income: "5000.00".into(),
        next_month_bills: "3000.00".into(),
    });
    assert_eq!(
        horizon_notes(&view),
        [
            first,
            "Das receitas do mês que vem (R$ 5.000,00), R$ 3.000,00 já estão comprometidos com o cartão.",
        ]
    );
}

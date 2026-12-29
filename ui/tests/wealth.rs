//! As funções das abas Patrimônio e Aposentadoria (WU1–WU7).
#![allow(clippy::unwrap_used, clippy::panic)]

use app::{
    AssetClassView, RetirementPlanView, WealthClassView, WealthDistributionView,
    WealthGroupPartView, WealthPartView, WealthShareView,
};
use rust_decimal::Decimal;
use std::str::FromStr;
use ui::wealth::{
    DistributionLine, QuestionnaireFields, bar_segments, class_key, class_line, class_name,
    group_lines, parse_age, parse_percent, part_line, pending_note, questionnaire_input,
    retirement_result, total_note,
};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn plan(reaches: bool) -> RetirementPlanView {
    RetirementPlanView {
        current_age: 30,
        retirement_age: 65,
        desired_monthly_income: "5000.00".into(),
        monthly_contribution: "1234.50".into(),
        annual_real_return: "-2.5".into(),
        withdrawal_rate: "4".into(),
        target_amount: "1500000.00".into(),
        monthly_withdrawal: "5000.00".into(),
        projected_amount: "987654.32".into(),
        reaches_target: reaches,
        wealth_used: "12345.67".into(),
        calculated_at: "2026-12-22".into(),
        yearly_balances: vec![],
    }
}

fn fields(
    current: &str,
    retirement: &str,
    income: &str,
    contribution: &str,
    ret: &str,
    rate: &str,
) -> QuestionnaireFields {
    QuestionnaireFields {
        current_age: current.into(),
        retirement_age: retirement.into(),
        desired_monthly_income: income.into(),
        monthly_contribution: contribution.into(),
        annual_real_return: ret.into(),
        withdrawal_rate: rate.into(),
    }
}

fn valid() -> QuestionnaireFields {
    fields("30", "65", "5.000,00", "1.000", "4", "4")
}

// ---------- WD2–WD4: as linhas da distribuição ----------

fn part(name: &str, ticker: &str, value: &str, percent: &str) -> WealthPartView {
    WealthPartView {
        name: name.into(),
        ticker: ticker.into(),
        value: value.into(),
        percent: percent.into(),
        group: None,
    }
}

fn line(name: &str, value: &str, percent: &str) -> DistributionLine {
    DistributionLine {
        name: name.into(),
        value: value.into(),
        percent: percent.into(),
    }
}

#[test]
fn a_part_with_ticker_shows_name_ticker_value_and_percent() {
    assert_eq!(
        part_line(&part("Petrobras PN", "PETR4", "1234.50", "62.5")),
        line("Petrobras PN · PETR4", "R$ 1.234,50", "62,5%")
    );
}

#[test]
fn fixed_income_without_ticker_shows_only_the_name() {
    let l = part_line(&part("CDB Banco X", "", "500.00", "0.0"));
    assert_eq!(l, line("CDB Banco X", "R$ 500,00", "0,0%"));
}

#[test]
fn a_blank_ticker_counts_as_empty() {
    assert_eq!(
        part_line(&part("Tesouro Selic", "  ", "1.00", "100.0")).name,
        "Tesouro Selic"
    );
}

#[test]
fn a_group_shows_each_box_and_the_outside() {
    let group = WealthGroupPartView {
        id: "CDB".into(),
        shares: vec![WealthShareView {
            name: "Reserva".into(),
            amount: "300.00".into(),
            percent: "7.5".into(),
        }],
        outside: "500.00".into(),
        outside_percent: "12.5".into(),
        pending: 0,
    };
    assert_eq!(
        group_lines(&group),
        vec![
            line("Reserva", "R$ 300,00", "7,5%"),
            line("Fora das caixinhas", "R$ 500,00", "12,5%"),
        ]
    );
}

#[test]
fn a_group_without_outside_leaves_it_out() {
    let group = WealthGroupPartView {
        id: "CDB".into(),
        shares: vec![],
        outside: "0.00".into(),
        outside_percent: "0.0".into(),
        pending: 0,
    };
    assert!(group_lines(&group).is_empty());
}

#[test]
fn pending_movements_get_a_note() {
    let mut group = WealthGroupPartView {
        id: "CDB".into(),
        shares: vec![],
        outside: "0.00".into(),
        outside_percent: "0.0".into(),
        pending: 0,
    };
    assert_eq!(pending_note(&group), None);
    group.pending = 1;
    assert_eq!(
        pending_note(&group).as_deref(),
        Some(
            "1 movimento do banco espera a caixinha, no Início: as partes podem não somar o total."
        )
    );
    group.pending = 2;
    assert_eq!(
        pending_note(&group).as_deref(),
        Some(
            "2 movimentos do banco esperam a caixinha, no Início: as partes podem não somar o total."
        )
    );
}

fn distribution(manual: &str) -> WealthDistributionView {
    WealthDistributionView {
        total: "100.00".into(),
        classes: vec![],
        manual_boxes: manual.into(),
    }
}

#[test]
fn manual_boxes_show_only_when_above_zero() {
    assert_eq!(
        total_note(&distribution("0.00")),
        "O total mostra só o que o banco informa."
    );
    assert_eq!(
        total_note(&distribution("750.00")),
        "O total mostra só o que o banco informa. Fora dele, há R$ 750,00 em caixinhas manuais."
    );
}

// ---------- WU3: as idades ----------

#[test]
fn ages_from_0_to_120_are_read() {
    assert_eq!(parse_age("0"), Some(0));
    assert_eq!(parse_age(" 30 "), Some(30));
    assert_eq!(parse_age("120"), Some(120));
}

#[test]
fn ages_outside_the_range_or_not_whole_are_refused() {
    for bad in ["", "121", "-1", "30,5", "30.0", "abc", "+30", "999"] {
        assert_eq!(parse_age(bad), None, "{bad}");
    }
}

// ---------- WU3: os percentuais ----------

#[test]
fn percents_accept_comma_or_point_with_up_to_4_places() {
    assert_eq!(parse_percent("4", false), Some(dec("4")));
    assert_eq!(parse_percent("3,25", false), Some(dec("3.25")));
    assert_eq!(parse_percent("3.25", false), Some(dec("3.25")));
    assert_eq!(parse_percent(" 0,0001 ", false), Some(dec("0.0001")));
    assert_eq!(parse_percent("100", false), Some(dec("100")));
    assert_eq!(parse_percent("4%", false), Some(dec("4")));
}

#[test]
fn percents_with_more_than_4_places_or_garbage_are_refused() {
    for bad in [
        "", "1,23456", "1,2,3", "1.2.3", ",5", "5,", "abc", "1 000", "%",
    ] {
        assert_eq!(parse_percent(bad, true), None, "{bad}");
    }
}

#[test]
fn only_a_signed_field_accepts_a_minus() {
    assert_eq!(parse_percent("-2,5", true), Some(dec("-2.5")));
    assert_eq!(parse_percent("−2,5", true), Some(dec("-2.5")));
    assert_eq!(parse_percent("-2,5", false), None);
    assert_eq!(parse_percent("−2,5", false), None);
    assert_eq!(parse_percent("--2", true), None);
}

// ---------- WU3: a validação do questionário ----------

#[test]
fn a_valid_questionnaire_becomes_the_input() {
    let input = questionnaire_input(&fields("30", "65", "5.000,00", "0", "-2,5", "3,25")).unwrap();
    assert_eq!(input.current_age, 30);
    assert_eq!(input.retirement_age, 65);
    assert_eq!(input.desired_monthly_income, dec("5000.00"));
    assert_eq!(input.monthly_contribution, dec("0"));
    assert_eq!(input.annual_real_return, dec("-2.5"));
    assert_eq!(input.withdrawal_rate, dec("3.25"));
}

fn refused(f: QuestionnaireFields) -> &'static str {
    match questionnaire_input(&f) {
        Ok(_) => panic!("aceito"),
        Err(message) => message,
    }
}

#[test]
fn each_bad_field_gets_its_own_message() {
    let mut messages = Vec::new();
    let mut f = valid();
    f.current_age = "121".into();
    messages.push(refused(f));
    let mut f = valid();
    f.retirement_age = "abc".into();
    messages.push(refused(f));
    let mut f = valid();
    f.retirement_age = "30".into();
    messages.push(refused(f));
    let mut f = valid();
    f.desired_monthly_income = "0".into();
    messages.push(refused(f));
    let mut f = valid();
    f.monthly_contribution = "-5".into();
    messages.push(refused(f));
    let mut f = valid();
    f.annual_real_return = "-100".into();
    messages.push(refused(f));
    let mut f = valid();
    f.withdrawal_rate = "0".into();
    messages.push(refused(f));
    let mut distinct = messages.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), messages.len(), "{messages:?}");
}

#[test]
fn retirement_age_must_be_greater_than_current() {
    refused(fields("65", "65", "5000", "0", "4", "4"));
    refused(fields("66", "65", "5000", "0", "4", "4"));
    assert!(questionnaire_input(&fields("64", "65", "5000", "0", "4", "4")).is_ok());
    assert!(questionnaire_input(&fields("0", "120", "5000", "0", "4", "4")).is_ok());
}

#[test]
fn income_must_be_positive_and_contribution_may_be_zero() {
    refused(fields("30", "65", "0,00", "0", "4", "4"));
    refused(fields("30", "65", "", "0", "4", "4"));
    refused(fields("30", "65", "5000", "", "4", "4"));
    refused(fields("30", "65", "5000,123", "0", "4", "4"));
    assert!(questionnaire_input(&fields("30", "65", "0,01", "0", "4", "4")).is_ok());
}

#[test]
fn return_range_is_above_minus_100_up_to_100() {
    refused(fields("30", "65", "5000", "0", "-100", "4"));
    refused(fields("30", "65", "5000", "0", "100,0001", "4"));
    assert!(questionnaire_input(&fields("30", "65", "5000", "0", "-99,9999", "4")).is_ok());
    assert!(questionnaire_input(&fields("30", "65", "5000", "0", "100", "4")).is_ok());
    assert!(questionnaire_input(&fields("30", "65", "5000", "0", "0", "4")).is_ok());
}

#[test]
fn rate_range_is_above_0_up_to_100() {
    refused(fields("30", "65", "5000", "0", "4", "0"));
    refused(fields("30", "65", "5000", "0", "4", "100,0001"));
    refused(fields("30", "65", "5000", "0", "4", "-1"));
    assert!(questionnaire_input(&fields("30", "65", "5000", "0", "4", "0,0001")).is_ok());
    assert!(questionnaire_input(&fields("30", "65", "5000", "0", "4", "100")).is_ok());
}

// ---------- WU3: o formulário preenchido ----------

#[test]
fn the_form_is_prefilled_from_the_plan() {
    let f = QuestionnaireFields::of(&plan(true));
    assert_eq!(f, fields("30", "65", "5.000,00", "1.234,50", "-2,5", "4"));
}

#[test]
fn a_prefilled_form_reads_back_as_the_same_answers() {
    let input = questionnaire_input(&QuestionnaireFields::of(&plan(true))).unwrap();
    assert_eq!(input.desired_monthly_income, dec("5000.00"));
    assert_eq!(input.monthly_contribution, dec("1234.50"));
    assert_eq!(input.annual_real_return, dec("-2.5"));
    assert_eq!(input.withdrawal_rate, dec("4"));
}

#[test]
fn without_a_plan_the_form_is_empty() {
    assert_eq!(
        QuestionnaireFields::default(),
        fields("", "", "", "", "", "")
    );
}

// ---------- WU5: o resultado ----------

#[test]
fn the_result_shows_amounts_in_reais_and_the_date() {
    let r = retirement_result(&plan(true));
    assert_eq!(r.target_amount, "R$ 1.500.000,00");
    assert_eq!(r.monthly_withdrawal, "R$ 5.000,00");
    assert_eq!(r.projected_amount, "R$ 987.654,32");
    assert!(r.reaches_target);
    assert_eq!(r.wealth_used, "R$ 12.345,67");
    assert_eq!(r.verdict, "Atinge a meta");
    assert_eq!(
        r.calculated,
        "Calculado em 22/12/2026. Clique em Recalcular para usar o patrimônio atual."
    );
}

#[test]
fn missing_the_target_says_so_in_words() {
    let r = retirement_result(&plan(false));
    assert!(!r.reaches_target);
    assert_eq!(r.verdict, "Não atinge a meta");
}

// ---------- WT4: os tipos de investimento ----------

fn class(class: Option<AssetClassView>, total: &str, percent: &str) -> WealthClassView {
    WealthClassView {
        class,
        total: total.into(),
        percent: percent.into(),
        parts: vec![],
    }
}

#[test]
fn each_class_has_its_own_name_and_color_key() {
    let all = [
        (Some(AssetClassView::FixedIncome), "Renda fixa"),
        (Some(AssetClassView::Stock), "Ações"),
        (Some(AssetClassView::RealEstateFund), "Fundos imobiliários"),
        (Some(AssetClassView::Other), "Outros"),
        (None, "Ainda sem classificação"),
    ];
    for (c, name) in all {
        assert_eq!(class_name(c), name);
    }
    let keys: std::collections::BTreeSet<_> = all.iter().map(|(c, _)| class_key(*c)).collect();
    assert_eq!(keys.len(), all.len());
}

#[test]
fn a_class_line_shows_name_total_and_percent() {
    assert_eq!(
        class_line(&class(Some(AssetClassView::Stock), "1234.50", "62.5")),
        line("Ações", "R$ 1.234,50", "62,5%")
    );
}

#[test]
fn the_bar_has_one_segment_per_class_sized_by_its_total() {
    let mut view = distribution("0.00");
    view.classes = vec![
        class(Some(AssetClassView::FixedIncome), "75.00", "75.0"),
        class(None, "25.00", "25.0"),
    ];
    let segments = bar_segments(&view);
    let seen: Vec<_> = segments
        .iter()
        .map(|s| (s.key, s.weight.as_str(), s.label.as_str()))
        .collect();
    assert_eq!(
        seen,
        vec![
            (
                class_key(Some(AssetClassView::FixedIncome)),
                "75.00",
                "Renda fixa: R$ 75,00 · 75,0%"
            ),
            (
                class_key(None),
                "25.00",
                "Ainda sem classificação: R$ 25,00 · 25,0%"
            ),
        ]
    );
}

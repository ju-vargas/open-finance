//! As funções da aba IA (AU1–AU4).

use app::{AnalysisRequestView, AnalysisType};
use ui::analysis::{
    ANALYSIS_TYPES, COPY_SCRIPT, TEXT_ELEMENT_ID, answer_label, button_label, datetime_text,
    type_label,
};

fn view(t: AnalysisType, at: &str, response: Option<&str>) -> AnalysisRequestView {
    AnalysisRequestView {
        id: "r1".into(),
        analysis_type: t,
        requested_at: at.into(),
        text: "texto".into(),
        legend: vec![],
        response: response.map(str::to_owned),
    }
}

#[test]
fn the_three_types_in_button_order() {
    assert_eq!(
        ANALYSIS_TYPES,
        [
            AnalysisType::LongTermPlans,
            AnalysisType::SavingsBoxBudget,
            AnalysisType::StockResearch,
        ]
    );
}

#[test]
fn button_labels() {
    assert_eq!(
        button_label(AnalysisType::LongTermPlans),
        "Analisar planos de longo prazo"
    );
    assert_eq!(
        button_label(AnalysisType::SavingsBoxBudget),
        "Sugerir orçamento das caixinhas"
    );
    assert_eq!(
        button_label(AnalysisType::StockResearch),
        "Pesquisar minhas ações"
    );
}

#[test]
fn type_labels() {
    assert_eq!(
        type_label(AnalysisType::LongTermPlans),
        "Planos de longo prazo"
    );
    assert_eq!(
        type_label(AnalysisType::SavingsBoxBudget),
        "Orçamento das caixinhas"
    );
    assert_eq!(
        type_label(AnalysisType::StockResearch),
        "Pesquisa sobre ações"
    );
}

#[test]
fn datetime_reads_day_first() {
    assert_eq!(datetime_text("2026-12-22 15:40"), "22/12/2026 15:40");
    assert_eq!(datetime_text("2026-01-05 09:05"), "05/01/2026 09:05");
}

#[test]
fn an_unexpected_datetime_is_shown_as_is() {
    assert_eq!(datetime_text("ontem"), "ontem");
    assert_eq!(datetime_text("2026-12-22"), "2026-12-22");
    assert_eq!(datetime_text("2026-12-22 15:40:59"), "2026-12-22 15:40:59");
}

#[test]
fn the_history_says_whether_there_is_an_answer() {
    let at = "2026-12-22 15:40";
    let with = view(AnalysisType::StockResearch, at, Some("ok"));
    assert_eq!(answer_label(&with), "com resposta");
    let without = view(AnalysisType::StockResearch, at, None);
    assert_eq!(answer_label(&without), "sem resposta");
}

#[test]
fn the_copy_script_reads_the_box_by_id_and_carries_no_text() {
    assert!(COPY_SCRIPT.contains(&format!("getElementById(\"{TEXT_ELEMENT_ID}\")")));
    assert!(COPY_SCRIPT.contains("execCommand(\"copy\")"));
    assert!(COPY_SCRIPT.contains("return ok"));
}

//! As invariantes do AnalysisRequest e o texto de cada tipo (AI1–AI6, AI8).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use ai_advisor::{
    AnalysisData, AnalysisRequest, AnalysisRequestError, AnalysisRequestEvent, AnalysisRequestId,
    AnalysisRequestSnapshot, AnalysisType, FixedBillFigures, LegendEntry, LocalNames,
    PositionFigures, RetirementFigures, SavingsBoxFigures, contains_identifier,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::OffsetDateTime;
use time::macros::{date, datetime};

const AT: OffsetDateTime = datetime!(2026-12-22 15:00 UTC);
const LATER: OffsetDateTime = datetime!(2026-12-22 16:00 UTC);

fn id(s: &str) -> AnalysisRequestId {
    AnalysisRequestId::new(s).unwrap()
}

fn sbox(goal: Decimal, saved: Decimal, contribution: Decimal) -> SavingsBoxFigures {
    SavingsBoxFigures {
        goal,
        saved,
        deadline: date!(2027 - 06 - 30),
        monthly_contribution: contribution,
    }
}

fn retirement() -> RetirementFigures {
    RetirementFigures {
        current_age: 30,
        retirement_age: 65,
        desired_monthly_income: dec!(5000.00),
        monthly_contribution: dec!(1000.00),
        annual_real_return: dec!(-1.5),
        withdrawal_rate: dec!(3.25),
        target_amount: dec!(1846153.85),
        projected_amount: dec!(1149580.68),
        reaches_target: false,
    }
}

fn long_term(retirement: Option<RetirementFigures>, boxes: Vec<SavingsBoxFigures>) -> AnalysisData {
    AnalysisData::LongTermPlans {
        reference_month: date!(2026 - 12 - 22),
        wealth_total: dec!(67346.17),
        retirement,
        savings_boxes: boxes,
    }
}

fn budget(boxes: Vec<SavingsBoxFigures>, bills: Vec<FixedBillFigures>) -> AnalysisData {
    AnalysisData::SavingsBoxBudget {
        reference_month: date!(2026 - 12 - 22),
        savings_boxes: boxes,
        fixed_bills: bills,
    }
}

fn position(ticker: Option<&str>, value: Decimal) -> PositionFigures {
    PositionFigures {
        ticker: ticker.map(str::to_owned),
        value,
    }
}

fn stocks(positions: Vec<PositionFigures>) -> AnalysisData {
    AnalysisData::StockResearch { positions }
}

fn text_of(data: &AnalysisData) -> String {
    AnalysisRequest::request(id("r1"), data, &LocalNames::default(), AT)
        .unwrap()
        .aggregated_data()
        .to_owned()
}

// ---------- AI4: o texto de cada tipo ----------

#[test]
fn long_term_plans_text() {
    let data = long_term(
        Some(retirement()),
        vec![sbox(dec!(10000), dec!(2000.50), dec!(1333.33))],
    );
    assert_eq!(
        text_of(&data),
        "Quero uma análise dos meus planos financeiros de longo prazo. Os valores estão em reais, arredondados para reais inteiros, e os nomes foram trocados por rótulos.

Mês de referência: 12/2026
Patrimônio investido: R$ 67.346

Plano de aposentadoria:
- Idade atual: 30 anos
- Idade da aposentadoria: 65 anos
- Renda mensal desejada, em reais de hoje: R$ 5.000
- Aporte mensal planejado: R$ 1.000
- Rentabilidade real anual esperada: -1,5%
- Taxa de retirada: 3,25%
- Meta: R$ 1.846.154
- Valor projetado na aposentadoria: R$ 1.149.581
- Atinge a meta: não

Caixinhas:
- Caixinha 1: meta R$ 10.000, já guardado R$ 2.001, prazo 06/2027, aporte mensal R$ 1.333

Analise se esses planos são realistas, aponte riscos e sugira ajustes. Responda em português."
    );
}

#[test]
fn long_term_plans_without_retirement_or_without_boxes() {
    let text = text_of(&long_term(None, vec![sbox(dec!(1), dec!(0), dec!(0))]));
    assert!(
        text.contains("Plano de aposentadoria: ainda não feito.\n"),
        "{text}"
    );
    let text = text_of(&long_term(Some(retirement()), vec![]));
    assert!(text.contains("Caixinhas: nenhuma.\n"), "{text}");
    assert!(text.contains("- Atinge a meta: não\n"), "{text}");
    let mut reaching = retirement();
    reaching.reaches_target = true;
    let text = text_of(&long_term(Some(reaching), vec![]));
    assert!(text.contains("- Atinge a meta: sim\n"), "{text}");
}

#[test]
fn savings_box_budget_text() {
    let data = budget(
        vec![
            sbox(dec!(10000), dec!(0), dec!(1666.67)),
            sbox(dec!(3000), dec!(1500), dec!(250)),
        ],
        vec![
            FixedBillFigures {
                amount: dec!(142.86),
                day: Some(20),
            },
            FixedBillFigures {
                amount: dec!(99.90),
                day: None,
            },
        ],
    );
    assert_eq!(
        text_of(&data),
        "Quero uma sugestão de orçamento para as minhas caixinhas. Os valores estão em reais, arredondados para reais inteiros, e os nomes foram trocados por rótulos.

Mês de referência: 12/2026

Caixinhas:
- Caixinha 1: meta R$ 10.000, já guardado R$ 0, prazo 06/2027, aporte mensal R$ 1.667
- Caixinha 2: meta R$ 3.000, já guardado R$ 1.500, prazo 06/2027, aporte mensal R$ 250

Contas fixas por mês:
- Conta fixa 1: R$ 143, por volta do dia 20
- Conta fixa 2: R$ 100

Sugira quanto aportar por mês em cada caixinha, considerando as contas fixas, e diga se algum prazo parece apertado. Responda em português."
    );
}

#[test]
fn budget_without_fixed_bills_says_none() {
    let text = text_of(&budget(vec![sbox(dec!(1), dec!(0), dec!(0))], vec![]));
    assert!(text.contains("Contas fixas por mês: nenhuma.\n"), "{text}");
}

#[test]
fn stock_research_text_uses_percentages_only() {
    let data = stocks(vec![
        position(Some("PETR4"), dec!(2345.67)),
        position(None, dec!(50000.50)),
        position(Some("BOVA11"), dec!(15000)),
        position(Some("PETR4"), dec!(1000)),
    ]);
    let text = text_of(&data);
    assert_eq!(
        text,
        "Quero informações sobre as ações da minha carteira. A carteira está em porcentagem do patrimônio investido, sem valores.

Ações:
- BOVA11: 21,9%
- PETR4: 4,9%

Renda fixa e outros ativos: 73,2%

Pesquise informações recentes sobre cada ação listada (o que a empresa ou o fundo faz, resultados, notícias e riscos) e comente a concentração da carteira. Responda em português."
    );
    assert!(!text.contains("R$"));
}

#[test]
fn a_ticker_outside_the_b3_format_counts_as_other() {
    let text = text_of(&stocks(vec![
        position(Some("VALE3"), dec!(50)),
        position(Some("FULANO DA SILVA"), dec!(25)),
        position(Some("CDB123"), dec!(25)),
        position(Some("petr4"), dec!(0)),
    ]));
    assert!(text.contains("- VALE3: 50,0%\n"), "{text}");
    let text = text_of(&stocks(vec![
        position(Some("VALE3"), dec!(50)),
        position(Some("vale3"), dec!(25)),
        position(Some("ABCD123"), dec!(25)),
    ]));
    assert!(!text.contains("vale3"), "{text}");
    assert!(!text.contains("ABCD123"), "{text}");
    assert!(
        text.contains("Renda fixa e outros ativos: 50,0%\n"),
        "{text}"
    );
    assert!(text.contains("- VALE3: 50,0%\n"), "{text}");
    assert!(
        text.contains("Renda fixa e outros ativos: 50,0%\n"),
        "{text}"
    );
    assert!(!text.contains("FULANO"));
    assert!(!text.contains("CDB123"));
}

#[test]
fn ties_in_stock_percentages_go_by_ticker() {
    let text = text_of(&stocks(vec![
        position(Some("VALE3"), dec!(10)),
        position(Some("ITUB4"), dec!(10)),
    ]));
    let itub = text.find("ITUB4").unwrap();
    let vale = text.find("VALE3").unwrap();
    assert!(itub < vale, "{text}");
    assert!(
        text.contains("Renda fixa e outros ativos: 0,0%\n"),
        "{text}"
    );
}

#[test]
fn whole_reais_round_half_up() {
    let text = text_of(&budget(
        vec![sbox(dec!(10.50), dec!(10.49), dec!(0.5))],
        vec![],
    ));
    assert!(
        text.contains("meta R$ 11, já guardado R$ 10, prazo 06/2027, aporte mensal R$ 1"),
        "{text}"
    );
}

#[test]
fn negative_saved_amount_keeps_its_sign() {
    let text = text_of(&budget(vec![sbox(dec!(100), dec!(-50.2), dec!(0))], vec![]));
    assert!(text.contains("já guardado -R$ 50,"), "{text}");
}

// ---------- AI4: nada a analisar ----------

#[test]
fn nothing_to_analyze_is_refused() {
    let refused = |data: AnalysisData| {
        AnalysisRequest::request(id("r1"), &data, &LocalNames::default(), AT).unwrap_err()
    };
    assert_eq!(
        refused(long_term(None, vec![])),
        AnalysisRequestError::NothingToAnalyze
    );
    assert_eq!(
        refused(budget(
            vec![],
            vec![FixedBillFigures {
                amount: dec!(1),
                day: None
            }]
        )),
        AnalysisRequestError::NothingToAnalyze
    );
    assert_eq!(
        refused(stocks(vec![
            position(None, dec!(100)),
            position(Some("XX"), dec!(5))
        ])),
        AnalysisRequestError::NothingToAnalyze
    );
}

// ---------- AI1: a conferência do texto ----------

#[test]
fn identifiers_are_detected() {
    for bad in [
        "meu CPF 123.456.789-09 aqui",
        "CNPJ 12.345.678/0001-95",
        "conta 3f2504e0-4f89-41d3-9a0c-0305e82c3301",
        "conta 3F2504E0-4F89-41D3-9A0C-0305E82C3301",
        "12345678909",
        "agência 123456789",
    ] {
        assert!(contains_identifier(bad), "{bad}");
    }
}

#[test]
fn amounts_percentages_and_dates_are_not_identifiers() {
    for ok in [
        "R$ 1.846.154",
        "R$ 123.456.789, prazo 06/2027",
        "- PETR4: 4,9%",
        "12345678",
        "1234 5678 9012",
        "Mês de referência: 12/2026",
    ] {
        assert!(!contains_identifier(ok), "{ok}");
    }
}

#[test]
fn every_built_text_passes_the_check() {
    for data in [
        long_term(
            Some(retirement()),
            vec![sbox(dec!(999999999), dec!(0), dec!(0))],
        ),
        budget(vec![sbox(dec!(10), dec!(0), dec!(1))], vec![]),
        stocks(vec![position(Some("BOVA11"), dec!(1))]),
    ] {
        assert!(!contains_identifier(&text_of(&data)));
    }
}

// ---------- AI6, AI8: o pedido e o evento ----------

#[test]
fn a_request_carries_its_type_text_and_event() {
    let mut r = AnalysisRequest::request(
        id("r1"),
        &stocks(vec![position(Some("VALE3"), dec!(1))]),
        &LocalNames::default(),
        AT,
    )
    .unwrap();
    assert_eq!(r.id(), &id("r1"));
    assert_eq!(r.analysis_type(), AnalysisType::StockResearch);
    assert_eq!(r.requested_at(), AT);
    assert_eq!(r.response(), None);
    assert_eq!(r.version(), 0);
    assert_eq!(
        r.take_events(),
        vec![AnalysisRequestEvent::AnalysisRequested {
            analysis_request_id: id("r1"),
            occurred_on: AT,
            analysis_type: AnalysisType::StockResearch,
        }]
    );
    assert!(r.take_events().is_empty());
}

#[test]
fn each_data_kind_has_its_type() {
    assert_eq!(
        long_term(None, vec![]).analysis_type(),
        AnalysisType::LongTermPlans
    );
    assert_eq!(
        budget(vec![], vec![]).analysis_type(),
        AnalysisType::SavingsBoxBudget
    );
    assert_eq!(stocks(vec![]).analysis_type(), AnalysisType::StockResearch);
}

#[test]
fn the_type_has_exactly_three_stable_names() {
    for t in [
        AnalysisType::LongTermPlans,
        AnalysisType::SavingsBoxBudget,
        AnalysisType::StockResearch,
    ] {
        assert_eq!(AnalysisType::parse(t.as_str()), Some(t));
    }
    assert_eq!(AnalysisType::LongTermPlans.as_str(), "long_term_plans");
    assert_eq!(
        AnalysisType::SavingsBoxBudget.as_str(),
        "savings_box_budget"
    );
    assert_eq!(AnalysisType::StockResearch.as_str(), "stock_research");
    assert_eq!(AnalysisType::parse("other"), None);
}

// ---------- AI5: a resposta ----------

fn requested() -> AnalysisRequest {
    let mut r = AnalysisRequest::request(
        id("r1"),
        &stocks(vec![position(Some("VALE3"), dec!(1))]),
        &LocalNames::default(),
        AT,
    )
    .unwrap();
    r.take_events();
    r
}

#[test]
fn answering_stores_the_response_and_raises_the_event() {
    let mut r = requested();
    r.answer("Análise:\n\tcarteira concentrada.", LATER)
        .unwrap();
    assert_eq!(r.response(), Some("Análise:\n\tcarteira concentrada."));
    assert_eq!(
        r.take_events(),
        vec![AnalysisRequestEvent::AnalysisAnswered {
            analysis_request_id: id("r1"),
            occurred_on: LATER,
            response: "Análise:\n\tcarteira concentrada.".into(),
        }]
    );
}

#[test]
fn answering_again_replaces_the_response() {
    let mut r = requested();
    r.answer("primeira", AT).unwrap();
    r.answer("segunda", LATER).unwrap();
    assert_eq!(r.response(), Some("segunda"));
    assert_eq!(r.take_events().len(), 2);
}

#[test]
fn invalid_responses_are_refused_and_change_nothing() {
    let mut r = requested();
    r.answer("boa", AT).unwrap();
    r.take_events();
    let too_long = "a".repeat(100_001);
    for bad in [
        "",
        "   \n ",
        "com \u{7} sino",
        "com \r retorno",
        too_long.as_str(),
    ] {
        assert_eq!(
            r.answer(bad, LATER),
            Err(AnalysisRequestError::InvalidResponse)
        );
    }
    assert_eq!(r.response(), Some("boa"));
    assert!(r.take_events().is_empty());
    assert!(r.answer(&"a".repeat(100_000), LATER).is_ok());
}

// ---------- restaurar ----------

fn snapshot() -> AnalysisRequestSnapshot {
    let mut r = requested();
    r.answer("ok", AT).unwrap();
    r.snapshot()
}

#[test]
fn a_snapshot_round_trips_without_events() {
    let s = snapshot();
    let mut r = AnalysisRequest::restore(s.clone()).unwrap();
    assert_eq!(r.snapshot(), s);
    assert!(r.take_events().is_empty());
}

#[test]
fn a_stored_text_with_an_identifier_is_refused() {
    let mut s = snapshot();
    s.aggregated_data = format!("{} CPF 123.456.789-09", s.aggregated_data);
    assert!(matches!(
        AnalysisRequest::restore(s),
        Err(AnalysisRequestError::InvalidSnapshot)
    ));
}

#[test]
fn a_stored_empty_text_or_bad_response_is_refused() {
    let mut s = snapshot();
    s.aggregated_data = "  ".into();
    assert!(AnalysisRequest::restore(s).is_err());
    let mut s = snapshot();
    s.response = Some(String::new());
    assert!(AnalysisRequest::restore(s).is_err());
}

#[test]
fn ids_are_validated() {
    assert!(AnalysisRequestId::new("").is_err());
    assert!(AnalysisRequestId::new("a\u{0}b").is_err());
    assert!(AnalysisRequestId::new(&"x".repeat(129)).is_err());
    assert!(AnalysisRequestId::new("3f2504e0-4f89-41d3-9a0c-0305e82c3301").is_ok());
}

// ---------- AI9: a legenda local ----------

fn names(boxes: &[&str], bills: &[&str]) -> LocalNames {
    LocalNames {
        savings_boxes: boxes.iter().map(|s| (*s).to_owned()).collect(),
        fixed_bills: bills.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn legend_of(r: &AnalysisRequest) -> Vec<(String, String)> {
    r.legend()
        .iter()
        .map(|e: &LegendEntry| (e.label().to_owned(), e.name().to_owned()))
        .collect()
}

#[test]
fn the_legend_pairs_each_label_with_its_name_and_stays_out_of_the_text() {
    let data = budget(
        vec![
            sbox(dec!(10), dec!(0), dec!(1)),
            sbox(dec!(20), dec!(0), dec!(2)),
        ],
        vec![FixedBillFigures {
            amount: dec!(142.86),
            day: Some(20),
        }],
    );
    let secret = names(
        &["Viagem CPF 123.456.789-09", "Reserva da Ana"],
        &["PIX FULANO DE TAL"],
    );
    let r = AnalysisRequest::request(id("r1"), &data, &secret, AT).unwrap();
    assert_eq!(
        legend_of(&r),
        vec![
            (
                "Caixinha 1".to_owned(),
                "Viagem CPF 123.456.789-09".to_owned()
            ),
            ("Caixinha 2".to_owned(), "Reserva da Ana".to_owned()),
            ("Conta fixa 1".to_owned(), "PIX FULANO DE TAL".to_owned()),
        ]
    );
    for name in ["Viagem", "Ana", "FULANO", "123.456"] {
        assert!(!r.aggregated_data().contains(name), "{name}");
    }
    assert_eq!(r.aggregated_data(), text_of(&data));
}

#[test]
fn the_long_term_legend_has_only_boxes() {
    let data = long_term(None, vec![sbox(dec!(10), dec!(0), dec!(1))]);
    let r = AnalysisRequest::request(id("r1"), &data, &names(&["Casa"], &[]), AT).unwrap();
    assert_eq!(
        legend_of(&r),
        vec![("Caixinha 1".to_owned(), "Casa".to_owned())]
    );
}

#[test]
fn without_names_there_is_no_legend() {
    let data = budget(vec![sbox(dec!(10), dec!(0), dec!(1))], vec![]);
    let r = AnalysisRequest::request(id("r1"), &data, &LocalNames::default(), AT).unwrap();
    assert!(r.legend().is_empty());
}

#[test]
fn names_that_do_not_match_the_figures_are_refused() {
    let one_box = budget(
        vec![sbox(dec!(10), dec!(0), dec!(1))],
        vec![FixedBillFigures {
            amount: dec!(1),
            day: None,
        }],
    );
    let refused = |data: &AnalysisData, n: LocalNames| {
        AnalysisRequest::request(id("r1"), data, &n, AT).unwrap_err()
    };
    assert_eq!(
        refused(&one_box, names(&["a", "b"], &["c"])),
        AnalysisRequestError::InvalidLegend
    );
    assert_eq!(
        refused(&one_box, names(&["a"], &["c", "d"])),
        AnalysisRequestError::InvalidLegend
    );
    assert_eq!(
        refused(
            &long_term(None, vec![sbox(dec!(1), dec!(0), dec!(0))]),
            names(&["a"], &["c"])
        ),
        AnalysisRequestError::InvalidLegend
    );
    assert_eq!(
        refused(
            &stocks(vec![position(Some("VALE3"), dec!(1))]),
            names(&["a"], &[])
        ),
        AnalysisRequestError::InvalidLegend
    );
    assert!(AnalysisRequest::request(id("r1"), &one_box, &names(&["a"], &[]), AT).is_ok());
    assert!(AnalysisRequest::request(id("r1"), &one_box, &names(&[], &["c"]), AT).is_ok());
}

#[test]
fn bad_names_are_refused() {
    let data = budget(vec![sbox(dec!(10), dec!(0), dec!(1))], vec![]);
    let long = "x".repeat(201);
    for bad in ["", "  ", "com\u{0}nulo", "linha\nnova", long.as_str()] {
        assert_eq!(
            AnalysisRequest::request(id("r1"), &data, &names(&[bad], &[]), AT).unwrap_err(),
            AnalysisRequestError::InvalidLegend,
            "{bad:?}"
        );
    }
    let ok = "x".repeat(200);
    assert!(AnalysisRequest::request(id("r1"), &data, &names(&[ok.as_str()], &[]), AT).is_ok());
}

#[test]
fn the_legend_round_trips_and_entries_are_validated() {
    let data = budget(vec![sbox(dec!(10), dec!(0), dec!(1))], vec![]);
    let r = AnalysisRequest::request(id("r1"), &data, &names(&["Casa"], &[]), AT).unwrap();
    let s = r.snapshot();
    assert_eq!(AnalysisRequest::restore(s.clone()).unwrap().snapshot(), s);
    assert!(LegendEntry::new("Caixinha 1", "Casa").is_ok());
    assert!(LegendEntry::new("Caixinha 1", "com\u{7}sino").is_err());
    assert!(LegendEntry::new("", "Casa").is_err());
    assert!(LegendEntry::new("Caixinha 1", &"x".repeat(201)).is_err());
}

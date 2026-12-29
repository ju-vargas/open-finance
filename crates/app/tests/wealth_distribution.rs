//! A distribuição do patrimônio: grupos do banco divididos em caixinhas e
//! "fora", os outros investimentos e as caixinhas manuais (WD2–WD4).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{
    App, AssetClassView, GroupSplit, SavingsBoxInput, WealthDistributionView, WealthPartView,
};
use common::*;
use ingestion::{AssetClass, SourcePosition};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const CDB: &str = "CDB BANCO X";

fn position(id: &str, name: &str, ticker: Option<&str>, value: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: name.into(),
        ticker: ticker.map(Into::into),
        quantity: dec!(1),
        value,
        applied: Some(value),
        asset_class: None,
        currency: "BRL".into(),
    }
}

fn sync(app: &App<ManualClock>, positions: Vec<SourcePosition>) {
    let mut s = snapshot(vec![src_account("c", dec!(1000))], vec![]);
    s.positions = Some(positions);
    app.sync_open_finance(&FakeSource::new(s)).unwrap();
}

fn savings_box(name: &str) -> SavingsBoxInput<'_> {
    SavingsBoxInput {
        name,
        goal: dec!(5000),
        deadline: date!(2027 - 12 - 31),
        contribution_day: None,
        match_keyword: None,
    }
}

fn split(id: &str, amount: Decimal) -> GroupSplit<'_> {
    GroupSplit {
        savings_box_id: id,
        amount,
    }
}

/// CDB de R$ 1.000 (duas aplicações) em grupo com a reserva (R$ 300) e a
/// viagem (R$ 200); ações de R$ 2.000 e um fundo de R$ 1.000 soltos.
fn distributed_app() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            position("p1", CDB, None, dec!(600)),
            position("p2", CDB, None, dec!(400)),
            position("p3", "Banco Y ON", Some("BYON3"), dec!(2000)),
            position("p4", "Fundo Z", None, dec!(1000)),
        ],
    );
    app.create_savings_box("reserva", savings_box("Reserva"), dec!(0))
        .unwrap();
    app.create_savings_box("viagem", savings_box("Viagem"), dec!(0))
        .unwrap();
    app.create_savings_group(
        CDB,
        &[split("reserva", dec!(300)), split("viagem", dec!(200))],
    )
    .unwrap();
    app
}

fn distribution(app: &App<ManualClock>) -> WealthDistributionView {
    app.wealth_distribution().unwrap()
}

/// As partes de todas as classes, na ordem da tela.
fn all_parts(d: &WealthDistributionView) -> Vec<&WealthPartView> {
    d.classes.iter().flat_map(|c| &c.parts).collect()
}

#[test]
fn sem_posicoes_a_distribuicao_vem_vazia_wd2() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let d = distribution(&app);
    assert_eq!(d.total, "0.00");
    assert!(d.classes.is_empty());
    assert_eq!(d.manual_boxes, "0.00");
}

#[test]
fn grupo_aparece_dividido_em_caixinhas_e_fora_wd2() {
    let d = distribution(&distributed_app());
    assert_eq!(d.total, "4000.00");
    let cdb = all_parts(&d).into_iter().find(|p| p.name == CDB).unwrap();
    assert_eq!(cdb.value, "1000.00");
    assert_eq!(cdb.percent, "25.0");
    let group = cdb.group.as_ref().unwrap();
    assert_eq!(group.id, CDB);
    let shares: Vec<(&str, &str, &str)> = group
        .shares
        .iter()
        .map(|s| (s.name.as_str(), s.amount.as_str(), s.percent.as_str()))
        .collect();
    assert_eq!(
        shares,
        vec![("Reserva", "300.00", "7.5"), ("Viagem", "200.00", "5.0")]
    );
    assert_eq!(group.outside, "500.00");
    assert_eq!(group.outside_percent, "12.5");
    assert_eq!(group.pending, 0);
}

/// Uma aplicação some: o total do grupo cai antes de o usuário dizer de
/// qual caixinha foi o resgate, e a parte avisa quantos movimentos esperam.
#[test]
fn grupo_com_movimento_esperando_avisa_wd5() {
    let app = distributed_app();
    for day in [
        date!(2026 - 12 - 17),
        date!(2026 - 12 - 18),
        date!(2026 - 12 - 19),
    ] {
        app.clock().move_to(day);
        sync(
            &app,
            vec![
                position("p1", CDB, None, dec!(600)),
                position("p3", "Banco Y ON", Some("BYON3"), dec!(2000)),
                position("p4", "Fundo Z", None, dec!(1000)),
            ],
        );
    }
    let d = distribution(&app);
    let cdb = all_parts(&d).into_iter().find(|p| p.name == CDB).unwrap();
    assert_eq!(cdb.value, "600.00");
    assert_eq!(cdb.group.as_ref().unwrap().pending, 1);
}

#[test]
fn posicoes_fora_de_grupo_vao_para_outros_do_maior_para_o_menor_wd2_wd3() {
    let d = distribution(&distributed_app());
    let parts: Vec<(&str, &str, &str, &str, bool)> = all_parts(&d)
        .iter()
        .map(|p| {
            (
                p.name.as_str(),
                p.ticker.as_str(),
                p.value.as_str(),
                p.percent.as_str(),
                p.group.is_some(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        vec![
            ("Banco Y ON", "BYON3", "2000.00", "50.0", false),
            ("CDB BANCO X", "", "1000.00", "25.0", true),
            ("Fundo Z", "", "1000.00", "25.0", false),
        ]
    );
}

#[test]
fn a_soma_das_partes_bate_com_o_total_wd2() {
    let d = distribution(&distributed_app());
    let sum: Decimal = all_parts(&d)
        .iter()
        .map(|p| p.value.parse::<Decimal>().unwrap())
        .sum();
    assert_eq!(sum, d.total.parse::<Decimal>().unwrap());
}

#[test]
fn outros_de_mesmo_nome_e_ticker_ficam_numa_linha_wd2() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            position("p1", "Tesouro Selic", None, dec!(100)),
            position("p2", " TESOURO SELIC ", None, dec!(50)),
            position("p3", "Banco Y ON", Some("BYON3"), dec!(30)),
            position("p4", "Banco Y ON", Some("BYON4"), dec!(20)),
        ],
    );
    let d = distribution(&app);
    let parts: Vec<(&str, &str)> = all_parts(&d)
        .iter()
        .map(|p| (p.ticker.as_str(), p.value.as_str()))
        .collect();
    assert_eq!(
        parts,
        vec![("", "150.00"), ("BYON3", "30.00"), ("BYON4", "20.00")]
    );
    assert!(all_parts(&d)[0].name.eq_ignore_ascii_case("tesouro selic"));
}

#[test]
fn grupo_desligado_volta_para_outros_wd2() {
    let app = distributed_app();
    app.remove_savings_group(CDB).unwrap();
    let d = distribution(&app);
    let cdb = all_parts(&d).into_iter().find(|p| p.name == CDB).unwrap();
    assert!(cdb.group.is_none());
    assert_eq!(cdb.value, "1000.00");
    assert_eq!(all_parts(&d).len(), 3);
}

#[test]
fn porcentagem_arredonda_ao_mais_proximo_com_uma_casa_wd3() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            position("p1", "A", None, dec!(2)),
            position("p2", "B", None, dec!(1)),
        ],
    );
    let d = distribution(&app);
    let percents: Vec<&str> = all_parts(&d).iter().map(|p| p.percent.as_str()).collect();
    assert_eq!(percents, vec!["66.7", "33.3"]);
}

/// As aplicações do grupo somem do banco: o grupo fica com total zero e
/// sai da distribuição (WD3).
#[test]
fn grupo_de_total_zero_nao_aparece_wd3() {
    let app = distributed_app();
    for day in [
        date!(2026 - 12 - 17),
        date!(2026 - 12 - 18),
        date!(2026 - 12 - 19),
    ] {
        app.clock().move_to(day);
        sync(
            &app,
            vec![
                position("p3", "Banco Y ON", Some("BYON3"), dec!(2000)),
                position("p4", "Fundo Z", None, dec!(1000)),
            ],
        );
    }
    let d = distribution(&app);
    assert_eq!(d.total, "3000.00");
    let names: Vec<&str> = all_parts(&d).iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Banco Y ON", "Fundo Z"]);
}

#[test]
fn caixinhas_manuais_somam_a_parte_e_nao_entram_no_total_wd4() {
    let app = distributed_app();
    app.create_savings_box("carro", savings_box("Carro"), dec!(700))
        .unwrap();
    app.create_savings_box("casa", savings_box("Casa"), dec!(50))
        .unwrap();
    app.create_savings_box("velha", savings_box("Velha"), dec!(1000))
        .unwrap();
    app.close_savings_box("velha").unwrap();
    let d = distribution(&app);
    assert_eq!(d.manual_boxes, "750.00");
    assert_eq!(d.total, "4000.00");
}

// ---------- por tipo de investimento (WT1–WT3) ----------

fn classed(
    id: &str,
    name: &str,
    ticker: Option<&str>,
    value: Decimal,
    class: Option<AssetClass>,
) -> SourcePosition {
    let mut p = position(id, name, ticker, value);
    p.asset_class = class;
    p
}

type ClassRow<'a> = (Option<AssetClassView>, &'a str, &'a str, Vec<&'a str>);

fn rows(d: &WealthDistributionView) -> Vec<ClassRow<'_>> {
    d.classes
        .iter()
        .map(|c| {
            (
                c.class,
                c.total.as_str(),
                c.percent.as_str(),
                c.parts.iter().map(|p| p.name.as_str()).collect(),
            )
        })
        .collect()
}

#[test]
fn each_class_has_its_subtotal_in_a_fixed_order_ov1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    // Os valores crescem na ordem inversa: a ordem não é pelo tamanho.
    sync(
        &app,
        vec![
            classed("p1", "Sem tipo", None, dec!(500), None),
            classed("p2", "Cripto", None, dec!(200), Some(AssetClass::Other)),
            classed(
                "p3",
                "FII",
                Some("FIIX11"),
                dec!(150),
                Some(AssetClass::RealEstateFund),
            ),
            classed(
                "p4",
                "Loja ON",
                Some("LOJA3"),
                dec!(100),
                Some(AssetClass::Stock),
            ),
            classed("p5", "LCI", None, dec!(20), Some(AssetClass::FixedIncome)),
            classed(
                "p6",
                "Tesouro",
                None,
                dec!(30),
                Some(AssetClass::FixedIncome),
            ),
        ],
    );
    let d = distribution(&app);
    assert_eq!(
        rows(&d),
        vec![
            (
                Some(AssetClassView::FixedIncome),
                "50.00",
                "5.0",
                vec!["Tesouro", "LCI"]
            ),
            (
                Some(AssetClassView::Stock),
                "100.00",
                "10.0",
                vec!["Loja ON"]
            ),
            (
                Some(AssetClassView::RealEstateFund),
                "150.00",
                "15.0",
                vec!["FII"]
            ),
            (
                Some(AssetClassView::Other),
                "200.00",
                "20.0",
                vec!["Cripto"]
            ),
            (None, "500.00", "50.0", vec!["Sem tipo"]),
        ]
    );
    let sum: Decimal = d
        .classes
        .iter()
        .map(|c| c.total.parse::<Decimal>().unwrap())
        .sum();
    assert_eq!(sum, d.total.parse::<Decimal>().unwrap());
}

/// Um grupo de dois CDBs com as classes dadas, dividido com a reserva.
fn grouped(first: Option<AssetClass>, second: Option<AssetClass>) -> WealthDistributionView {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            classed("p1", CDB, None, dec!(600), first),
            classed("p2", CDB, None, dec!(400), second),
        ],
    );
    app.create_savings_box("reserva", savings_box("Reserva"), dec!(0))
        .unwrap();
    app.create_savings_group(CDB, &[split("reserva", dec!(300))])
        .unwrap();
    distribution(&app)
}

#[test]
fn a_bank_group_enters_whole_in_the_class_of_its_positions_ov2() {
    use AssetClass::{FixedIncome, Stock};
    use AssetClassView as View;
    for (first, second, expected) in [
        (
            Some(FixedIncome),
            Some(FixedIncome),
            Some(View::FixedIncome),
        ),
        (None, Some(FixedIncome), Some(View::FixedIncome)),
        (Some(FixedIncome), None, Some(View::FixedIncome)),
        (None, None, None),
        (Some(FixedIncome), Some(Stock), Some(View::Other)),
        (Some(Stock), Some(FixedIncome), Some(View::Other)),
    ] {
        let d = grouped(first, second);
        assert_eq!(rows(&d), vec![(expected, "1000.00", "100.0", vec![CDB])]);
        let group = d.classes[0].parts[0].group.as_ref().unwrap();
        assert_eq!(group.shares.len(), 1);
        assert_eq!(group.outside, "700.00");
    }
}

#[test]
fn the_same_name_in_two_classes_stays_in_two_lines_ov3() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            classed("p1", "XP", None, dec!(10), Some(AssetClass::FixedIncome)),
            classed("p2", "XP", None, dec!(20), Some(AssetClass::Stock)),
            classed("p3", "XP", None, dec!(5), Some(AssetClass::Stock)),
        ],
    );
    assert_eq!(
        rows(&distribution(&app)),
        vec![
            (
                Some(AssetClassView::FixedIncome),
                "10.00",
                "28.6",
                vec!["XP"]
            ),
            (Some(AssetClassView::Stock), "25.00", "71.4", vec!["XP"]),
        ]
    );
}

#[test]
fn an_investment_outside_the_group_does_not_change_its_class_ov2() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![
            classed("p1", "Loja ON", None, dec!(100), Some(AssetClass::Stock)),
            classed("p2", CDB, None, dec!(300), Some(AssetClass::FixedIncome)),
        ],
    );
    app.create_savings_box("reserva", savings_box("Reserva"), dec!(0))
        .unwrap();
    app.create_savings_group(CDB, &[split("reserva", dec!(300))])
        .unwrap();
    assert_eq!(
        rows(&distribution(&app)),
        vec![
            (
                Some(AssetClassView::FixedIncome),
                "300.00",
                "75.0",
                vec![CDB]
            ),
            (
                Some(AssetClassView::Stock),
                "100.00",
                "25.0",
                vec!["Loja ON"]
            ),
        ]
    );
}

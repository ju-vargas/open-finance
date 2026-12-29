//! As caixinhas que dividem o total do banco, de ponta a ponta (CX10).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use app::{App, AppError, GroupMovementKindView, GroupSplit, SavingsBoxInput, ShareDirection};
use common::*;
use ingestion::{SourcePosition, SourceTransaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const CDB: &str = "CDB BANCO X";
const LCI: &str = "LCI BANCO Y";

fn position(id: &str, name: &str, value: Decimal, applied: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: name.into(),
        ticker: None,
        quantity: dec!(1),
        value,
        applied: Some(applied),
        asset_class: None,
        currency: "BRL".into(),
    }
}

fn sync(
    app: &App<ManualClock>,
    balance: Decimal,
    positions: Vec<SourcePosition>,
    txs: Vec<SourceTransaction>,
) {
    let mut s = snapshot(vec![src_account("c", balance)], txs);
    s.positions = Some(positions);
    app.sync_open_finance(&FakeSource::new(s)).unwrap();
}

/// Meta de R$ 1.500,00 até fevereiro: R$ 500,00 por mês a partir do zero.
fn reserve<'a>() -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Reserva de Emergência",
        goal: dec!(1500),
        deadline: date!(2027 - 02 - 28),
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

/// Conta com R$ 1.500, um CDB de R$ 1.000 e a reserva com R$ 300 dele.
fn linked_app() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        dec!(1500),
        vec![position("p1", CDB, dec!(1000), dec!(1000))],
        vec![],
    );
    app.create_savings_box("reserva", reserve(), dec!(0))
        .unwrap();
    app.create_savings_group(CDB, &[split("reserva", dec!(300))])
        .unwrap();
    app
}

fn saved(app: &App<ManualClock>, id: &str) -> String {
    app.savings_boxes()
        .unwrap()
        .into_iter()
        .find(|b| b.id == id)
        .unwrap()
        .saved
}

fn group(app: &App<ManualClock>, id: &str) -> app::SavingsGroupView {
    app.savings_groups()
        .unwrap()
        .into_iter()
        .find(|g| g.id == id)
        .unwrap()
}

/// Um nome de RDB com mais de 100 caracteres, como o banco manda (LN1).
fn long_rdb() -> String {
    format!(
        "RDB LIQUIDEZ DIARIA {}",
        "EMISSOR FINANCEIRO S.A. ".repeat(5)
    )
}

#[test]
fn nome_longo_e_oferecido_ligado_e_mostrado_inteiro_ln1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let name = long_rdb();
    sync(
        &app,
        dec!(100),
        vec![
            position("p1", &name, dec!(700), dec!(700)),
            position("p2", &name, dec!(300), dec!(300)),
        ],
        vec![],
    );
    let options = app.bank_group_options().unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].asset_name, name.trim().to_uppercase());
    assert_eq!(options[0].positions, 2);
    assert_eq!(options[0].total, "1000.00");

    app.create_savings_box("reserva", reserve(), dec!(0))
        .unwrap();
    app.create_savings_group(&options[0].asset_name, &[split("reserva", dec!(400))])
        .unwrap();
    assert!(
        app.bank_group_options().unwrap().is_empty(),
        "o que já é grupo sai"
    );
    let groups = app.savings_groups().unwrap();
    assert_eq!(groups[0].name, name.trim().to_uppercase());
    assert_eq!(groups[0].total, "1000.00");
    assert_eq!(saved(&app, "reserva"), "400.00");

    // Uma aplicação nova com o nome longo cai no grupo.
    sync(
        &app,
        dec!(100),
        vec![
            position("p1", &name, dec!(700), dec!(700)),
            position("p2", &name, dec!(300), dec!(300)),
            position("p3", &name, dec!(50), dec!(50)),
        ],
        vec![],
    );
    let g = app.savings_groups().unwrap().remove(0);
    assert_eq!(g.total, "1050.00");
    assert_eq!(g.pending.len(), 1);
    assert_eq!(g.pending[0].amount, "50.00");
}

#[test]
fn grupo_de_nome_curto_mostra_o_nome_ln2() {
    let app = linked_app();
    assert_eq!(group(&app, CDB).name, CDB);
}

#[test]
fn os_nomes_do_banco_sao_oferecidos_com_quantidade_e_total_cx10() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        dec!(100),
        vec![
            position("p1", CDB, dec!(600), dec!(500)),
            position("p2", " cdb banco x", dec!(400), dec!(400)),
            position("p3", LCI, dec!(50), dec!(50)),
            position("p4", LCI, dec!(0), dec!(10)),
        ],
        vec![],
    );
    let options: Vec<(String, usize, String)> = app
        .bank_group_options()
        .unwrap()
        .into_iter()
        .map(|o| (o.asset_name, o.positions, o.total))
        .collect();
    assert_eq!(
        options,
        [
            (CDB.to_owned(), 2, "1000.00".to_owned()),
            (LCI.to_owned(), 1, "50.00".to_owned())
        ]
    );
    app.create_savings_group(CDB, &[]).unwrap();
    assert_eq!(
        app.bank_group_options().unwrap().len(),
        1,
        "o que já é grupo sai"
    );
}

#[test]
fn criar_o_grupo_liga_a_caixinha_e_o_resto_fica_fora_cx10() {
    let app = linked_app();
    assert_eq!(saved(&app, "reserva"), "300.00");
    let box_view = &app.savings_boxes().unwrap()[0];
    assert_eq!(box_view.monthly_contribution, "400.00", "(1500 − 300) / 3");
    let g = group(&app, CDB);
    assert_eq!(
        (g.total.as_str(), g.outside.as_str()),
        ("1000.00", "700.00")
    );
    assert_eq!(g.shares.len(), 1);
    assert_eq!(g.shares[0].name, "Reserva de Emergência");
    assert!(g.pending.is_empty());
}

#[test]
fn criar_o_grupo_recusa_caixinha_desconhecida_e_grupo_repetido_cx10() {
    let app = linked_app();
    assert_eq!(
        app.create_savings_group(CDB, &[]),
        Err(AppError::DuplicateId)
    );
    assert_eq!(
        app.create_savings_group(LCI, &[split("nao-existe", dec!(1))]),
        Err(AppError::UnknownSavingsBox)
    );
    assert_eq!(
        app.create_savings_group(LCI, &[split("reserva", dec!(0))]),
        Err(AppError::InvalidSavingsGroup),
        "a caixinha já segue outro grupo"
    );
    assert_eq!(
        app.create_savings_group(CDB.to_lowercase().as_str(), &[]),
        Err(AppError::DuplicateId)
    );
}

#[test]
fn aplicacao_nova_espera_a_caixinha_e_conta_uma_vez_no_limite_cx10() {
    let app = linked_app();
    sync(
        &app,
        dec!(1200),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p9", CDB, dec!(300), dec!(300)),
        ],
        vec![SourceTransaction {
            category: Some("Investimentos".into()),
            ..src_tx("t1", "c", TODAY, dec!(-300), "APLICACAO CDB")
        }],
    );
    let g = group(&app, CDB);
    assert_eq!(g.pending.len(), 1);
    assert_eq!(g.pending[0].kind, GroupMovementKindView::Application);
    assert_eq!(g.pending[0].amount, "300.00");
    assert_eq!(
        saved(&app, "reserva"),
        "300.00",
        "sem caixinha, não é aporte"
    );
    let before_assignment = app.today_limit().unwrap().limit;

    app.assign_group_movement(CDB, g.pending[0].number, Some("reserva"))
        .unwrap();
    assert_eq!(saved(&app, "reserva"), "600.00");
    let b = &app.savings_boxes().unwrap()[0];
    assert_eq!(b.contributed_this_month, "300.00");
    assert!(group(&app, CDB).pending.is_empty());
    let after = app.today_limit().unwrap().limit;
    // (1200 − 400) / 15 antes; (1200 − 100) / 15 depois: a saída "APLICACAO"
    // não é gasto, e o aporte só reduz o que falta reservar.
    assert_eq!(
        (before_assignment.as_str(), after.as_str()),
        ("53.33", "73.33")
    );

    app.dispatch();
    assert_eq!(
        saved(&app, "reserva"),
        "600.00",
        "entregar de novo não muda nada"
    );
    assert_eq!(app.today_limit().unwrap().limit, after);
}

#[test]
fn rendimento_chega_a_caixinha_na_proporcao_e_bate_com_o_grupo_cx10() {
    let app = linked_app();
    sync(
        &app,
        dec!(1500),
        vec![position("p1", CDB, dec!(1010), dec!(1000))],
        vec![],
    );
    let g = group(&app, CDB);
    assert_eq!(g.shares[0].amount, "303.00");
    assert_eq!(saved(&app, "reserva"), "303.00");
    assert_eq!(g.outside, "707.00");
    assert_eq!(
        app.savings_boxes().unwrap()[0].monthly_contribution,
        "400.00",
        "rendimento não muda o aporte do mês"
    );
}

#[test]
fn aplicacao_que_some_vira_resgate_e_pode_ir_para_fora_cx10() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let p1 = || position("p1", CDB, dec!(1000), dec!(1000));
    sync(
        &app,
        dec!(1500),
        vec![p1(), position("p2", CDB, dec!(200), dec!(200))],
        vec![],
    );
    app.create_savings_box("reserva", reserve(), dec!(0))
        .unwrap();
    app.create_savings_group(CDB, &[split("reserva", dec!(100))])
        .unwrap();
    for day in [
        date!(2026 - 12 - 17),
        date!(2026 - 12 - 18),
        date!(2026 - 12 - 19),
    ] {
        app.clock().move_to(day);
        sync(&app, dec!(1700), vec![p1()], vec![]);
    }
    let g = group(&app, CDB);
    assert_eq!(g.pending.len(), 1);
    assert_eq!(g.pending[0].kind, GroupMovementKindView::Withdrawal);
    assert_eq!(g.pending[0].amount, "200.00");
    assert_eq!(
        app.assign_group_movement(CDB, g.pending[0].number, Some("reserva")),
        Err(AppError::GroupMovementRefused),
        "a reserva só tem 100"
    );
    app.assign_group_movement(CDB, g.pending[0].number, None)
        .unwrap();
    let g = group(&app, CDB);
    assert_eq!(
        (g.total.as_str(), g.outside.as_str()),
        ("1000.00", "900.00")
    );
    assert_eq!(saved(&app, "reserva"), "100.00");
}

#[test]
fn caixinha_de_outro_grupo_recusa_o_movimento_e_ele_volta_cx10() {
    let app = linked_app();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("l1", LCI, dec!(50), dec!(50)),
        ],
        vec![],
    );
    app.create_savings_group(LCI, &[]).unwrap();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("l1", LCI, dec!(50), dec!(50)),
            position("l2", LCI, dec!(20), dec!(20)),
        ],
        vec![],
    );
    let number = group(&app, LCI).pending[0].number;
    assert_eq!(
        app.assign_group_movement(LCI, number, Some("reserva")),
        Err(AppError::GroupMovementRefused)
    );
    let lci = group(&app, LCI);
    assert_eq!(
        lci.pending.len(),
        1,
        "o movimento voltou a ficar sem caixinha"
    );
    assert!(lci.shares.is_empty(), "a reserva não entrou no outro grupo");
    assert_eq!(saved(&app, "reserva"), "300.00");
    assert!(app.refusals().is_empty(), "a devolução não é uma recusa");
}

#[test]
fn caixinha_encerrada_tem_a_parte_levada_para_fora_cx10() {
    let app = linked_app();
    app.close_savings_box("reserva").unwrap();
    let g = group(&app, CDB);
    assert!(g.shares.is_empty());
    assert_eq!(g.outside, "1000.00");
}

#[test]
fn movimento_desconhecido_ou_grupo_desconhecido_sao_recusados_cx10() {
    let app = linked_app();
    assert_eq!(
        app.assign_group_movement(CDB, 9, None),
        Err(AppError::GroupMovementRefused)
    );
    assert_eq!(
        app.assign_group_movement("NADA", 1, None),
        Err(AppError::UnknownSavingsGroup)
    );
}

#[test]
fn dois_grupos_criados_ao_mesmo_tempo_com_a_mesma_caixinha_ficam_com_um_so_cx10() {
    for _ in 0..20 {
        let app = std::sync::Arc::new(App::in_memory(ManualClock::at(TODAY)));
        sync(
            &app,
            dec!(100),
            vec![
                position("p1", CDB, dec!(1000), dec!(1000)),
                position("l1", LCI, dec!(500), dec!(500)),
            ],
            vec![],
        );
        app.create_savings_box("reserva", reserve(), dec!(0))
            .unwrap();
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|s| {
            for name in [CDB, LCI] {
                let (app, barrier) = (&app, &barrier);
                s.spawn(move || {
                    barrier.wait();
                    let _ = app.create_savings_group(name, &[split("reserva", dec!(100))]);
                });
            }
        });
        app.dispatch();
        let with_reserve: Vec<String> = app
            .savings_groups()
            .unwrap()
            .into_iter()
            .filter(|g| g.shares.iter().any(|s| s.savings_box_id == "reserva"))
            .map(|g| g.id)
            .collect();
        assert_eq!(with_reserve.len(), 1, "a reserva fica num grupo só");
        assert_eq!(saved(&app, "reserva"), "100.00");
    }
}

// ---------- divisão (CX11) ----------

fn with_withdrawal_of_400() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let keep = || position("p1", CDB, dec!(600), dec!(600));
    sync(
        &app,
        dec!(100),
        vec![keep(), position("p2", CDB, dec!(400), dec!(400))],
        vec![],
    );
    app.create_savings_box("reserva", reserve(), dec!(0))
        .unwrap();
    app.create_savings_box(
        "futuro",
        SavingsBoxInput {
            name: "Carro novo",
            ..reserve()
        },
        dec!(0),
    )
    .unwrap();
    app.create_savings_group(
        CDB,
        &[split("reserva", dec!(300)), split("futuro", dec!(300))],
    )
    .unwrap();
    for day in [
        date!(2026 - 12 - 17),
        date!(2026 - 12 - 18),
        date!(2026 - 12 - 19),
    ] {
        app.clock().move_to(day);
        sync(&app, dec!(500), vec![keep()], vec![]);
    }
    app
}

fn part(id: Option<&str>, amount: Decimal) -> app::GroupMovementPart<'_> {
    app::GroupMovementPart {
        savings_box_id: id,
        amount,
    }
}

#[test]
fn um_resgate_maior_que_cada_parte_e_dividido_entre_as_caixinhas_cx11() {
    let app = with_withdrawal_of_400();
    let number = group(&app, CDB).pending[0].number;
    app.split_group_movement(
        CDB,
        number,
        &[
            part(Some("reserva"), dec!(250)),
            part(Some("futuro"), dec!(150)),
        ],
    )
    .unwrap();
    assert_eq!(saved(&app, "reserva"), "50.00");
    assert_eq!(saved(&app, "futuro"), "150.00");
    let g = group(&app, CDB);
    assert!(g.pending.is_empty());
    assert_eq!((g.total.as_str(), g.outside.as_str()), ("600.00", "400.00"));
}

#[test]
fn divisao_recusada_nao_muda_nada_cx11() {
    let app = with_withdrawal_of_400();
    let number = group(&app, CDB).pending[0].number;
    assert_eq!(
        app.split_group_movement(
            CDB,
            number,
            &[part(Some("reserva"), dec!(350)), part(None, dec!(50))],
        ),
        Err(AppError::GroupMovementRefused),
        "a reserva só tem 300"
    );
    assert_eq!(
        app.split_group_movement(
            CDB,
            number,
            &[part(Some("reserva"), dec!(100)), part(None, dec!(1))]
        ),
        Err(AppError::GroupMovementRefused),
        "não soma 400"
    );
    let g = group(&app, CDB);
    assert_eq!(g.pending.len(), 1);
    assert_eq!(g.pending[0].number, number);
    assert_eq!(saved(&app, "reserva"), "300.00");
}

#[test]
fn a_caixinha_que_segue_o_banco_diz_qual_grupo_cx11() {
    let app = linked_app();
    app.create_savings_box(
        "solta",
        SavingsBoxInput {
            name: "Solta",
            ..reserve()
        },
        dec!(0),
    )
    .unwrap();
    let boxes = app.savings_boxes().unwrap();
    let group_of = |id: &str| {
        boxes
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .bank_group
            .clone()
    };
    assert_eq!(group_of("reserva"), Some(CDB.to_owned()));
    assert_eq!(group_of("solta"), None);
}

#[test]
fn parte_recusada_pela_caixinha_volta_e_as_outras_ficam_cx11() {
    let app = linked_app();
    let lci = || position("l1", LCI, dec!(500), dec!(500));
    sync(
        &app,
        dec!(1500),
        vec![position("p1", CDB, dec!(1000), dec!(1000)), lci()],
        vec![],
    );
    app.create_savings_box(
        "outra",
        SavingsBoxInput {
            name: "Outra",
            ..reserve()
        },
        dec!(0),
    )
    .unwrap();
    app.create_savings_group(LCI, &[split("outra", dec!(50))])
        .unwrap();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p9", CDB, dec!(300), dec!(300)),
            lci(),
        ],
        vec![],
    );
    let number = group(&app, CDB).pending[0].number;
    assert_eq!(
        app.split_group_movement(
            CDB,
            number,
            &[
                part(Some("reserva"), dec!(200)),
                part(Some("outra"), dec!(100))
            ],
        ),
        Err(AppError::GroupMovementRefused),
        "a outra segue o LCI"
    );
    let g = group(&app, CDB);
    assert_eq!(g.pending.len(), 1, "só a parte recusada volta");
    assert_eq!(g.pending[0].amount, "100.00");
    assert_eq!(saved(&app, "reserva"), "500.00", "a parte aceita fica");
    assert_eq!(saved(&app, "outra"), "50.00");
}

#[test]
fn duas_divisoes_ao_mesmo_tempo_do_mesmo_movimento_ficam_com_uma_so_cx11() {
    for _ in 0..20 {
        let app = with_withdrawal_of_400();
        let number = group(&app, CDB).pending[0].number;
        let barrier = std::sync::Barrier::new(2);
        let results: Vec<Result<(), AppError>> = std::thread::scope(|s| {
            let a = s.spawn(|| {
                barrier.wait();
                app.split_group_movement(
                    CDB,
                    number,
                    &[
                        part(Some("reserva"), dec!(250)),
                        part(Some("futuro"), dec!(150)),
                    ],
                )
            });
            let b = s.spawn(|| {
                barrier.wait();
                app.split_group_movement(
                    CDB,
                    number,
                    &[part(Some("reserva"), dec!(100)), part(None, dec!(300))],
                )
            });
            vec![a.join().unwrap(), b.join().unwrap()]
        });
        assert_eq!(
            results.iter().filter(|r| r.is_ok()).count(),
            1,
            "{:?}",
            results.iter().map(|r| r.is_ok()).collect::<Vec<_>>()
        );
        app.dispatch();
        let g = group(&app, CDB);
        assert!(g.pending.is_empty());
        let in_boxes: Decimal = ["reserva", "futuro"]
            .iter()
            .map(|id| saved(&app, id).parse::<Decimal>().unwrap())
            .sum();
        let outside: Decimal = g.outside.parse().unwrap();
        assert_eq!(in_boxes + outside, dec!(600), "nada contado duas vezes");
    }
}

// ---------- desligar do banco (UG1 a UG3) ----------

fn bank_group_of(app: &App<ManualClock>, id: &str) -> Option<String> {
    app.savings_boxes()
        .unwrap()
        .into_iter()
        .find(|b| b.id == id)
        .unwrap()
        .bank_group
}

#[test]
fn desligar_solta_a_caixinha_e_devolve_o_nome_a_lista_ug1_ug2() {
    let app = linked_app();
    // Uma aplicação nova fica esperando a caixinha no Início.
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p2", CDB, dec!(100), dec!(100)),
        ],
        vec![],
    );
    assert_eq!(group(&app, CDB).pending.len(), 1);

    app.remove_savings_group(CDB).unwrap();
    assert!(app.savings_groups().unwrap().is_empty());
    assert_eq!(bank_group_of(&app, "reserva"), None);
    assert_eq!(saved(&app, "reserva"), "300.00", "fica com o valor de hoje");
    let options: Vec<String> = app
        .bank_group_options()
        .unwrap()
        .into_iter()
        .map(|o| o.asset_name)
        .collect();
    assert_eq!(options, [CDB]);

    // Manual de novo: o rendimento é digitado.
    app.record_savings_box_yield("reserva", dec!(5)).unwrap();
    assert_eq!(saved(&app, "reserva"), "305.00");

    // Desligar de novo não faz nada; uma aplicação nova não volta ao grupo.
    app.remove_savings_group(CDB).unwrap();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p2", CDB, dec!(100), dec!(100)),
            position("p3", CDB, dec!(40), dec!(40)),
        ],
        vec![],
    );
    assert!(app.savings_groups().unwrap().is_empty());
    assert_eq!(saved(&app, "reserva"), "305.00");
}

#[test]
fn desligar_um_grupo_que_nao_existe_avisa_ug1() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert_eq!(
        app.remove_savings_group(CDB).err(),
        Some(AppError::UnknownSavingsGroup)
    );
}

#[test]
fn atribuir_num_grupo_desligado_avisa_que_ele_nao_existe_ug1() {
    let app = linked_app();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p2", CDB, dec!(100), dec!(100)),
        ],
        vec![],
    );
    let number = group(&app, CDB).pending[0].number;
    app.remove_savings_group(CDB).unwrap();
    assert_eq!(
        app.assign_group_movement(CDB, number, Some("reserva"))
            .err(),
        Some(AppError::UnknownSavingsGroup)
    );
}

#[test]
fn ligar_de_novo_o_mesmo_nome_conta_a_aplicacao_nova_uma_vez_ug3() {
    let app = linked_app();
    // O movimento 1 vira aporte da reserva antes de desligar.
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p2", CDB, dec!(100), dec!(100)),
        ],
        vec![],
    );
    let first = group(&app, CDB).pending[0].number;
    app.assign_group_movement(CDB, first, Some("reserva"))
        .unwrap();
    assert_eq!(saved(&app, "reserva"), "400.00");

    app.remove_savings_group(CDB).unwrap();
    app.create_savings_group(CDB, &[split("reserva", dec!(400))])
        .unwrap();
    assert_eq!(bank_group_of(&app, "reserva").as_deref(), Some(CDB));
    assert_eq!(group(&app, CDB).total, "1100.00");
    assert_eq!(saved(&app, "reserva"), "400.00");

    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("p2", CDB, dec!(100), dec!(100)),
            position("p3", CDB, dec!(50), dec!(50)),
        ],
        vec![],
    );
    let next = group(&app, CDB).pending[0].number;
    assert!(next > first, "o número não se repete");
    app.assign_group_movement(CDB, next, Some("reserva"))
        .unwrap();
    assert_eq!(saved(&app, "reserva"), "450.00", "a aplicação nova conta");
}

#[test]
fn grupo_ligado_continua_recusando_criacao_com_o_mesmo_nome_ug3() {
    let app = linked_app();
    assert_eq!(
        app.create_savings_group(CDB, &[]).err(),
        Some(AppError::DuplicateId)
    );
}

// ---------- mover entre o fora e uma caixinha (MV1 a MV3) ----------

fn future<'a>() -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Carro novo",
        goal: dec!(3000),
        deadline: date!(2027 - 02 - 28),
        contribution_day: None,
        match_keyword: None,
    }
}

#[test]
fn mover_do_fora_liga_a_segunda_caixinha_sem_aporte_mv1_mv2() {
    // O RDB de R$ 1.000: 300 na reserva, 700 fora.
    let app = linked_app();
    app.create_savings_box("futuro", future(), dec!(0)).unwrap();
    app.move_group_share(CDB, "futuro", dec!(650), ShareDirection::ToBox)
        .unwrap();
    let g = group(&app, CDB);
    assert_eq!(g.outside, "50.00");
    assert_eq!(g.total, "1000.00");
    assert_eq!(bank_group_of(&app, "futuro").as_deref(), Some(CDB));
    assert_eq!(saved(&app, "futuro"), "650.00");
    let futuro = app
        .savings_boxes()
        .unwrap()
        .into_iter()
        .find(|b| b.id == "futuro")
        .unwrap();
    assert_eq!(futuro.contributed_this_month, "0.00", "não é aporte");
    assert_eq!(
        futuro.monthly_contribution, "783.34",
        "(3000 − 650) / 3, para cima"
    );
    assert_eq!(saved(&app, "reserva"), "300.00");
    assert!(app.refusals().is_empty());

    // E de volta para o fora.
    app.move_group_share(CDB, "reserva", dec!(100), ShareDirection::ToOutside)
        .unwrap();
    assert_eq!(group(&app, CDB).outside, "150.00");
    assert_eq!(saved(&app, "reserva"), "200.00");
}

#[test]
fn mover_mais_que_a_origem_ou_para_caixinha_que_nao_aceita_e_recusado_mv3() {
    let app = linked_app();
    app.create_savings_box("futuro", future(), dec!(0)).unwrap();
    assert_eq!(
        app.move_group_share(CDB, "futuro", dec!(700.01), ShareDirection::ToBox)
            .err(),
        Some(AppError::ShareMoveRefused)
    );
    assert_eq!(
        app.move_group_share(CDB, "reserva", dec!(301), ShareDirection::ToOutside)
            .err(),
        Some(AppError::ShareMoveRefused)
    );
    assert_eq!(
        app.move_group_share(CDB, "futuro", dec!(0), ShareDirection::ToBox)
            .err(),
        Some(AppError::ShareMoveRefused)
    );
    app.close_savings_box("futuro").unwrap();
    assert_eq!(
        app.move_group_share(CDB, "futuro", dec!(10), ShareDirection::ToBox)
            .err(),
        Some(AppError::ShareMoveRefused)
    );
    assert_eq!(
        app.move_group_share(CDB, "sumida", dec!(10), ShareDirection::ToBox)
            .err(),
        Some(AppError::UnknownSavingsBox)
    );
    assert_eq!(
        app.move_group_share("LCI", "reserva", dec!(10), ShareDirection::ToBox)
            .err(),
        Some(AppError::UnknownSavingsGroup)
    );
    assert_eq!(group(&app, CDB).outside, "700.00", "nada mudou");
}

#[test]
fn caixinha_de_outro_grupo_nao_recebe_e_grupo_desligado_avisa_mv3() {
    let app = linked_app();
    sync(
        &app,
        dec!(1500),
        vec![
            position("p1", CDB, dec!(1000), dec!(1000)),
            position("l1", LCI, dec!(500), dec!(500)),
        ],
        vec![],
    );
    app.create_savings_box("futuro", future(), dec!(0)).unwrap();
    app.create_savings_group(LCI, &[split("futuro", dec!(100))])
        .unwrap();
    // A caixinha recusa na reação, e a parte volta ao fora (MV2).
    assert_eq!(
        app.move_group_share(CDB, "futuro", dec!(10), ShareDirection::ToBox)
            .err(),
        Some(AppError::ShareMoveRefused)
    );
    let g = group(&app, CDB);
    assert_eq!(g.outside, "700.00");
    assert!(g.shares.iter().all(|s| s.savings_box_id != "futuro"));
    assert_eq!(saved(&app, "futuro"), "100.00");
    assert!(app.refusals().is_empty(), "a devolução não é uma recusa");
    app.remove_savings_group(CDB).unwrap();
    assert_eq!(
        app.move_group_share(CDB, "reserva", dec!(10), ShareDirection::ToOutside)
            .err(),
        Some(AppError::UnknownSavingsGroup)
    );
}

#[test]
fn a_class_change_alone_does_not_touch_the_group_ac4() {
    let app = linked_app();
    let before = group(&app, CDB);
    let mut p = position("p1", CDB, dec!(1000), dec!(1000));
    p.asset_class = Some(ingestion::AssetClass::FixedIncome);
    sync(&app, dec!(1500), vec![p], vec![]);
    let after = group(&app, CDB);
    assert!(after == before, "o grupo mudou");
    assert!(after.pending.is_empty());
    assert_eq!(saved(&app, "reserva"), "300.00");
    assert!(app.refusals().is_empty());
}

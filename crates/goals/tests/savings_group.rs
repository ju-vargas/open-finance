//! O grupo do banco e as caixinhas que dividem o total dele (CX7, CX8).
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use common::*;
use goals::{
    AssignedShare, BoxShare, GoalsError, GoalsEvent, GroupMovement, GroupMovementKind, Holder,
    PositionReading, SavingsGroup, SavingsGroupId,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

const NAME: &str = " cdb banco x ";

fn group_id() -> SavingsGroupId {
    SavingsGroup::id_for(NAME).unwrap()
}

fn reading<'a>(id: &'a str, value: Decimal, applied: Decimal) -> PositionReading<'a> {
    PositionReading {
        position_id: id,
        asset_name: "CDB BANCO X",
        value: brl(value),
        applied: brl(applied),
    }
}

/// R$ 1.000 em duas aplicações: 300 na reserva, 200 no futuro, 500 fora.
fn group() -> SavingsGroup {
    let mut g = SavingsGroup::create(
        group_id(),
        &[
            reading("p1", dec!(600), dec!(550)),
            reading("p2", dec!(400), dec!(400)),
        ],
        &[
            (box_id("reserva"), brl(dec!(300))),
            (box_id("futuro"), brl(dec!(200))),
        ],
        NOW,
    )
    .unwrap();
    g.take_events();
    g
}

fn shares(g: &SavingsGroup) -> Vec<(String, Decimal)> {
    g.shares()
        .iter()
        .map(|s| (s.savings_box_id.as_str().to_owned(), s.amount.amount()))
        .collect()
}

/// CX7: a soma das partes e dos movimentos sem caixinha é o total do banco.
fn assert_adds_up(g: &SavingsGroup) {
    let pending: Decimal = g
        .pending()
        .iter()
        .map(|m| match m.kind {
            GroupMovementKind::Application => m.amount.amount(),
            GroupMovementKind::Withdrawal => -m.amount.amount(),
        })
        .sum();
    let parts: Decimal = g.shares().iter().map(|s| s.amount.amount()).sum();
    assert_eq!(parts + g.outside().amount() + pending, g.total().amount());
}

fn shared_version(events: &[GoalsEvent]) -> Option<u64> {
    events.iter().find_map(|e| match e {
        GoalsEvent::SavingsGroupShared { version, .. } => Some(*version),
        _ => None,
    })
}

// ---------- criação ----------

#[test]
fn o_id_do_grupo_e_o_nome_normalizado_cx7() {
    assert_eq!(group_id().as_str(), "CDB BANCO X");
    assert!(SavingsGroup::id_for("   ").is_err());
}

#[test]
fn a_criacao_divide_o_total_e_o_resto_fica_fora_cx7() {
    let mut g = SavingsGroup::create(
        group_id(),
        &[
            reading("p1", dec!(600), dec!(550)),
            reading("p2", dec!(400), dec!(400)),
            PositionReading {
                asset_name: "TESOURO SELIC",
                ..reading("p3", dec!(900), dec!(900))
            },
            reading("p4", dec!(0), dec!(100)),
        ],
        &[
            (box_id("reserva"), brl(dec!(300))),
            (box_id("futuro"), brl(dec!(200))),
        ],
        NOW,
    )
    .unwrap();
    assert_eq!(
        g.total().amount(),
        dec!(1000),
        "outro nome e saldo zero ficam fora"
    );
    assert_eq!(g.outside().amount(), dec!(500));
    assert_eq!(
        shares(&g),
        [("futuro".into(), dec!(200)), ("reserva".into(), dec!(300))]
    );
    let events = g.take_events();
    assert!(matches!(events[0], GoalsEvent::SavingsGroupCreated { .. }));
    assert_eq!(shared_version(&events), Some(1));
    assert_adds_up(&g);
}

#[test]
fn a_criacao_recusa_partes_acima_do_total_ou_repetidas_cx7() {
    let positions = [reading("p1", dec!(100), dec!(100))];
    let above = SavingsGroup::create(
        group_id(),
        &positions,
        &[(box_id("a"), brl(dec!(60))), (box_id("b"), brl(dec!(41)))],
        NOW,
    );
    assert_eq!(above.err(), Some(GoalsError::SharesAboveTotal));
    let twice = SavingsGroup::create(
        group_id(),
        &positions,
        &[(box_id("a"), brl(dec!(10))), (box_id("a"), brl(dec!(10)))],
        NOW,
    );
    assert_eq!(twice.err(), Some(GoalsError::RepeatedBox));
    let negative =
        SavingsGroup::create(group_id(), &positions, &[(box_id("a"), brl(dec!(-1)))], NOW);
    assert_eq!(negative.err(), Some(GoalsError::NegativeAmount));
}

// ---------- leituras do banco ----------

#[test]
fn aplicacao_nova_vira_movimento_sem_caixinha_e_o_excesso_e_rendimento_cx7() {
    let mut g = group();
    g.observe(&reading("p9", dec!(301), dec!(300)), TODAY, NOW)
        .unwrap();
    assert_eq!(
        g.pending(),
        [GroupMovement {
            number: 1,
            kind: GroupMovementKind::Application,
            amount: brl(dec!(300)),
            date: TODAY,
        }]
    );
    assert_eq!(g.total().amount(), dec!(1301));
    let events = g.take_events();
    assert!(events.iter().any(|e| matches!(e,
        GoalsEvent::GroupMovementDetected { movement, .. } if movement.number == 1)));
    assert_adds_up(&g);
}

#[test]
fn rendimento_e_dividido_na_proporcao_sem_virar_movimento_cx7() {
    let mut g = group();
    g.observe(&reading("p1", dec!(610), dec!(550)), TODAY, NOW)
        .unwrap();
    assert!(g.pending().is_empty());
    assert_eq!(
        shares(&g),
        [("futuro".into(), dec!(202)), ("reserva".into(), dec!(303))]
    );
    assert_eq!(g.outside().amount(), dec!(505));
    assert_eq!(shared_version(&g.take_events()), Some(2));
    assert_adds_up(&g);
}

#[test]
fn rendimento_que_nao_divide_redondo_fecha_no_centavo_cx7() {
    let mut g = SavingsGroup::create(
        group_id(),
        &[reading("p1", dec!(30), dec!(30))],
        &[
            (box_id("a"), brl(dec!(10))),
            (box_id("b"), brl(dec!(10))),
            (box_id("c"), brl(dec!(10))),
        ],
        NOW,
    )
    .unwrap();
    g.observe(&reading("p1", dec!(31), dec!(30)), TODAY, NOW)
        .unwrap();
    assert_eq!(
        shares(&g),
        [
            ("a".into(), dec!(10.34)),
            ("b".into(), dec!(10.33)),
            ("c".into(), dec!(10.33))
        ]
    );
    g.observe(&reading("p1", dec!(30), dec!(30)), TODAY, NOW)
        .unwrap();
    assert_adds_up(&g);
    assert!(g.shares().iter().all(|s| !s.amount.is_negative()));
}

#[test]
fn perda_maior_que_as_partes_zera_as_caixinhas_e_o_resto_fica_fora_cx7() {
    let mut g = SavingsGroup::create(
        group_id(),
        &[reading("p1", dec!(100), dec!(100))],
        &[(box_id("a"), brl(dec!(100)))],
        NOW,
    )
    .unwrap();
    g.observe(&reading("p2", dec!(50), dec!(50)), TODAY, NOW)
        .unwrap();
    g.observe(&reading("p1", dec!(20), dec!(100)), TODAY, NOW)
        .unwrap();
    g.observe(&reading("p2", dec!(10), dec!(50)), TODAY, NOW)
        .unwrap();
    assert_eq!(shares(&g), [("a".into(), dec!(0))]);
    assert_eq!(g.outside().amount(), dec!(-20));
    assert_adds_up(&g);
}

#[test]
fn valor_aplicado_que_desce_e_resgate_parcial_cx7() {
    let mut g = group();
    g.observe(&reading("p1", dec!(400), dec!(350)), TODAY, NOW)
        .unwrap();
    assert_eq!(g.pending().len(), 1);
    assert_eq!(g.pending()[0].kind, GroupMovementKind::Withdrawal);
    assert_eq!(g.pending()[0].amount.amount(), dec!(200));
    assert_eq!(
        g.outside().amount(),
        dec!(500),
        "sem rendimento: 600-400 = 200 resgatados"
    );
    assert_adds_up(&g);
}

#[test]
fn saldo_zero_e_resgate_de_todo_o_aplicado_e_a_aplicacao_sai_cx7() {
    let mut g = group();
    g.observe(&reading("p2", dec!(0), dec!(400)), TODAY, NOW)
        .unwrap();
    assert_eq!(g.pending()[0].kind, GroupMovementKind::Withdrawal);
    assert_eq!(g.pending()[0].amount.amount(), dec!(400));
    assert_eq!(g.total().amount(), dec!(600));
    assert_eq!(g.outside().amount(), dec!(500), "não virou perda");
    g.take_events();
    g.observe(&reading("p2", dec!(0), dec!(400)), TODAY, NOW)
        .unwrap();
    assert!(g.take_events().is_empty());
    assert_eq!(g.pending().len(), 1);
    assert_adds_up(&g);
}

#[test]
fn a_mesma_leitura_duas_vezes_nao_muda_nada_cx7() {
    let mut g = group();
    g.observe(&reading("p1", dec!(600), dec!(550)), TODAY, NOW)
        .unwrap();
    g.observe(
        &PositionReading {
            asset_name: "OUTRO",
            ..reading("p7", dec!(10), dec!(10))
        },
        TODAY,
        NOW,
    )
    .unwrap();
    assert!(g.take_events().is_empty());
    assert_eq!(g.total().amount(), dec!(1000));
}

#[test]
fn leitura_em_outra_moeda_e_recusada_cx7() {
    let mut g = group();
    let usd = goals::Money::new(dec!(5), "USD").unwrap();
    let wrong = PositionReading {
        value: usd,
        applied: usd,
        ..reading("p9", dec!(0), dec!(0))
    };
    assert_eq!(
        g.observe(&wrong, TODAY, NOW).err(),
        Some(GoalsError::CurrencyMismatch)
    );
}

// ---------- atribuição ----------

fn with_application() -> SavingsGroup {
    let mut g = group();
    g.observe(&reading("p9", dec!(300), dec!(300)), TODAY, NOW)
        .unwrap();
    g.take_events();
    g
}

#[test]
fn atribuir_a_aplicacao_soma_na_parte_da_caixinha_cx7() {
    let mut g = with_application();
    g.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    assert!(g.pending().is_empty());
    assert_eq!(
        shares(&g),
        [("futuro".into(), dec!(200)), ("reserva".into(), dec!(600))]
    );
    let events = g.take_events();
    assert!(events.iter().any(|e| matches!(e,
        GoalsEvent::GroupMovementAssigned { movement, holder: Holder::Box(b), .. }
            if movement.number == 1 && b.as_str() == "reserva")));
    assert!(events.iter().any(|e| matches!(e,
        GoalsEvent::GroupMovementAssigned { assigned: Some(a), .. }
            if a.version == 2 && a.share.amount.amount() == dec!(600))));
    assert_eq!(
        shared_version(&events),
        None,
        "a parte vai no próprio evento"
    );
    assert_adds_up(&g);

    g.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    assert!(
        g.take_events().is_empty(),
        "a mesma atribuição de novo não faz nada"
    );
    assert_eq!(
        g.assign(1, Holder::Box(box_id("futuro")), NOW).err(),
        Some(GoalsError::AlreadyAssigned)
    );
    assert_eq!(
        g.assign(9, Holder::Outside, NOW).err(),
        Some(GoalsError::NotPending)
    );
}

#[test]
fn caixinha_nova_entra_no_grupo_pela_atribuicao_cx7() {
    let mut g = with_application();
    g.assign(1, Holder::Box(box_id("moto")), NOW).unwrap();
    assert!(shares(&g).contains(&("moto".into(), dec!(300))));
    assert_adds_up(&g);
}

#[test]
fn atribuir_ao_fora_nao_publica_partes_cx7() {
    let mut g = with_application();
    g.assign(1, Holder::Outside, NOW).unwrap();
    assert_eq!(g.outside().amount(), dec!(800));
    assert_eq!(shared_version(&g.take_events()), None);
    assert_adds_up(&g);
}

#[test]
fn resgate_maior_que_a_parte_e_recusado_cx7() {
    let mut g = group();
    g.observe(&reading("p2", dec!(0), dec!(400)), TODAY, NOW)
        .unwrap();
    g.take_events();
    assert_eq!(
        g.assign(1, Holder::Box(box_id("futuro")), NOW).err(),
        Some(GoalsError::ShareTooSmall)
    );
    assert_eq!(g.pending().len(), 1);
    assert!(g.take_events().is_empty());
    g.assign(1, Holder::Outside, NOW).unwrap();
    assert_eq!(g.outside().amount(), dec!(100));
    assert_adds_up(&g);
}

#[test]
fn movimento_recusado_pela_caixinha_volta_a_ficar_sem_caixinha_cx7() {
    let mut g = with_application();
    g.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    g.take_events();
    g.return_movement(1, NOW).unwrap();
    assert_eq!(g.pending().len(), 1);
    assert!(shares(&g).contains(&("reserva".into(), dec!(300))));
    let events = g.take_events();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, GoalsEvent::GroupMovementReturned { number: 1, .. }))
    );
    assert_eq!(shared_version(&events), Some(3));
    assert_adds_up(&g);
    g.return_movement(1, NOW).unwrap();
    assert!(g.take_events().is_empty(), "devolver de novo não faz nada");
}

#[test]
fn caixinha_encerrada_ou_de_outro_grupo_tem_a_parte_levada_para_fora_cx7() {
    let mut g = group();
    g.release_box(&box_id("reserva"), NOW).unwrap();
    assert_eq!(shares(&g), [("futuro".into(), dec!(200))]);
    assert_eq!(g.outside().amount(), dec!(800));
    assert!(shared_version(&g.take_events()).is_some());
    g.release_box(&box_id("reserva"), NOW).unwrap();
    assert!(g.take_events().is_empty());
    assert_adds_up(&g);
}

// ---------- snapshot ----------

#[test]
fn o_grupo_volta_da_gravacao_e_um_estado_que_nao_fecha_e_recusado_cx7() {
    let mut g = with_application();
    g.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    g.observe(&reading("p8", dec!(50), dec!(50)), TODAY, NOW)
        .unwrap();
    let s = g.snapshot();
    let back = SavingsGroup::restore(s.clone()).unwrap();
    assert_eq!(back.snapshot(), s);
    assert_eq!(back.shares(), g.shares());

    let mut broken = s.clone();
    broken.outside = brl(dec!(1));
    assert_eq!(
        SavingsGroup::restore(broken).err(),
        Some(GoalsError::InvalidSnapshot)
    );
    let mut repeated = s;
    let again = repeated.pending[0].clone();
    repeated.pending.push(again);
    assert!(SavingsGroup::restore(repeated).is_err());
}

// ---------- a caixinha ligada (CX8) ----------

fn share(amount: Decimal) -> BoxShare {
    BoxShare {
        savings_box_id: box_id("viagem"),
        amount: brl(amount),
    }
}

#[test]
fn a_primeira_parte_liga_a_caixinha_e_recalcula_o_aporte_cx8() {
    let mut b = trip_box();
    b.take_events();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert_eq!(b.group(), Some(&group_id()));
    assert_eq!(b.saved_amount().amount(), dec!(500));
    assert_eq!(b.monthly_contribution().amount(), dec!(100), "(1200-500)/7");
    assert!(
        b.take_events()
            .iter()
            .any(|e| matches!(e, GoalsEvent::SavingsBoxUpdated { .. }))
    );
}

#[test]
fn parte_nova_e_rendimento_e_versao_vista_nao_muda_nada_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    let monthly = b.monthly_contribution();
    b.take_events();
    b.apply_group_share(&group_id(), 2, &share(dec!(503)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount().amount(), dec!(503));
    assert_eq!(
        b.monthly_contribution(),
        monthly,
        "rendimento não muda o aporte do mês"
    );
    assert_eq!(b.take_events().len(), 1);
    b.update(details(dec!(1200), date!(2027 - 06 - 30)), NOW)
        .unwrap();
    assert_eq!(
        b.monthly_contribution(),
        monthly,
        "editar no mês usa o guardado do começo do mês, sem o rendimento (G10)"
    );
    b.take_events();
    b.apply_group_share(&group_id(), 2, &share(dec!(503)), NOW)
        .unwrap();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert!(b.take_events().is_empty());
    assert_eq!(b.saved_amount().amount(), dec!(503));
}

#[test]
fn parte_de_outro_grupo_e_recusada_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert_eq!(
        b.apply_group_share(&other(), 5, &share(dec!(1)), NOW).err(),
        Some(GoalsError::OtherGroup)
    );
}

#[test]
fn caixinha_encerrada_ignora_a_parte_cx8() {
    let mut b = trip_box();
    b.close(NOW).unwrap();
    b.take_events();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert!(b.take_events().is_empty());
    assert_eq!(b.group(), None);
}

fn other() -> SavingsGroupId {
    SavingsGroup::id_for("LCI").unwrap()
}

fn assigned(version: u64, amount: Decimal) -> goals::AssignedShare {
    goals::AssignedShare {
        version,
        share: share(amount),
    }
}

fn application(number: u64, amount: Decimal) -> GroupMovement {
    GroupMovement {
        number,
        kind: GroupMovementKind::Application,
        amount: brl(amount),
        date: TODAY,
    }
}

#[test]
fn aplicacao_atribuida_e_aporte_do_mes_uma_vez_so_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    b.take_events();
    b.record_group_movement(
        &group_id(),
        &application(7, dec!(100)),
        &assigned(2, dec!(600)),
        NOW,
    )
    .unwrap();
    b.record_group_movement(
        &group_id(),
        &application(7, dec!(100)),
        &assigned(2, dec!(600)),
        NOW,
    )
    .unwrap();
    assert_eq!(b.contributed_in(december()).amount(), dec!(100));
    assert_eq!(b.saved_amount().amount(), dec!(600));
    let events = b.take_events();
    assert!(matches!(events.as_slice(),
        [GoalsEvent::ContributionRecorded { transaction_id, .. }]
            if transaction_id.as_str() == "grupo:CDB BANCO X:7"));
    assert_eq!(b.contributions()[0].how, goals::MatchKind::Assigned);
}

#[test]
fn resgate_atribuido_baixa_o_guardado_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    let withdrawal = GroupMovement {
        kind: GroupMovementKind::Withdrawal,
        ..application(8, dec!(200))
    };
    b.record_group_movement(&group_id(), &withdrawal, &assigned(2, dec!(300)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount().amount(), dec!(300));
}

#[test]
fn movimento_de_grupo_em_caixinha_que_nao_e_dele_e_recusado_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert_eq!(
        b.record_group_movement(
            &other(),
            &application(1, dec!(10)),
            &assigned(1, dec!(10)),
            NOW
        )
        .err(),
        Some(GoalsError::OtherGroup)
    );
}

#[test]
fn caixinha_ligada_recusa_rendimento_digitado_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    assert_eq!(
        b.record_yield(brl(dec!(5)), TODAY, NOW).err(),
        Some(GoalsError::LinkedToGroup)
    );
}

#[test]
fn a_ligacao_volta_da_gravacao_e_linha_antiga_nao_tem_grupo_cx8() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 4, &share(dec!(500)), NOW)
        .unwrap();
    let s = b.snapshot();
    let mut back = goals::SavingsBox::restore(s.clone()).unwrap();
    assert_eq!(back.group(), Some(&group_id()));
    back.apply_group_share(&group_id(), 4, &share(dec!(1)), NOW)
        .unwrap();
    assert_eq!(
        back.saved_amount().amount(),
        dec!(500),
        "a versão também volta"
    );
    let mut old = s;
    old.group = None;
    old.group_version = 0;
    assert_eq!(goals::SavingsBox::restore(old).unwrap().group(), None);
}

#[test]
fn caixinha_ligada_nao_e_candidata_no_extrato_cx8() {
    use goals::{Recognition, TransactionToMatch, recognize};
    let mut b = goals::SavingsBox::create(
        box_id("viagem"),
        goals::SavingsBoxDetails {
            match_keyword: Some("viagem"),
            ..details(dec!(1200), date!(2027 - 06 - 30))
        },
        brl(dec!(0)),
        START_OF_MONTH,
        NOW,
    )
    .unwrap();
    let id = tx("t1");
    let outflow = TransactionToMatch {
        transaction_id: &id,
        date: TODAY,
        amount: brl(dec!(-100)),
        description: "Aplicação viagem",
    };
    assert_ne!(
        recognize(&outflow, &[], &[b.clone()], 10),
        Recognition::Nothing
    );
    b.apply_group_share(&group_id(), 1, &share(dec!(0)), NOW)
        .unwrap();
    assert_eq!(recognize(&outflow, &[], &[b], 10), Recognition::Nothing);
}

// ---------- os eventos do grupo entregues às caixinhas, em ordem (CX8) ----------

/// Entrega os eventos do grupo às caixinhas na ordem da fila, como fará a
/// reação do app, e devolve a caixinha pedida.
fn deliver(events: &[GoalsEvent], boxes: &mut [goals::SavingsBox]) {
    for event in events {
        match event {
            GoalsEvent::SavingsGroupShared {
                savings_group_id,
                version,
                shares,
                ..
            } => {
                for share in shares {
                    if let Some(b) = boxes.iter_mut().find(|b| b.id() == &share.savings_box_id) {
                        b.apply_group_share(savings_group_id, *version, share, NOW)
                            .unwrap();
                    }
                }
            }
            GoalsEvent::GroupMovementAssigned {
                savings_group_id,
                movement,
                assigned: Some(assigned),
                ..
            } => {
                let b = boxes
                    .iter_mut()
                    .find(|b| b.id() == &assigned.share.savings_box_id)
                    .unwrap();
                b.record_group_movement(savings_group_id, movement, assigned, NOW)
                    .unwrap();
            }
            _ => {}
        }
    }
}

fn named_box(id: &str, created: time::Date) -> goals::SavingsBox {
    let mut b = goals::SavingsBox::create(
        box_id(id),
        details(dec!(5000), date!(2027 - 06 - 30)),
        brl(dec!(0)),
        created,
        NOW,
    )
    .unwrap();
    b.take_events();
    b
}

#[test]
fn caixinha_ja_ligada_recebe_a_aplicacao_como_aporte_e_fica_com_a_parte_cx8() {
    let mut g = SavingsGroup::create(
        group_id(),
        &[reading("p1", dec!(1000), dec!(1000))],
        &[(box_id("reserva"), brl(dec!(300)))],
        NOW,
    )
    .unwrap();
    let mut boxes = [named_box("reserva", START_OF_MONTH)];
    deliver(&g.take_events(), &mut boxes);
    g.observe(&reading("p9", dec!(200), dec!(200)), TODAY, NOW)
        .unwrap();
    g.observe(&reading("p1", dec!(1012), dec!(1000)), TODAY, NOW)
        .unwrap();
    g.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    let events = g.take_events();
    deliver(&events, &mut boxes);
    deliver(&events, &mut boxes);
    let share = g.shares()[0].amount;
    assert_eq!(boxes[0].saved_amount(), share);
    assert_eq!(boxes[0].contributed_in(december()).amount(), dec!(200));

    g.observe(&reading("p1", dec!(1040), dec!(1000)), TODAY, NOW)
        .unwrap();
    deliver(&g.take_events(), &mut boxes);
    deliver(&events, &mut boxes);
    assert_eq!(
        boxes[0].saved_amount(),
        g.shares()[0].amount,
        "a atribuição antiga entregue de novo não volta a parte"
    );
}

#[test]
fn caixinha_nova_entra_pela_atribuicao_com_a_aplicacao_como_aporte_cx8() {
    let mut g = with_application();
    let mut boxes = [named_box("moto", START_OF_MONTH)];
    g.assign(1, Holder::Box(box_id("moto")), NOW).unwrap();
    deliver(&g.take_events(), &mut boxes);
    assert_eq!(boxes[0].group(), Some(&group_id()));
    assert_eq!(boxes[0].saved_amount().amount(), dec!(300));
    assert_eq!(boxes[0].contributed_in(december()).amount(), dec!(300));
    assert_eq!(
        boxes[0].monthly_contribution().amount(),
        dec!(714.29),
        "o aporte do mês parte de zero: os 300 são aporte, não valor inicial"
    );
}

#[test]
fn caixinha_criada_depois_da_aplicacao_fica_com_ela_de_valor_inicial_cx8() {
    let mut g = group();
    g.observe(
        &reading("p9", dec!(300), dec!(300)),
        date!(2026 - 12 - 05),
        NOW,
    )
    .unwrap();
    g.take_events();
    let mut boxes = [named_box("moto", TODAY)];
    g.assign(1, Holder::Box(box_id("moto")), NOW).unwrap();
    deliver(&g.take_events(), &mut boxes);
    assert_eq!(boxes[0].saved_amount().amount(), dec!(300));
    assert_eq!(
        boxes[0].contributed_in(december()).amount(),
        dec!(0),
        "o dinheiro já estava lá quando a caixinha nasceu (SL5)"
    );
}

#[test]
fn devolver_depois_da_caixinha_sair_leva_o_valor_para_fora_cx7() {
    let mut g2 = with_application();
    g2.assign(1, Holder::Box(box_id("reserva")), NOW).unwrap();
    g2.release_box(&box_id("reserva"), NOW).unwrap();
    g2.return_movement(1, NOW).unwrap();
    assert_eq!(
        shares(&g2),
        [("futuro".into(), dec!(200))],
        "a caixinha não volta"
    );
    assert_eq!(g2.outside().amount(), dec!(800));
    assert_adds_up(&g2);
}

#[test]
fn aplicacao_que_acaba_e_resgate_do_saldo_inteiro_cx7() {
    let mut g = group();
    g.observe(&reading("p1", dec!(0), dec!(550)), TODAY, NOW)
        .unwrap();
    assert_eq!(g.pending()[0].kind, GroupMovementKind::Withdrawal);
    assert_eq!(
        g.pending()[0].amount.amount(),
        dec!(600),
        "o banco mostra os 600 saindo, não os 550 aplicados"
    );
    assert_eq!(g.outside().amount(), dec!(500));
    assert_adds_up(&g);
}

#[test]
fn nome_de_ate_100_caracteres_continua_sendo_o_id_ln1() {
    let longest = SavingsGroup::id_for(&format!("  {}  ", "x".repeat(100))).unwrap();
    assert_eq!(longest.as_str(), "X".repeat(100));
    assert!(goals::group_movement_id(&longest, u64::MAX).is_ok());
}

fn long_name(tail: &str) -> String {
    format!(
        "RDB LIQUIDEZ DIARIA {} {tail}",
        "EMISSOR FINANCEIRO S.A. ".repeat(5)
    )
}

#[test]
fn nome_longo_vira_comeco_mais_impressao_digital_ln1() {
    let name = long_name("A");
    assert!(name.chars().count() > 100);
    let id = SavingsGroup::id_for(&name).unwrap();
    assert_eq!(id.as_str().chars().count(), 100);
    let (start, digest) = id.as_str().split_at(84);
    assert_eq!(start, format!("{}~", &name.to_uppercase()[..83]));
    assert!(
        digest
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
    );
    assert!(goals::group_movement_id(&id, u64::MAX).is_ok());
    assert_eq!(
        SavingsGroup::id_for(&format!("  {}  ", name.to_lowercase())).unwrap(),
        id,
        "o mesmo nome normalizado dá o mesmo id"
    );
}

#[test]
fn nomes_longos_com_o_mesmo_comeco_tem_ids_diferentes_ln1() {
    let a = SavingsGroup::id_for(&long_name("A")).unwrap();
    let b = SavingsGroup::id_for(&long_name("B")).unwrap();
    assert_ne!(a, b);
}

#[test]
fn grupo_de_nome_longo_reconhece_as_aplicacoes_do_nome_ln1() {
    let name = long_name("A");
    let other = long_name("B");
    let read = |id: &'static str, asset_name: &'static str, value: Decimal| PositionReading {
        position_id: id,
        asset_name,
        value: brl(value),
        applied: brl(value),
    };
    let name: &'static str = Box::leak(name.into_boxed_str());
    let other: &'static str = Box::leak(other.into_boxed_str());
    let mut g = SavingsGroup::create(
        SavingsGroup::id_for(name).unwrap(),
        &[read("p1", name, dec!(500)), read("p2", other, dec!(900))],
        &[(box_id("reserva"), brl(dec!(500)))],
        NOW,
    )
    .unwrap();
    assert_eq!(g.total().amount(), dec!(500), "só o nome do grupo entra");
    g.observe(&read("p3", name, dec!(100)), TODAY, NOW).unwrap();
    g.observe(&read("p4", other, dec!(100)), TODAY, NOW)
        .unwrap();
    assert_eq!(g.total().amount(), dec!(600));
    assert_eq!(g.pending().len(), 1);
    let back = SavingsGroup::restore(g.snapshot()).unwrap();
    assert_eq!(back.snapshot(), g.snapshot());
}

// ---------- divisão de um movimento (CX11) ----------

#[test]
fn dividir_troca_o_movimento_por_partes_sem_caixinha_cx11() {
    let mut g = with_application();
    let numbers = g.split(1, &[brl(dec!(100)), brl(dec!(200))], NOW).unwrap();
    assert_eq!(numbers, [2, 3]);
    let pending: Vec<(u64, Decimal)> = g
        .pending()
        .iter()
        .map(|m| (m.number, m.amount.amount()))
        .collect();
    assert_eq!(pending, [(2, dec!(100)), (3, dec!(200))]);
    assert!(
        g.pending()
            .iter()
            .all(|m| m.kind == GroupMovementKind::Application && m.date == TODAY)
    );
    assert!(g.take_events().iter().any(|e| matches!(e,
        GoalsEvent::GroupMovementSplit { number: 1, parts, .. } if parts.len() == 2)));
    assert_adds_up(&g);
    g.assign(2, Holder::Box(box_id("reserva")), NOW).unwrap();
    g.assign(3, Holder::Outside, NOW).unwrap();
    assert_adds_up(&g);
}

#[test]
fn divisao_que_nao_soma_o_valor_ou_com_uma_parte_so_e_recusada_cx11() {
    let mut g = with_application();
    for parts in [
        vec![brl(dec!(100)), brl(dec!(199.99))],
        vec![brl(dec!(300))],
        vec![brl(dec!(301)), brl(dec!(-1))],
        vec![brl(dec!(300)), brl(dec!(0))],
    ] {
        assert_eq!(
            g.split(1, &parts, NOW).err(),
            Some(GoalsError::InvalidSplit),
            "{parts:?}"
        );
    }
    assert_eq!(
        g.split(9, &[brl(dec!(1)), brl(dec!(1))], NOW).err(),
        Some(GoalsError::NotPending)
    );
    assert_eq!(g.pending().len(), 1);
    assert!(g.take_events().is_empty());
}

#[test]
fn o_grupo_dividido_volta_da_gravacao_cx11() {
    let mut g = with_application();
    g.split(1, &[brl(dec!(100)), brl(dec!(200))], NOW).unwrap();
    g.assign(2, Holder::Box(box_id("reserva")), NOW).unwrap();
    let s = g.snapshot();
    assert_eq!(SavingsGroup::restore(s.clone()).unwrap().snapshot(), s);
}

// ---------- desligar do banco (UG1 a UG4) ----------

fn removed_kinds(events: &[GoalsEvent]) -> Vec<Vec<String>> {
    events
        .iter()
        .filter_map(|e| match e {
            GoalsEvent::SavingsGroupRemoved {
                savings_group_id,
                savings_box_ids,
                ..
            } => {
                assert_eq!(savings_group_id, &group_id());
                Some(
                    savings_box_ids
                        .iter()
                        .map(|b| b.as_str().to_owned())
                        .collect(),
                )
            }
            _ => None,
        })
        .collect()
}

#[test]
fn desligar_zera_o_grupo_e_avisa_as_caixinhas_ug1() {
    let mut g = with_application();
    g.remove(NOW).unwrap();
    assert!(g.is_removed());
    assert_eq!(g.total().amount(), dec!(0));
    assert_eq!(g.outside().amount(), dec!(0));
    assert!(g.shares().is_empty());
    assert!(g.pending().is_empty());
    assert_eq!(
        removed_kinds(&g.take_events()),
        [vec!["futuro".to_owned(), "reserva".to_owned()]]
    );
    g.remove(NOW).unwrap();
    assert!(g.take_events().is_empty(), "desligar de novo não faz nada");
}

#[test]
fn grupo_desligado_ignora_o_banco_e_recusa_atribuir_e_dividir_ug1() {
    let mut g = with_application();
    g.remove(NOW).unwrap();
    g.take_events();
    g.observe(&reading("p10", dec!(50), dec!(50)), TODAY, NOW)
        .unwrap();
    g.observe(&reading("p1", dec!(0), dec!(550)), TODAY, NOW)
        .unwrap();
    assert_eq!(g.total().amount(), dec!(0));
    assert!(g.pending().is_empty());
    assert_eq!(
        g.assign(1, Holder::Outside, NOW).err(),
        Some(GoalsError::GroupRemoved)
    );
    assert_eq!(
        g.split(1, &[brl(dec!(1)), brl(dec!(2))], NOW).err(),
        Some(GoalsError::GroupRemoved)
    );
    g.return_movement(1, NOW).unwrap();
    g.release_box(&box_id("reserva"), NOW).unwrap();
    assert!(g.take_events().is_empty());
    assert_adds_up(&g);
}

#[test]
fn ligar_de_novo_volta_com_as_aplicacoes_de_hoje_sem_repetir_numeros_ug3() {
    let mut g = with_application();
    let old_number = g.pending()[0].number;
    g.remove(NOW).unwrap();
    g.take_events();
    g.relink(
        &[reading("p1", dec!(600), dec!(550))],
        &[(box_id("viagem"), brl(dec!(100)))],
        NOW,
    )
    .unwrap();
    assert!(!g.is_removed());
    assert_eq!(g.total().amount(), dec!(600));
    assert_eq!(shares(&g), [("viagem".to_owned(), dec!(100))]);
    assert_eq!(g.outside().amount(), dec!(500));
    let events = g.take_events();
    assert!(matches!(
        events.as_slice(),
        [
            GoalsEvent::SavingsGroupCreated { .. },
            GoalsEvent::SavingsGroupShared { .. }
        ]
    ));
    g.observe(&reading("p11", dec!(10), dec!(10)), TODAY, NOW)
        .unwrap();
    assert!(g.pending()[0].number > old_number, "o número não se repete");
    assert_adds_up(&g);
}

#[test]
fn ligar_de_novo_um_grupo_que_nao_foi_desligado_e_recusado_ug3() {
    let mut g = group();
    assert_eq!(
        g.relink(&[], &[], NOW).err(),
        Some(GoalsError::GroupNotRemoved)
    );
    let mut removed = group();
    removed.remove(NOW).unwrap();
    assert_eq!(
        removed
            .relink(&[], &[(box_id("viagem"), brl(dec!(1)))], NOW)
            .err(),
        Some(GoalsError::SharesAboveTotal)
    );
    assert!(removed.is_removed(), "a recusa não muda nada");
}

#[test]
fn grupo_desligado_volta_da_gravacao_e_estado_misturado_e_recusado_ug4() {
    let mut g = with_application();
    g.remove(NOW).unwrap();
    let s = g.snapshot();
    assert!(s.removed);
    assert_eq!(SavingsGroup::restore(s.clone()).unwrap().snapshot(), s);
    let mut mixed = with_application().snapshot();
    mixed.removed = true;
    assert_eq!(
        SavingsGroup::restore(mixed).err(),
        Some(GoalsError::InvalidSnapshot)
    );
}

#[test]
fn caixinha_solta_volta_a_ser_manual_com_o_valor_de_hoje_ug2() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 3, &share(dec!(500)), NOW)
        .unwrap();
    let monthly = b.monthly_contribution();
    b.take_events();
    b.unlink_group(&group_id(), NOW).unwrap();
    assert_eq!(b.group(), None);
    assert_eq!(b.saved_amount().amount(), dec!(500));
    assert_eq!(
        b.monthly_contribution(),
        monthly,
        "o aporte do mês não muda"
    );
    assert!(b.take_events().is_empty());
    let s = b.snapshot();
    assert_eq!(s.group_version, 0);
    goals::SavingsBox::restore(s).unwrap();
    b.record_yield(brl(dec!(5)), TODAY, NOW).unwrap();
    assert_eq!(b.saved_amount().amount(), dec!(505));
    b.apply_group_share(&other(), 1, &share(dec!(50)), NOW)
        .unwrap();
    assert_eq!(b.group(), Some(&other()), "pode ser ligada a outro grupo");
}

#[test]
fn soltar_de_novo_de_outro_grupo_ou_encerrada_nao_muda_nada_ug2() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    b.unlink_group(&other(), NOW).unwrap();
    assert_eq!(b.group(), Some(&group_id()));
    b.unlink_group(&group_id(), NOW).unwrap();
    b.unlink_group(&group_id(), NOW).unwrap();
    assert_eq!(b.group(), None);

    let mut closed = trip_box();
    closed
        .apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    closed.close(NOW).unwrap();
    let before = closed.snapshot();
    closed.unlink_group(&group_id(), NOW).unwrap();
    assert_eq!(closed.snapshot(), before);
}

#[test]
fn caixinha_solta_volta_a_ser_candidata_no_extrato_ug2() {
    use goals::{Recognition, TransactionToMatch, recognize};
    let mut b = goals::SavingsBox::create(
        box_id("viagem"),
        goals::SavingsBoxDetails {
            match_keyword: Some("viagem"),
            ..details(dec!(1200), date!(2027 - 06 - 30))
        },
        brl(dec!(0)),
        START_OF_MONTH,
        NOW,
    )
    .unwrap();
    b.apply_group_share(&group_id(), 1, &share(dec!(0)), NOW)
        .unwrap();
    b.unlink_group(&group_id(), NOW).unwrap();
    let id = tx("t1");
    let outflow = TransactionToMatch {
        transaction_id: &id,
        date: TODAY,
        amount: brl(dec!(-100)),
        description: "Aplicação viagem",
    };
    assert_ne!(recognize(&outflow, &[], &[b], 10), Recognition::Nothing);
}

// ---------- mover entre o fora e uma caixinha (MV1, MV2) ----------

fn moved(events: &[GoalsEvent]) -> Vec<(Holder, Holder, Decimal, u64, String, Decimal)> {
    events
        .iter()
        .filter_map(|e| match e {
            GoalsEvent::GroupShareMoved {
                from,
                to,
                amount,
                assigned,
                ..
            } => Some((
                from.clone(),
                to.clone(),
                amount.amount(),
                assigned.version,
                assigned.share.savings_box_id.as_str().to_owned(),
                assigned.share.amount.amount(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn mover_do_fora_para_uma_caixinha_mantem_o_total_mv1() {
    let mut g = group();
    g.move_share(
        &Holder::Outside,
        &Holder::Box(box_id("viagem")),
        brl(dec!(200)),
        NOW,
    )
    .unwrap();
    assert_eq!(g.outside().amount(), dec!(300));
    assert_eq!(
        shares(&g),
        [
            ("futuro".to_owned(), dec!(200)),
            ("reserva".to_owned(), dec!(300)),
            ("viagem".to_owned(), dec!(200))
        ]
    );
    assert_adds_up(&g);
    let events = g.take_events();
    assert_eq!(events.len(), 1, "sem SavingsGroupShared");
    let m = moved(&events);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].0, Holder::Outside);
    assert_eq!(m[0].1, Holder::Box(box_id("viagem")));
    assert_eq!(m[0].2, dec!(200));
    assert_eq!((m[0].4.as_str(), m[0].5), ("viagem", dec!(200)));
    assert!(m[0].3 > 1, "a versão das partes sobe");
}

#[test]
fn mover_da_caixinha_para_o_fora_mv1() {
    let mut g = group();
    g.move_share(
        &Holder::Box(box_id("reserva")),
        &Holder::Outside,
        brl(dec!(300)),
        NOW,
    )
    .unwrap();
    assert_eq!(g.outside().amount(), dec!(800));
    assert_eq!(
        shares(&g),
        [
            ("futuro".to_owned(), dec!(200)),
            ("reserva".to_owned(), dec!(0))
        ]
    );
    assert_adds_up(&g);
    let m = moved(&g.take_events());
    assert_eq!((m[0].4.as_str(), m[0].5), ("reserva", dec!(0)));
}

#[test]
fn mover_mais_que_a_origem_zero_ou_entre_iguais_e_recusado_mv1() {
    let mut g = group();
    let before = g.snapshot();
    let to_box = Holder::Box(box_id("viagem"));
    assert_eq!(
        g.move_share(&Holder::Outside, &to_box, brl(dec!(500.01)), NOW)
            .err(),
        Some(GoalsError::ShareTooSmall)
    );
    assert_eq!(
        g.move_share(
            &Holder::Box(box_id("futuro")),
            &Holder::Outside,
            brl(dec!(201)),
            NOW
        )
        .err(),
        Some(GoalsError::ShareTooSmall)
    );
    assert_eq!(
        g.move_share(&Holder::Outside, &to_box, brl(dec!(0)), NOW)
            .err(),
        Some(GoalsError::NonPositiveAmount)
    );
    assert_eq!(
        g.move_share(&Holder::Outside, &to_box, brl(dec!(-1)), NOW)
            .err(),
        Some(GoalsError::NonPositiveAmount)
    );
    assert_eq!(
        g.move_share(&Holder::Box(box_id("reserva")), &to_box, brl(dec!(1)), NOW)
            .err(),
        Some(GoalsError::InvalidMove)
    );
    assert_eq!(
        g.move_share(&Holder::Outside, &Holder::Outside, brl(dec!(1)), NOW)
            .err(),
        Some(GoalsError::InvalidMove)
    );
    assert_eq!(
        g.move_share(
            &Holder::Outside,
            &to_box,
            goals::Money::new(dec!(1), "USD").unwrap(),
            NOW
        )
        .err(),
        Some(GoalsError::CurrencyMismatch)
    );
    assert_eq!(g.snapshot(), before);
    assert!(g.take_events().is_empty());
    g.remove(NOW).unwrap();
    assert_eq!(
        g.move_share(&Holder::Outside, &to_box, brl(dec!(1)), NOW)
            .err(),
        Some(GoalsError::GroupRemoved)
    );
}

fn moved_share(version: u64, amount: Decimal) -> goals::AssignedShare {
    goals::AssignedShare {
        version,
        share: share(amount),
    }
}

#[test]
fn caixinha_ligada_fica_com_a_parte_sem_aporte_nem_rendimento_mv2() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(500)), NOW)
        .unwrap();
    b.take_events();
    b.apply_group_move(&group_id(), &moved_share(2, dec!(800)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount().amount(), dec!(800));
    assert_eq!(b.contributed_in(december()).amount(), dec!(0));
    assert_eq!(b.snapshot().yields_this_month.amount(), dec!(0));
    assert_eq!(
        b.monthly_contribution().amount(),
        dec!(57.15),
        "(1200-800)/7, para cima"
    );
    assert!(
        b.take_events()
            .iter()
            .any(|e| matches!(e, GoalsEvent::SavingsBoxUpdated { .. }))
    );
    // O mesmo evento de novo, ou uma versão já vista, não muda nada.
    let before = b.snapshot();
    b.apply_group_move(&group_id(), &moved_share(2, dec!(800)), NOW)
        .unwrap();
    b.apply_group_share(&group_id(), 2, &share(dec!(1)), NOW)
        .unwrap();
    assert_eq!(b.snapshot(), before);
}

#[test]
fn caixinha_sem_grupo_passa_a_seguir_o_grupo_mv2() {
    let mut b = trip_box();
    b.apply_group_move(&group_id(), &moved_share(4, dec!(300)), NOW)
        .unwrap();
    assert_eq!(b.group(), Some(&group_id()));
    assert_eq!(b.saved_amount().amount(), dec!(300));
    assert_eq!(b.contributed_in(december()).amount(), dec!(0));
}

#[test]
fn caixinha_encerrada_ou_de_outro_grupo_recusa_mover_mv2() {
    let mut b = trip_box();
    b.apply_group_share(&other(), 1, &share(dec!(10)), NOW)
        .unwrap();
    assert_eq!(
        b.apply_group_move(&group_id(), &moved_share(1, dec!(5)), NOW)
            .err(),
        Some(GoalsError::OtherGroup)
    );
    let mut closed = trip_box();
    closed.close(NOW).unwrap();
    assert_eq!(
        closed
            .apply_group_move(&group_id(), &moved_share(1, dec!(5)), NOW)
            .err(),
        Some(GoalsError::Closed)
    );
}

#[test]
fn mover_atrasado_nao_desfaz_uma_parte_mais_nova_mv2() {
    let mut b = trip_box();
    b.apply_group_move(&group_id(), &moved_share(2, dec!(800)), NOW)
        .unwrap();
    b.apply_group_share(&group_id(), 3, &share(dec!(850)), NOW)
        .unwrap();
    b.apply_group_move(&group_id(), &moved_share(2, dec!(800)), NOW)
        .unwrap();
    assert_eq!(b.saved_amount().amount(), dec!(850));
}

// ---- CO1: a parte do banco que completa a meta zera o aporte ----

#[test]
fn parte_nova_que_chega_a_meta_zera_o_aporte_cc1() {
    let mut b = trip_box();
    b.apply_group_share(&group_id(), 1, &share(dec!(1190)), NOW)
        .unwrap();
    assert!(b.monthly_contribution().is_positive());
    b.take_events();
    b.apply_group_share(&group_id(), 2, &share(dec!(1200)), NOW)
        .unwrap();
    assert_eq!(b.monthly_contribution().amount(), dec!(0));
    assert!(matches!(
        b.take_events().last(),
        Some(GoalsEvent::MonthlyContributionRecalculated { monthly_contribution, .. })
            if monthly_contribution.amount() == dec!(0)
    ));
}

#[test]
fn aplicacao_atribuida_so_zera_o_aporte_se_a_parte_final_chega_a_meta_cc1() {
    // A aplicação sozinha passaria da meta; é a parte do banco que decide.
    for (part, owed) in [(dec!(1199), true), (dec!(1200), false)] {
        let mut b = trip_box();
        b.apply_group_share(&group_id(), 1, &share(dec!(1100)), NOW)
            .unwrap();
        b.apply_group_share(&group_id(), 2, &share(dec!(1195)), NOW)
            .unwrap();
        let application = GroupMovement {
            number: 1,
            kind: GroupMovementKind::Application,
            amount: brl(dec!(6)),
            date: TODAY,
        };
        let assigned = AssignedShare {
            version: 3,
            share: share(part),
        };
        b.record_group_movement(&group_id(), &application, &assigned, NOW)
            .unwrap();
        assert_eq!(b.monthly_contribution().is_positive(), owed, "{part}");
    }
}

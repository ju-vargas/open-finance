//! Concorrência otimista e unicidade com duas chamadas simultâneas (AGENTS.md, E1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Barrier;
use std::thread;

use common::*;
use goals::in_memory::{
    InMemoryFixedBillRepository, InMemoryGoalsStore, InMemorySavingsBoxRepository,
};
use goals::{
    FixedBillRepository, GoalsError, GoalsEvent, MatchKind, RepositoryError, SavingsBoxRepository,
};
use rust_decimal_macros::dec;
use time::macros::date;

/// Lê, aplica e grava; num conflito de versão, relê e refaz (até 5 vezes).
fn retry<R>(mut attempt: impl FnMut() -> Result<R, RepositoryError>) -> Result<R, RepositoryError> {
    for _ in 0..5 {
        match attempt() {
            Err(RepositoryError::Conflict) => {}
            other => return other,
        }
    }
    Err(RepositoryError::Conflict)
}

#[test]
fn adding_twice_is_refused_and_saving_needs_the_read_version() {
    let repo = InMemorySavingsBoxRepository::default();
    repo.add(&mut trip_box()).unwrap();
    assert_eq!(
        repo.add(&mut trip_box()),
        Err(RepositoryError::AlreadyExists)
    );

    let mut first = repo.by_id(&box_id("viagem")).unwrap().unwrap();
    let mut stale = first.clone();
    first.record_yield(brl(dec!(1)), TODAY, NOW).unwrap();
    repo.save(&mut first).unwrap();
    stale.record_yield(brl(dec!(2)), TODAY, NOW).unwrap();
    assert_eq!(repo.save(&mut stale), Err(RepositoryError::Conflict));
    assert_eq!(
        repo.by_id(&box_id("viagem"))
            .unwrap()
            .unwrap()
            .saved_amount(),
        brl(dec!(1))
    );
}

#[test]
fn saving_puts_the_events_in_the_outbox_once() {
    let repo = InMemorySavingsBoxRepository::default();
    repo.add(&mut trip_box()).unwrap();
    let mut b = repo.by_id(&box_id("viagem")).unwrap().unwrap();
    b.record_yield(brl(dec!(1)), TODAY, NOW).unwrap();
    repo.save(&mut b).unwrap();
    repo.save(&mut b).unwrap();
    let outbox = repo.outbox().unwrap();
    assert_eq!(outbox.len(), 2);
    assert!(matches!(outbox[0], GoalsEvent::SavingsBoxCreated { .. }));
    assert!(matches!(
        outbox[1],
        GoalsEvent::SavingsBoxBalanceUpdated { .. }
    ));
}

#[test]
fn all_lists_every_box() {
    let repo = InMemorySavingsBoxRepository::default();
    repo.add(&mut trip_box()).unwrap();
    let mut other = goals::SavingsBox::create(
        box_id("reserva"),
        details(dec!(500), date!(2027 - 03 - 31)),
        brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    repo.add(&mut other).unwrap();
    let ids: Vec<_> = repo.all().unwrap().iter().map(|b| b.id().clone()).collect();
    assert_eq!(ids, vec![box_id("reserva"), box_id("viagem")]);
}

// ---- Um aporte por transactionId (E1) ----

#[test]
fn the_same_contribution_delivered_twice_at_once_counts_once() {
    let repo = InMemorySavingsBoxRepository::default();
    repo.add(&mut trip_box()).unwrap();
    let barrier = Barrier::new(2);
    thread::scope(|s| {
        for _ in 0..2 {
            let (repo, barrier) = (&repo, &barrier);
            s.spawn(move || {
                barrier.wait();
                retry(|| {
                    let mut b = repo
                        .by_id(&box_id("viagem"))?
                        .ok_or(RepositoryError::NotFound)?;
                    b.record_contribution(
                        tx("t1"),
                        date!(2026 - 12 - 10),
                        brl(dec!(50)),
                        MatchKind::Keyword,
                        NOW,
                    )
                    .map_err(|_| RepositoryError::Unavailable)?;
                    repo.save(&mut b)
                })
                .unwrap();
            });
        }
    });
    let b = repo.by_id(&box_id("viagem")).unwrap().unwrap();
    assert_eq!(b.saved_amount(), brl(dec!(50)));
    let recorded = repo
        .outbox()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, GoalsEvent::ContributionRecorded { .. }))
        .count();
    assert_eq!(recorded, 1);
}

// ---- Uma ligação por item e por mês (G4, E1) ----

#[test]
fn two_different_payments_at_once_link_only_one() {
    let repo = InMemoryFixedBillRepository::default();
    repo.add(&mut rent()).unwrap();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["t1", "t2"]
            .into_iter()
            .map(|t| {
                let (repo, barrier) = (&repo, &barrier);
                s.spawn(move || {
                    barrier.wait();
                    let mut outcome = Ok(());
                    let saved = retry(|| {
                        let mut b = repo
                            .by_id(&bill_id("aluguel"))?
                            .ok_or(RepositoryError::NotFound)?;
                        outcome = b.mark_paid(december(), tx(t), NOW);
                        if outcome.is_err() {
                            return Ok(());
                        }
                        repo.save(&mut b)
                    });
                    saved.unwrap();
                    outcome
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(GoalsError::AlreadyPaidThisMonth))
            .count(),
        1
    );
    let paid = repo
        .outbox()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, GoalsEvent::FixedBillPaid { .. }))
        .count();
    assert_eq!(paid, 1);
}

#[test]
fn two_amount_links_to_a_box_at_once_link_only_one() {
    let repo = InMemorySavingsBoxRepository::default();
    repo.add(&mut trip_box()).unwrap();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["t1", "t2"]
            .into_iter()
            .map(|t| {
                let (repo, barrier) = (&repo, &barrier);
                s.spawn(move || {
                    barrier.wait();
                    let mut outcome = Ok(());
                    retry(|| {
                        let mut b = repo
                            .by_id(&box_id("viagem"))?
                            .ok_or(RepositoryError::NotFound)?;
                        outcome = b.record_contribution(
                            tx(t),
                            date!(2026 - 12 - 10),
                            brl(dec!(171.43)),
                            MatchKind::AmountAndDate,
                            NOW,
                        );
                        if outcome.is_err() {
                            return Ok(());
                        }
                        repo.save(&mut b)
                    })
                    .unwrap();
                    outcome
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        repo.by_id(&box_id("viagem"))
            .unwrap()
            .unwrap()
            .saved_amount(),
        brl(dec!(171.43))
    );
}

#[test]
fn fixed_bill_repository_refuses_duplicates_and_stale_versions() {
    let repo = InMemoryFixedBillRepository::default();
    repo.add(&mut rent()).unwrap();
    assert_eq!(repo.add(&mut rent()), Err(RepositoryError::AlreadyExists));
    let mut a = repo.by_id(&bill_id("aluguel")).unwrap().unwrap();
    let mut b = a.clone();
    a.mark_paid(december(), tx("t1"), NOW).unwrap();
    repo.save(&mut a).unwrap();
    b.mark_paid(january(), tx("t2"), NOW).unwrap();
    assert_eq!(repo.save(&mut b), Err(RepositoryError::Conflict));
    assert_eq!(repo.all().unwrap().len(), 1);
    assert_eq!(
        repo.by_id(&bill_id("nada")).unwrap().map(|b| b.version()),
        None
    );
}

#[test]
fn the_goals_store_keeps_one_outbox_in_write_order() {
    let store = InMemoryGoalsStore::default();
    SavingsBoxRepository::add(&store, &mut trip_box()).unwrap();
    FixedBillRepository::add(&store, &mut rent()).unwrap();
    let mut b = SavingsBoxRepository::by_id(&store, &box_id("viagem"))
        .unwrap()
        .unwrap();
    b.close(NOW).unwrap();
    SavingsBoxRepository::save(&store, &mut b).unwrap();
    assert_eq!(
        FixedBillRepository::add(&store, &mut rent()),
        Err(RepositoryError::AlreadyExists)
    );
    let kinds: Vec<&str> = store
        .outbox()
        .unwrap()
        .iter()
        .map(|e| match e {
            GoalsEvent::SavingsBoxCreated { .. } => "created",
            GoalsEvent::FixedBillRegistered { .. } => "registered",
            GoalsEvent::SavingsBoxClosed { .. } => "closed",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["created", "registered", "closed"]);
    assert_eq!(SavingsBoxRepository::all(&store).unwrap().len(), 1);
    assert_eq!(FixedBillRepository::all(&store).unwrap().len(), 1);
}

// ---------- grupo do banco (CX7) ----------

fn bank_group() -> goals::SavingsGroup {
    goals::SavingsGroup::create(
        goals::SavingsGroup::id_for("CDB").unwrap(),
        &[goals::PositionReading {
            position_id: "p1",
            asset_name: "CDB",
            value: brl(dec!(100)),
            applied: brl(dec!(100)),
        }],
        &[],
        NOW,
    )
    .unwrap()
}

#[test]
fn duas_criacoes_simultaneas_do_mesmo_grupo_gravam_uma_so_cx7() {
    use goals::SavingsGroupRepository;
    let store = InMemoryGoalsStore::default();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(|| {
                    let mut g = bank_group();
                    barrier.wait();
                    SavingsGroupRepository::add(&store, &mut g)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::AlreadyExists)));
}

#[test]
fn duas_atribuicoes_simultaneas_do_mesmo_movimento_ligam_uma_so_caixinha_cx7() {
    use goals::{Holder, SavingsGroupRepository};
    let store = InMemoryGoalsStore::default();
    let mut g = bank_group();
    g.observe(
        &goals::PositionReading {
            position_id: "p2",
            asset_name: "CDB",
            value: brl(dec!(50)),
            applied: brl(dec!(50)),
        },
        TODAY,
        NOW,
    )
    .unwrap();
    SavingsGroupRepository::add(&store, &mut g).unwrap();
    let id = g.id().clone();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|target| {
                let (store, id, barrier) = (&store, &id, &barrier);
                s.spawn(move || {
                    let mut read = SavingsGroupRepository::by_id(store, id).unwrap().unwrap();
                    barrier.wait();
                    retry(|| {
                        let mut g = if read.version() == 0 {
                            SavingsGroupRepository::by_id(store, id)?.unwrap()
                        } else {
                            std::mem::replace(&mut read, bank_group())
                        };
                        match g.assign(1, Holder::Box(box_id(target)), NOW) {
                            Ok(()) => SavingsGroupRepository::save(store, &mut g).map(|()| true),
                            Err(_) => Ok(false),
                        }
                    })
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|ok| **ok).count(), 1);
    let saved = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    assert!(saved.pending().is_empty());
    assert_eq!(saved.shares().len(), 1);
}

#[test]
fn dois_grupos_ligando_a_mesma_caixinha_ao_mesmo_tempo_ligam_um_so_cx8() {
    let store = InMemoryGoalsStore::default();
    SavingsBoxRepository::add(&store, &mut trip_box()).unwrap();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["CDB", "LCI"]
            .into_iter()
            .map(|name| {
                let (store, barrier) = (&store, &barrier);
                s.spawn(move || {
                    let group = goals::SavingsGroup::id_for(name).unwrap();
                    let share = goals::BoxShare {
                        savings_box_id: box_id("viagem"),
                        amount: brl(dec!(10)),
                    };
                    barrier.wait();
                    retry(|| {
                        let mut b = SavingsBoxRepository::by_id(store, &box_id("viagem"))?.unwrap();
                        match b.apply_group_share(&group, 1, &share, NOW) {
                            Ok(()) => SavingsBoxRepository::save(store, &mut b).map(|()| Ok(())),
                            Err(e) => Ok(Err(e)),
                        }
                    })
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(GoalsError::OtherGroup)));
}

#[test]
fn dois_resgates_que_juntos_passam_da_parte_atribuem_um_so_cx7() {
    use goals::{Holder, PositionReading, SavingsGroupRepository};
    let store = InMemoryGoalsStore::default();
    let reading = |id, value| PositionReading {
        position_id: id,
        asset_name: "CDB",
        value: brl(value),
        applied: brl(dec!(60)),
    };
    let mut g = goals::SavingsGroup::create(
        goals::SavingsGroup::id_for("CDB").unwrap(),
        &[reading("p1", dec!(60)), reading("p2", dec!(60))],
        &[(box_id("a"), brl(dec!(100)))],
        NOW,
    )
    .unwrap();
    g.observe(&reading("p1", dec!(0)), TODAY, NOW).unwrap();
    g.observe(&reading("p2", dec!(0)), TODAY, NOW).unwrap();
    SavingsGroupRepository::add(&store, &mut g).unwrap();
    let id = g.id().clone();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = [1, 2]
            .into_iter()
            .map(|number| {
                let (store, id, barrier) = (&store, &id, &barrier);
                s.spawn(move || {
                    barrier.wait();
                    retry(|| {
                        let mut g = SavingsGroupRepository::by_id(store, id)?.unwrap();
                        match g.assign(number, Holder::Box(box_id("a")), NOW) {
                            Ok(()) => SavingsGroupRepository::save(store, &mut g).map(|()| Ok(())),
                            Err(e) => Ok(Err(e)),
                        }
                    })
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(GoalsError::ShareTooSmall)));
    let saved = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    assert_eq!(saved.shares()[0].amount.amount(), dec!(40));
}

// ---------- desligar do banco (UG3) ----------

#[test]
fn duas_ligacoes_simultaneas_de_um_grupo_desligado_gravam_uma_so_ug3() {
    use goals::SavingsGroupRepository;
    let store = InMemoryGoalsStore::default();
    let mut g = bank_group();
    g.remove(NOW).unwrap();
    SavingsGroupRepository::add(&store, &mut g).unwrap();
    let id = g.id().clone();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|target| {
                let (store, id, barrier) = (&store, &id, &barrier);
                s.spawn(move || {
                    let mut g = SavingsGroupRepository::by_id(store, id).unwrap().unwrap();
                    barrier.wait();
                    g.relink(
                        &[goals::PositionReading {
                            position_id: "p1",
                            asset_name: "CDB",
                            value: brl(dec!(100)),
                            applied: brl(dec!(100)),
                        }],
                        &[(box_id(target), brl(dec!(10)))],
                        NOW,
                    )
                    .unwrap();
                    SavingsGroupRepository::save(store, &mut g)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(RepositoryError::Conflict)));
    let saved = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    assert_eq!(saved.shares().len(), 1);
}

// ---------- mover entre o fora e uma caixinha (MV1) ----------

#[test]
fn duas_movimentacoes_simultaneas_que_passam_do_fora_gravam_uma_so_mv1() {
    use goals::{Holder, SavingsGroupRepository};
    let store = InMemoryGoalsStore::default();
    // O "fora" tem os 100 do grupo inteiro.
    SavingsGroupRepository::add(&store, &mut bank_group()).unwrap();
    let id = bank_group().id().clone();
    let barrier = Barrier::new(2);
    let results: Vec<_> = thread::scope(|s| {
        let handles: Vec<_> = ["a", "b"]
            .into_iter()
            .map(|target| {
                let (store, id, barrier) = (&store, &id, &barrier);
                s.spawn(move || {
                    barrier.wait();
                    retry(|| {
                        let mut g = SavingsGroupRepository::by_id(store, id)?.unwrap();
                        match g.move_share(
                            &Holder::Outside,
                            &Holder::Box(box_id(target)),
                            brl(dec!(60)),
                            NOW,
                        ) {
                            Ok(()) => SavingsGroupRepository::save(store, &mut g).map(|()| Ok(())),
                            Err(e) => Ok(Err(e)),
                        }
                    })
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(results.contains(&Err(GoalsError::ShareTooSmall)));
    let saved = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    assert_eq!(saved.outside().amount(), dec!(40));
}

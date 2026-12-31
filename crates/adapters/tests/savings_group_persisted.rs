//! Os grupos do banco no banco local (CX10): reabertura, concorrência
//! otimista, unicidade, eventos na outbox e a migração do formato 7.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use goals::{
    Holder, PositionReading, RepositoryError, SavingsBoxId, SavingsGroup, SavingsGroupRepository,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn money(amount: Decimal) -> goals::Money {
    goals::Money::new(amount, "BRL").unwrap()
}

fn group() -> SavingsGroup {
    let reading = |id, value| PositionReading {
        position_id: id,
        asset_name: "CDB BANCO X",
        value: money(value),
        applied: money(value),
    };
    let mut g = SavingsGroup::create(
        SavingsGroup::id_for("CDB BANCO X").unwrap(),
        &[reading("p1", dec!(1000))],
        &[(SavingsBoxId::new("reserva").unwrap(), money(dec!(300)))],
        NOW,
    )
    .unwrap();
    g.observe(&reading("p2", dec!(200)), TODAY, NOW).unwrap();
    g
}

fn goals_events(path: &std::path::Path) -> i64 {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn.query_row(
        "SELECT COUNT(*) FROM outbox WHERE context = 'goals'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn o_grupo_volta_igual_depois_de_reabrir_e_os_eventos_vao_para_a_fila_cx10() {
    let (_dir, path) = temp_db();
    let mut g = group();
    let expected = g.snapshot();
    {
        let store = open(&path);
        SavingsGroupRepository::add(&store, &mut g).unwrap();
    }
    assert_eq!(goals_events(&path), 3, "criado, partes e movimento");
    let store = open(&path);
    let back = SavingsGroupRepository::by_id(&store, g.id())
        .unwrap()
        .unwrap();
    assert_eq!(back.snapshot(), expected);
    assert_eq!(back.version(), 1);
    assert_eq!(SavingsGroupRepository::all(&store).unwrap().len(), 1);
}

#[test]
fn o_mesmo_grupo_duas_vezes_e_recusado_e_gravar_exige_a_versao_lida_cx10() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    SavingsGroupRepository::add(&store, &mut group()).unwrap();
    assert_eq!(
        SavingsGroupRepository::add(&store, &mut group()),
        Err(RepositoryError::AlreadyExists)
    );
    let id = group().id().clone();
    let mut first = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    let mut stale = first.clone();
    first.assign(1, Holder::Outside, NOW).unwrap();
    SavingsGroupRepository::save(&store, &mut first).unwrap();
    stale
        .assign(1, Holder::Box(SavingsBoxId::new("reserva").unwrap()), NOW)
        .unwrap();
    assert_eq!(
        SavingsGroupRepository::save(&store, &mut stale),
        Err(RepositoryError::Conflict)
    );
    let saved = SavingsGroupRepository::by_id(&store, &id).unwrap().unwrap();
    assert_eq!(saved.outside().amount(), dec!(900));
}

#[test]
fn duas_criacoes_simultaneas_gravam_uma_so_cx10() {
    let (_dir, path) = temp_db();
    let store = open(&path);
    let barrier = std::sync::Barrier::new(2);
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..2)
            .map(|_| {
                s.spawn(|| {
                    let mut g = group();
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
fn um_banco_no_formato_7_ganha_a_tabela_dos_grupos_cx10() {
    let (_dir, path) = temp_db();
    drop(open(&path));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
            .unwrap();
        conn.execute_batch(
            "DROP TABLE savings_groups; DROP TABLE wealth; DROP TABLE retirement_plans; DROP TABLE analysis_requests; DROP TABLE category_rules; DROP TABLE conversations; DROP TABLE bill_ceilings; PRAGMA user_version = 7;",
        )
        .unwrap();
    }
    let store = open(&path);
    SavingsGroupRepository::add(&store, &mut group()).unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

/// Se este teste falhar, o formato mudou: as linhas que já estão nos bancos
/// deixariam de ser lidas. Aumente SCHEMA_VERSION e escreva a migração.
#[test]
fn formato_da_linha_do_grupo_cx10() {
    let json = serde_json::to_string(&group().snapshot()).unwrap();
    assert_eq!(
        json,
        "{\"id\":\"CDB BANCO X\",\"positions\":{\"p1\":{\"value\":{\"amount\":\"1000\",\"currency\":\"BRL\"},\"applied\":{\"amount\":\"1000\",\"currency\":\"BRL\"}},\"p2\":{\"value\":{\"amount\":\"200\",\"currency\":\"BRL\"},\"applied\":{\"amount\":\"200\",\"currency\":\"BRL\"}}},\"shares\":{\"reserva\":{\"amount\":\"300\",\"currency\":\"BRL\"}},\"outside\":{\"amount\":\"700\",\"currency\":\"BRL\"},\"pending\":[{\"number\":1,\"kind\":\"Application\",\"amount\":{\"amount\":\"200\",\"currency\":\"BRL\"},\"date\":\"2026-12-17\"}],\"assigned\":[],\"next_number\":2,\"shares_version\":1}",
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
}

// ---- O caminho inteiro no banco local, reaberto ----

struct FixedClock;

impl app::Clock for FixedClock {
    fn today(&self) -> time::Date {
        TODAY
    }
    fn now(&self) -> time::OffsetDateTime {
        NOW
    }
}

struct Bank(Vec<(&'static str, Decimal)>);

impl ingestion::OpenFinanceSource for Bank {
    fn fetch(&self) -> Result<ingestion::SourceSnapshot, ingestion::SourceError> {
        Ok(ingestion::SourceSnapshot {
            updated_at: None,
            former_dates: std::collections::BTreeMap::new(),
            accounts: vec![],
            cards: vec![],
            transactions: vec![],
            positions: Some(
                self.0
                    .iter()
                    .map(|(id, value)| ingestion::SourcePosition {
                        id: (*id).into(),
                        asset_name: "CDB BANCO X".into(),
                        ticker: None,
                        quantity: dec!(1),
                        value: *value,
                        applied: Some(*value),
                        asset_class: None,
                        currency: "BRL".into(),
                    })
                    .collect(),
            ),
        })
    }
}

fn app_on(store: std::sync::Arc<adapters::SqliteStore>) -> app::App<FixedClock> {
    app::App::with_storage(
        store,
        std::sync::Arc::new(FakeKeychain::default()),
        FixedClock,
    )
}

#[test]
fn criar_aplicar_e_atribuir_sobrevivem_a_reabertura_cx10() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(std::sync::Arc::new(open(&path)));
        app.sync_open_finance(&Bank(vec![("p1", dec!(1000))]))
            .unwrap();
        app.create_savings_box(
            "reserva",
            app::SavingsBoxInput {
                name: "Reserva",
                goal: dec!(5000),
                deadline: time::macros::date!(2027 - 06 - 30),
                contribution_day: None,
                match_keyword: None,
            },
            dec!(0),
        )
        .unwrap();
        app.create_savings_group(
            "CDB BANCO X",
            &[app::GroupSplit {
                savings_box_id: "reserva",
                amount: dec!(300),
            }],
        )
        .unwrap();
        app.sync_open_finance(&Bank(vec![("p1", dec!(1000)), ("p2", dec!(200))]))
            .unwrap();
    }
    let app = app_on(std::sync::Arc::new(open(&path)));
    let number = app.savings_groups().unwrap()[0].pending[0].number;
    app.assign_group_movement("CDB BANCO X", number, Some("reserva"))
        .unwrap();
    drop(app);
    let app = app_on(std::sync::Arc::new(open(&path)));
    let boxes = app.savings_boxes().unwrap();
    assert_eq!(boxes[0].saved, "500.00");
    assert_eq!(boxes[0].contributed_this_month, "200.00");
    let g = &app.savings_groups().unwrap()[0];
    assert!(g.pending.is_empty());
    assert_eq!(g.shares[0].amount, "500.00");
    assert!(app.refusals().is_empty());
}

// ---- Desligar do banco (UG1 a UG4) ----

#[test]
fn formato_da_linha_e_do_evento_do_grupo_desligado_ug4() {
    let mut g = group();
    g.take_events();
    g.remove(NOW).unwrap();
    assert_eq!(
        serde_json::to_string(&g.snapshot()).unwrap(),
        "{\"id\":\"CDB BANCO X\",\"positions\":{},\"shares\":{},\"outside\":{\"amount\":\"0\",\"currency\":\"BRL\"},\"pending\":[],\"assigned\":[],\"next_number\":2,\"shares_version\":1,\"removed\":true}",
        "o formato mudou: aumente SCHEMA_VERSION e escreva a migração das linhas"
    );
    let events = g.take_events();
    assert_eq!(
        serde_json::to_string(&events[0]).unwrap(),
        "{\"SavingsGroupRemoved\":{\"savings_group_id\":\"CDB BANCO X\",\"occurred_on\":\"2026-12-17 13:00:00.0 +00:00:00\",\"savings_box_ids\":[\"reserva\"]}}",
        "o formato do evento mudou"
    );
}

#[test]
fn desligar_e_ligar_de_novo_sobrevivem_a_reabertura_ug1_ug3() {
    let (_dir, path) = temp_db();
    {
        let app = app_on(std::sync::Arc::new(open(&path)));
        app.sync_open_finance(&Bank(vec![("p1", dec!(1000))]))
            .unwrap();
        app.create_savings_box(
            "reserva",
            app::SavingsBoxInput {
                name: "Reserva",
                goal: dec!(5000),
                deadline: time::macros::date!(2027 - 06 - 30),
                contribution_day: None,
                match_keyword: None,
            },
            dec!(0),
        )
        .unwrap();
        let split = [app::GroupSplit {
            savings_box_id: "reserva",
            amount: dec!(300),
        }];
        app.create_savings_group("CDB BANCO X", &split).unwrap();
        app.remove_savings_group("CDB BANCO X").unwrap();
    }
    let app = app_on(std::sync::Arc::new(open(&path)));
    assert!(app.savings_groups().unwrap().is_empty());
    let boxes = app.savings_boxes().unwrap();
    assert_eq!(boxes[0].bank_group, None);
    assert_eq!(boxes[0].saved, "300.00");
    assert_eq!(app.bank_group_options().unwrap().len(), 1);
    app.create_savings_group(
        "CDB BANCO X",
        &[app::GroupSplit {
            savings_box_id: "reserva",
            amount: dec!(400),
        }],
    )
    .unwrap();
    drop(app);
    let app = app_on(std::sync::Arc::new(open(&path)));
    let g = &app.savings_groups().unwrap()[0];
    assert_eq!(g.shares[0].amount, "400.00");
    assert_eq!(app.savings_boxes().unwrap()[0].saved, "400.00");
    assert!(app.refusals().is_empty());
}

// ---- Mover entre o fora e uma caixinha (MV5) ----

#[test]
fn formato_do_evento_de_mover_mv5() {
    let mut g = group();
    g.take_events();
    g.move_share(
        &Holder::Outside,
        &Holder::Box(SavingsBoxId::new("futuro").unwrap()),
        money(dec!(150)),
        NOW,
    )
    .unwrap();
    let events = g.take_events();
    assert_eq!(
        serde_json::to_string(&events[0]).unwrap(),
        "{\"GroupShareMoved\":{\"savings_group_id\":\"CDB BANCO X\",\"occurred_on\":\"2026-12-17 13:00:00.0 +00:00:00\",\"from\":\"Outside\",\"to\":{\"Box\":\"futuro\"},\"amount\":{\"amount\":\"150\",\"currency\":\"BRL\"},\"assigned\":{\"version\":2,\"share\":{\"savings_box_id\":\"futuro\",\"amount\":{\"amount\":\"150\",\"currency\":\"BRL\"}}}}}",
        "o formato do evento mudou"
    );
}

#[test]
fn mover_sobrevive_a_reabertura_mv1() {
    let (_dir, path) = temp_db();
    let input = |name| app::SavingsBoxInput {
        name,
        goal: dec!(5000),
        deadline: time::macros::date!(2027 - 06 - 30),
        contribution_day: None,
        match_keyword: None,
    };
    {
        let app = app_on(std::sync::Arc::new(open(&path)));
        app.sync_open_finance(&Bank(vec![("p1", dec!(1000))]))
            .unwrap();
        app.create_savings_box("reserva", input("Reserva"), dec!(0))
            .unwrap();
        app.create_savings_box("futuro", input("Futuro"), dec!(0))
            .unwrap();
        app.create_savings_group(
            "CDB BANCO X",
            &[app::GroupSplit {
                savings_box_id: "reserva",
                amount: dec!(300),
            }],
        )
        .unwrap();
        app.move_group_share(
            "CDB BANCO X",
            "futuro",
            dec!(600),
            app::ShareDirection::ToBox,
        )
        .unwrap();
    }
    let app = app_on(std::sync::Arc::new(open(&path)));
    let g = &app.savings_groups().unwrap()[0];
    assert_eq!(g.outside, "100.00");
    let boxes = app.savings_boxes().unwrap();
    let futuro = boxes.iter().find(|b| b.id == "futuro").unwrap();
    assert_eq!(futuro.saved, "600.00");
    assert_eq!(futuro.bank_group.as_deref(), Some("CDB BANCO X"));
    assert_eq!(futuro.contributed_this_month, "0.00");
    assert!(app.refusals().is_empty());
}

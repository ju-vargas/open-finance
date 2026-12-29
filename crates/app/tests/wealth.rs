//! O Wealth ligado ao Ingestion (WL2–WL7): a reação ao
//! InvestmentPositionUpdated, a criação a partir das posições que já existem
//! e a consulta do patrimônio.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::Mutex;

use app::{
    App, Consumer, DeliveryError, DeliveryStore, Dispatcher, InMemoryDeliveryStore,
    InMemoryGoalsSettings, InMemoryTieStore, Refusal, RefusalReason, Targets,
};
use common::*;
use daily_limit::in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository};
use goals::in_memory::InMemoryGoalsStore;
use ingestion::in_memory::InMemoryIngestionStore;
use ingestion::{
    IngestionEvent, InvestmentPosition, InvestmentPositionId, InvestmentPositionRepository,
    SourcePosition,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Duration, OffsetDateTime};
use wealth::in_memory::InMemoryWealthRepository;
use wealth::{WealthError, WealthEvent, WealthId, WealthRepository};

// ---------- pela fachada ----------

fn src_position(id: &str, name: &str, value: Decimal) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: name.into(),
        ticker: None,
        quantity: dec!(1),
        value,
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    }
}

fn with_positions(positions: Vec<SourcePosition>) -> ingestion::SourceSnapshot {
    let mut s = snapshot(vec![src_account("c", dec!(1000))], vec![]);
    s.positions = Some(positions);
    s
}

#[test]
fn a_new_app_has_a_zero_wealth() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let view = app.wealth().unwrap();
    assert_eq!(view.total, "0.00");
    assert!(view.positions.is_empty());
}

#[test]
fn the_wealth_is_the_sum_of_the_synced_positions_largest_first() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_positions(vec![
        src_position("p1", "CDB Banco", dec!(1000.10)),
        src_position("p2", "Tesouro IPCA", dec!(2500)),
        src_position("p3", "acoes", dec!(1000.10)),
    ]));
    app.sync_open_finance(&source).unwrap();
    let view = app.wealth().unwrap();
    assert_eq!(view.total, "4500.20");
    let names: Vec<_> = view
        .positions
        .iter()
        .map(|p| (p.asset_name.as_str(), p.value.as_str()))
        .collect();
    // Do maior valor para o menor; empate pelo nome, sem diferenciar maiúsculas.
    assert_eq!(
        names,
        [
            ("Tesouro IPCA", "2500.00"),
            ("acoes", "1000.10"),
            ("CDB Banco", "1000.10"),
        ]
    );
    assert!(app.refusals().is_empty());
}

#[test]
fn a_change_and_a_sale_reach_the_wealth() {
    let clock = ManualClock::at(TODAY);
    let app = App::in_memory(clock);
    let source = FakeSource::new(with_positions(vec![
        src_position("p1", "CDB", dec!(100)),
        src_position("p2", "PETR4", dec!(50)),
    ]));
    app.sync_open_finance(&source).unwrap();
    assert_eq!(app.wealth().unwrap().total, "150.00");

    source.set(with_positions(vec![
        src_position("p1", "CDB", dec!(130)),
        src_position("p2", "PETR4", dec!(0)),
    ]));
    app.sync_open_finance(&source).unwrap();
    let view = app.wealth().unwrap();
    assert_eq!(view.total, "130.00");
    assert_eq!(view.positions.len(), 1);
    assert_eq!(view.positions[0].asset_name, "CDB");
}

#[test]
fn a_position_missing_for_three_days_leaves_the_wealth() {
    let clock = ManualClock::at(TODAY);
    let app = App::in_memory(clock);
    let source = FakeSource::new(with_positions(vec![
        src_position("p1", "CDB", dec!(100)),
        src_position("p2", "LCI", dec!(40)),
    ]));
    app.sync_open_finance(&source).unwrap();
    source.set(with_positions(vec![src_position("p1", "CDB", dec!(100))]));
    for day in 1..=3 {
        app.clock().move_to(TODAY + Duration::days(day));
        app.sync_open_finance(&source).unwrap();
        let expected = if day < 3 { "140.00" } else { "100.00" };
        assert_eq!(app.wealth().unwrap().total, expected, "dia {day}");
    }
}

// ---------- pelo despachante ----------

struct World {
    dls: InMemoryDailyLimitRepository,
    cats: InMemorySpendingCategoryRepository,
    goals: InMemoryGoalsStore,
    ties: InMemoryTieStore,
    settings: InMemoryGoalsSettings,
    ingestion: InMemoryIngestionStore,
    avatars: avatar::in_memory::InMemoryAvatarRepository,
}

impl World {
    fn new() -> Self {
        Self {
            dls: InMemoryDailyLimitRepository::default(),
            cats: InMemorySpendingCategoryRepository::default(),
            goals: InMemoryGoalsStore::default(),
            ties: InMemoryTieStore::default(),
            settings: InMemoryGoalsSettings::default(),
            ingestion: InMemoryIngestionStore::default(),
            avatars: avatar::in_memory::InMemoryAvatarRepository::default(),
        }
    }

    fn targets<'a>(
        &'a self,
        positions: &'a dyn InvestmentPositionRepository,
        wealth: &'a dyn WealthRepository,
    ) -> Targets<'a> {
        Targets {
            daily_limits: &self.dls,
            daily_limit_log: &self.dls,
            categories: &self.cats,
            goals: &self.goals,
            ties: &self.ties,
            settings: &self.settings,
            transactions: &self.ingestion,
            avatars: &self.avatars,
            positions,
            wealth,
        }
    }

    /// Uma posição que o Ingestion já tem, sem passar pela fila de teste.
    fn existing_position(&self, id: &str, value: Decimal) {
        let mut p = InvestmentPosition::fetched(
            InvestmentPositionId::new(id).unwrap(),
            &format!("Ativo {id}"),
            "",
            dec!(1),
            ing_brl(value),
            NOW,
        )
        .unwrap();
        InvestmentPositionRepository::add(&self.ingestion, &mut p).unwrap();
    }
}

fn position_updated(id: &str, value: Decimal, at: OffsetDateTime) -> IngestionEvent {
    position_in(id, value, "BRL", at)
}

fn position_in(id: &str, value: Decimal, currency: &str, at: OffsetDateTime) -> IngestionEvent {
    IngestionEvent::InvestmentPositionUpdated {
        investment_position_id: InvestmentPositionId::new(id).unwrap(),
        occurred_on: at,
        asset_name: format!("Ativo {id}"),
        ticker: String::new(),
        value: ingestion::Money::new(value, currency).unwrap(),
        applied: None,
        asset_class: None,
    }
}

fn total(repo: &dyn WealthRepository) -> Decimal {
    repo.by_id(&WealthId::single())
        .unwrap()
        .unwrap()
        .total()
        .amount()
}

#[test]
fn the_wealth_is_created_from_the_positions_that_already_exist() {
    let world = World::new();
    world.existing_position("a", dec!(100));
    world.existing_position("b", dec!(0));
    world.existing_position("c", dec!(25.5));
    let wealth = InMemoryWealthRepository::default();
    let d = Dispatcher::new();
    let report = d.dispatch(
        &VecLog(vec![]),
        &world.targets(&world.ingestion, &wealth),
        TODAY,
        NOW,
    );
    assert!(report.blocked.is_empty());
    let w = wealth.by_id(&WealthId::single()).unwrap().unwrap();
    assert_eq!(w.total().amount(), dec!(125.5));
    assert_eq!(w.positions().len(), 2);
    // Um WealthConsolidated, na outbox do Wealth (WL4).
    let outbox = wealth.outbox().unwrap();
    assert_eq!(outbox.len(), 1);
    let WealthEvent::WealthConsolidated { total, .. } = &outbox[0];
    assert_eq!(total.amount(), dec!(125.5));
}

#[test]
fn the_creation_skips_the_events_the_positions_already_contain() {
    let world = World::new();
    world.existing_position("a", dec!(100));
    let wealth = InMemoryWealthRepository::default();
    let later = NOW + Duration::hours(1);
    // Eventos ainda na fila, mais antigos que o estado atual.
    let mut log = VecLog(vec![
        balance_updated("c", dec!(10)),
        position_updated("a", dec!(50), NOW),
        position_updated("x", dec!(7), NOW),
        position_updated("x", dec!(0), NOW),
    ]);
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&log, &t, TODAY, NOW);
    assert_eq!(total(&wealth), dec!(100));
    assert_eq!(d.cursor(Consumer::Wealth), 4);

    log.0.push(position_updated("a", dec!(120), later));
    d.dispatch(&log, &t, TODAY, later);
    assert_eq!(total(&wealth), dec!(120));
    assert_eq!(d.cursor(Consumer::Wealth), 5);
}

#[test]
fn the_wealth_is_created_only_once() {
    let world = World::new();
    world.existing_position("a", dec!(100));
    let wealth = InMemoryWealthRepository::default();
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    // Uma posição nova no Ingestion não recria o Wealth: ela chega pelo evento.
    world.existing_position("b", dec!(1));
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    assert_eq!(total(&wealth), dec!(100));
    assert_eq!(wealth.outbox().unwrap().len(), 1);
}

/// Cursores em memória que falham ao mover o do Wealth nas próximas `n` vezes.
struct FailingWealthCursor {
    inner: InMemoryDeliveryStore,
    failures: Mutex<u32>,
}

impl DeliveryStore for FailingWealthCursor {
    fn cursor(&self, consumer: Consumer) -> Result<u64, DeliveryError> {
        self.inner.cursor(consumer)
    }
    fn advance(&self, consumer: Consumer, to: u64) -> Result<(), DeliveryError> {
        let mut failures = self.failures.lock().unwrap();
        if consumer == Consumer::Wealth && *failures > 0 {
            *failures -= 1;
            return Err(DeliveryError);
        }
        self.inner.advance(consumer, to)
    }
    fn record_refusal(&self, refusal: &Refusal) -> Result<(), DeliveryError> {
        self.inner.record_refusal(refusal)
    }
    fn refusals(&self) -> Result<Vec<Refusal>, DeliveryError> {
        self.inner.refusals()
    }
}

#[test]
fn a_creation_whose_cursor_did_not_move_replays_the_queue_to_the_same_result() {
    let world = World::new();
    world.existing_position("a", dec!(100));
    let wealth = InMemoryWealthRepository::default();
    let log = VecLog(vec![
        position_updated("a", dec!(50), NOW),
        position_updated("b", dec!(9), NOW),
        position_updated("b", dec!(0), NOW),
        position_updated("a", dec!(100), NOW),
    ]);
    let d = Dispatcher::with_store(Box::new(FailingWealthCursor {
        inner: InMemoryDeliveryStore::default(),
        failures: Mutex::new(1),
    }));
    let t = world.targets(&world.ingestion, &wealth);
    let first = d.dispatch(&log, &t, TODAY, NOW);
    assert!(first.blocked.contains(&Consumer::Wealth));
    assert_eq!(d.cursor(Consumer::Wealth), 0);
    assert_eq!(total(&wealth), dec!(100));

    let second = d.dispatch(&log, &t, TODAY, NOW);
    assert!(second.blocked.is_empty());
    assert_eq!(d.cursor(Consumer::Wealth), 4);
    let w = wealth.by_id(&WealthId::single()).unwrap().unwrap();
    assert_eq!(w.total().amount(), dec!(100));
    assert_eq!(w.positions().len(), 1);
}

/// Posições do Ingestion que não podem ser lidas.
struct UnreadablePositions;

impl InvestmentPositionRepository for UnreadablePositions {
    fn position_by_id(
        &self,
        _: &InvestmentPositionId,
    ) -> Result<Option<InvestmentPosition>, ingestion::RepositoryError> {
        Err(ingestion::RepositoryError::Unavailable)
    }
    fn all_positions(&self) -> Result<Vec<InvestmentPosition>, ingestion::RepositoryError> {
        Err(ingestion::RepositoryError::Unavailable)
    }
    fn add(&self, _: &mut InvestmentPosition) -> Result<(), ingestion::RepositoryError> {
        Err(ingestion::RepositoryError::Unavailable)
    }
    fn save(&self, _: &mut InvestmentPosition) -> Result<(), ingestion::RepositoryError> {
        Err(ingestion::RepositoryError::Unavailable)
    }
}

#[test]
fn without_the_positions_the_wealth_waits_and_the_queue_is_kept() {
    let world = World::new();
    let wealth = InMemoryWealthRepository::default();
    let log = VecLog(vec![position_updated("a", dec!(5), NOW)]);
    let d = Dispatcher::new();
    let report = d.dispatch(
        &log,
        &world.targets(&UnreadablePositions, &wealth),
        TODAY,
        NOW,
    );
    assert!(report.blocked.contains(&Consumer::Wealth));
    assert_eq!(d.cursor(Consumer::Wealth), 0);
    assert!(wealth.by_id(&WealthId::single()).unwrap().is_none());
    // Os outros consumidores não param.
    assert_eq!(d.cursor(Consumer::DailyLimit), 1);
}

#[test]
fn a_position_in_another_currency_is_refused_and_recorded() {
    let world = World::new();
    let wealth = InMemoryWealthRepository::default();
    let log = VecLog(vec![
        position_updated("a", dec!(10), NOW),
        position_in("b", dec!(99), "USD", NOW),
        position_updated("c", dec!(1), NOW),
    ]);
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    // O Wealth nasce vazio antes da fila: cria-o sem os eventos de teste.
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    let report = d.dispatch(&log, &t, TODAY, NOW);
    assert!(report.blocked.is_empty());
    assert_eq!(total(&wealth), dec!(11));
    assert!(d.refusals().contains(&Refusal {
        consumer: Consumer::Wealth,
        sequence: 2,
        reason: RefusalReason::Wealth(WealthError::CurrencyMismatch),
    }));
}

#[test]
fn events_that_are_not_positions_pass_without_changing_the_wealth() {
    let world = World::new();
    let wealth = InMemoryWealthRepository::default();
    let log = VecLog(vec![
        balance_updated("c", dec!(10)),
        imported("t1", TODAY, dec!(-3), "Mercado"),
    ]);
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    d.dispatch(&log, &t, TODAY, NOW);
    assert_eq!(d.cursor(Consumer::Wealth), 2);
    assert_eq!(total(&wealth), dec!(0));
    assert_eq!(wealth.outbox().unwrap().len(), 1);
}

#[test]
fn an_older_event_does_not_undo_a_newer_one() {
    let world = World::new();
    let wealth = InMemoryWealthRepository::default();
    let later = NOW + Duration::hours(2);
    let log = VecLog(vec![
        position_updated("a", dec!(80), later),
        position_updated("a", dec!(60), NOW),
    ]);
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    d.dispatch(&log, &t, TODAY, later);
    assert_eq!(total(&wealth), dec!(80));
    assert!(d.refusals().is_empty());
}

/// Repositório do Wealth que devolve conflito nas próximas `n` gravações.
struct ConflictingWealth {
    inner: InMemoryWealthRepository,
    conflicts: Mutex<u32>,
}

impl WealthRepository for ConflictingWealth {
    fn by_id(&self, id: &WealthId) -> Result<Option<wealth::Wealth>, wealth::RepositoryError> {
        self.inner.by_id(id)
    }
    fn add(&self, w: &mut wealth::Wealth) -> Result<(), wealth::RepositoryError> {
        self.inner.add(w)
    }
    fn save(&self, w: &mut wealth::Wealth) -> Result<(), wealth::RepositoryError> {
        let mut conflicts = self.conflicts.lock().unwrap();
        if *conflicts > 0 {
            *conflicts -= 1;
            return Err(wealth::RepositoryError::Conflict);
        }
        self.inner.save(w)
    }
}

#[test]
fn a_version_conflict_is_retried() {
    let world = World::new();
    let wealth = ConflictingWealth {
        inner: InMemoryWealthRepository::default(),
        conflicts: Mutex::new(2),
    };
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    let report = d.dispatch(
        &VecLog(vec![position_updated("a", dec!(3), NOW)]),
        &t,
        TODAY,
        NOW,
    );
    assert!(report.blocked.is_empty());
    assert_eq!(total(&wealth), dec!(3));
}

#[test]
fn a_storage_failure_is_retried_on_the_next_delivery() {
    let world = World::new();
    let wealth = ConflictingWealth {
        inner: InMemoryWealthRepository::default(),
        conflicts: Mutex::new(100),
    };
    let d = Dispatcher::new();
    let t = world.targets(&world.ingestion, &wealth);
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    let log = VecLog(vec![position_updated("a", dec!(3), NOW)]);
    let first = d.dispatch(&log, &t, TODAY, NOW);
    assert!(first.blocked.contains(&Consumer::Wealth));
    assert_eq!(d.cursor(Consumer::Wealth), 0);
    *wealth.conflicts.lock().unwrap() = 0;
    d.dispatch(&log, &t, TODAY, NOW);
    assert_eq!(d.cursor(Consumer::Wealth), 1);
    assert_eq!(total(&wealth), dec!(3));
}

// ---------- a classe do investimento (AC1–AC4) ----------

fn classes(app: &App<ManualClock>) -> Vec<Option<app::AssetClassView>> {
    app.wealth()
        .unwrap()
        .positions
        .iter()
        .map(|p| p.asset_class)
        .collect()
}

#[test]
fn each_class_reaches_the_wealth_in_its_own_words() {
    use app::AssetClassView as View;
    use ingestion::AssetClass as Class;
    let app = App::in_memory(ManualClock::at(TODAY));
    let given = [
        (dec!(500), Some(Class::FixedIncome)),
        (dec!(400), Some(Class::Stock)),
        (dec!(300), Some(Class::RealEstateFund)),
        (dec!(200), Some(Class::Other)),
        (dec!(100), None),
    ];
    let positions = given
        .iter()
        .enumerate()
        .map(|(i, (value, class))| {
            let mut p = src_position(&format!("p{i}"), &format!("Ativo {i}"), *value);
            p.asset_class = *class;
            p
        })
        .collect();
    app.sync_open_finance(&FakeSource::new(with_positions(positions)))
        .unwrap();
    assert_eq!(
        classes(&app),
        [
            Some(View::FixedIncome),
            Some(View::Stock),
            Some(View::RealEstateFund),
            Some(View::Other),
            None
        ]
    );
}

#[test]
fn the_next_sync_classifies_what_was_already_in_the_wealth() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let mut p = src_position("p1", "CDB", dec!(100));
    app.sync_open_finance(&FakeSource::new(with_positions(vec![p.clone()])))
        .unwrap();
    assert_eq!(classes(&app), [None]);
    p.asset_class = Some(ingestion::AssetClass::FixedIncome);
    app.sync_open_finance(&FakeSource::new(with_positions(vec![p])))
        .unwrap();
    assert_eq!(classes(&app), [Some(app::AssetClassView::FixedIncome)]);
    assert_eq!(app.wealth().unwrap().total, "100.00");
}

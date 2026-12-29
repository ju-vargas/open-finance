//! O Avatar ligado ao Daily Limit e ao Goals pela fila (A1, A2, AV2–AV13).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::collections::VecDeque;
use std::sync::Mutex;

use app::{
    App, AvatarState, AvatarView, Consumer, Dispatcher, FixedBillInput, InMemoryGoalsSettings,
    InMemoryTieStore, SavingsBoxInput, Targets,
};
use avatar::in_memory::InMemoryAvatarRepository;
use avatar::{Avatar, AvatarId, AvatarRepository, RepositoryError};
use common::*;
use daily_limit::in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository};
use goals::in_memory::InMemoryGoalsStore;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

fn rent<'a>(due_day: u8) -> FixedBillInput<'a> {
    FixedBillInput {
        description: "Aluguel",
        amount: dec!(1000),
        due_day,
        match_keyword: Some("ALUGUEL"),
    }
}

fn trip<'a>(day: u8) -> SavingsBoxInput<'a> {
    SavingsBoxInput {
        name: "Viagem",
        goal: dec!(1200),
        deadline: date!(2027 - 06 - 30),
        contribution_day: Some(day),
        match_keyword: Some("CAIXINHA VIAGEM"),
    }
}

fn view(app: &App<ManualClock>) -> AvatarView {
    app.avatar().unwrap()
}

/// Conta com saldo e, se `spent` não é zero, um gasto hoje.
fn sync(app: &App<ManualClock>, txs: Vec<ingestion::SourceTransaction>) {
    let source = FakeSource::new(snapshot(vec![src_account("c", dec!(3000))], txs));
    app.sync_open_finance(&source).unwrap();
}

fn spend(app: &App<ManualClock>, id: &str, amount: Decimal) {
    let today = app.clock_today();
    sync(app, vec![src_tx(id, "c", today, -amount, "PADARIA")]);
}

trait Today {
    fn clock_today(&self) -> time::Date;
}

impl Today for App<ManualClock> {
    fn clock_today(&self) -> time::Date {
        use app::Clock;
        self.clock().today()
    }
}

#[test]
fn a_new_app_shows_the_avatar_bem() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let v = view(&app);
    assert_eq!(v.state, AvatarState::Bem);
    assert!(v.daily_limit_met);
    assert_eq!(v.overdue_fixed_bills, 0);
    assert_eq!(v.missed_contributions, 0);
}

#[test]
fn spending_within_todays_limit_keeps_it_bem() {
    let app = App::in_memory(ManualClock::at(TODAY));
    spend(&app, "p", dec!(50));
    assert_eq!(view(&app).state, AvatarState::Bem);
}

#[test]
fn spending_over_todays_limit_is_atencao_until_the_next_day() {
    let app = App::in_memory(ManualClock::at(TODAY));
    spend(&app, "p", dec!(900));
    let v = view(&app);
    assert_eq!(v.state, AvatarState::Atencao);
    assert!(!v.daily_limit_met);

    app.clock().set(date!(2026 - 12 - 18));
    let v = view(&app);
    assert!(v.daily_limit_met);
    assert_eq!(v.state, AvatarState::Bem);
}

#[test]
fn an_expense_from_another_day_does_not_fail_today() {
    let app = App::in_memory(ManualClock::at(TODAY));
    sync(
        &app,
        vec![src_tx(
            "old",
            "c",
            date!(2026 - 12 - 10),
            dec!(-900),
            "PADARIA",
        )],
    );
    assert!(view(&app).daily_limit_met);
}

#[test]
fn an_overdue_bill_reaches_the_avatar_on_the_same_read() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 07)));
    app.register_fixed_bill("aluguel", rent(5)).unwrap();
    assert_eq!(view(&app).state, AvatarState::Bem);

    app.clock().set(date!(2026 - 12 - 08));
    let v = view(&app);
    assert_eq!(v.state, AvatarState::Atencao);
    assert_eq!(v.overdue_fixed_bills, 1);
}

#[test]
fn a_late_payment_clears_the_pendency() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("aluguel", rent(5)).unwrap();
    assert_eq!(view(&app).overdue_fixed_bills, 1);
    sync(
        &app,
        vec![src_tx("t1", "c", TODAY, dec!(-1000), "PIX ALUGUEL")],
    );
    let v = view(&app);
    assert_eq!(v.overdue_fixed_bills, 0);
    assert_eq!(v.state, AvatarState::Bem);
}

#[test]
fn both_failing_is_mal() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("aluguel", rent(5)).unwrap();
    spend(&app, "p", dec!(900));
    assert_eq!(view(&app).state, AvatarState::Mal);
}

#[test]
fn a_new_month_clears_the_pendencies() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("aluguel", rent(5)).unwrap();
    assert_eq!(view(&app).state, AvatarState::Atencao);
    app.clock().set(date!(2027 - 01 - 02));
    let v = view(&app);
    assert_eq!(v.overdue_fixed_bills, 0);
    assert_eq!(v.state, AvatarState::Bem);
}

#[test]
fn removing_the_overdue_bill_clears_the_pendency() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.register_fixed_bill("aluguel", rent(5)).unwrap();
    assert_eq!(view(&app).overdue_fixed_bills, 1);
    app.remove_fixed_bill("aluguel").unwrap();
    assert_eq!(view(&app).state, AvatarState::Bem);
}

#[test]
fn a_missed_contribution_is_cleared_by_a_late_one_or_by_closing_the_box() {
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.create_savings_box("viagem", trip(10), dec!(0)).unwrap();
    app.create_savings_box(
        "carro",
        SavingsBoxInput {
            name: "Carro",
            match_keyword: Some("CAIXINHA CARRO"),
            ..trip(10)
        },
        dec!(0),
    )
    .unwrap();
    app.clock().set(date!(2026 - 12 - 11));
    let v = view(&app);
    assert_eq!(v.missed_contributions, 2);
    assert_eq!(v.state, AvatarState::Atencao);

    sync(
        &app,
        vec![src_tx(
            "a1",
            "c",
            date!(2026 - 12 - 11),
            dec!(-50),
            "CAIXINHA VIAGEM",
        )],
    );
    assert_eq!(view(&app).missed_contributions, 1);
    app.close_savings_box("carro").unwrap();
    assert_eq!(view(&app).state, AvatarState::Bem);
}

#[test]
fn reading_the_avatar_does_not_store_it() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let first = view(&app);
    let again = view(&app);
    assert_eq!(first, again);
}

// ---------- entrega (AV4, AV9) ----------

/// Repository que devolve os erros da fila nas próximas gravações.
struct FlakyAvatars {
    inner: InMemoryAvatarRepository,
    failures: Mutex<VecDeque<RepositoryError>>,
}

impl FlakyAvatars {
    fn new(failures: &[RepositoryError]) -> Self {
        Self {
            inner: InMemoryAvatarRepository::default(),
            failures: Mutex::new(failures.iter().copied().collect()),
        }
    }

    fn fail(&self) -> Result<(), RepositoryError> {
        match self.failures.lock().unwrap().pop_front() {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }
}

impl AvatarRepository for FlakyAvatars {
    fn by_id(&self, id: &AvatarId) -> Result<Option<Avatar>, RepositoryError> {
        self.inner.by_id(id)
    }
    fn add(&self, avatar: &mut Avatar) -> Result<(), RepositoryError> {
        self.fail()?;
        self.inner.add(avatar)
    }
    fn save(&self, avatar: &mut Avatar) -> Result<(), RepositoryError> {
        self.fail()?;
        self.inner.save(avatar)
    }
}

struct World {
    dls: InMemoryDailyLimitRepository,
    cats: InMemorySpendingCategoryRepository,
    goals: InMemoryGoalsStore,
    ties: InMemoryTieStore,
    settings: InMemoryGoalsSettings,
    transactions: ingestion::in_memory::InMemoryIngestionStore,
}

impl World {
    fn new() -> Self {
        Self {
            dls: InMemoryDailyLimitRepository::default(),
            cats: InMemorySpendingCategoryRepository::default(),
            goals: InMemoryGoalsStore::default(),
            ties: InMemoryTieStore::default(),
            settings: InMemoryGoalsSettings::default(),
            transactions: ingestion::in_memory::InMemoryIngestionStore::default(),
        }
    }

    fn targets<'a>(&'a self, avatars: &'a dyn AvatarRepository) -> Targets<'a> {
        Targets {
            daily_limits: &self.dls,
            daily_limit_log: &self.dls,
            categories: &self.cats,
            goals: &self.goals,
            ties: &self.ties,
            settings: &self.settings,
            transactions: &self.transactions,
            avatars,
            positions: &self.transactions,
            wealth: Box::leak(Box::default()) as &wealth::in_memory::InMemoryWealthRepository,
        }
    }
}

fn overspent() -> VecLog {
    VecLog(vec![
        balance_updated("c", dec!(3000)),
        imported("p", TODAY, dec!(-900), "Mercado"),
    ])
}

#[test]
fn a_technical_failure_is_retried_on_the_next_dispatch() {
    let world = World::new();
    let avatars = FlakyAvatars::new(&[RepositoryError::Unavailable]);
    let d = Dispatcher::new();
    let report = d.dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    assert!(report.blocked.contains(&Consumer::AvatarFromDailyLimit));
    let stuck = d.cursor(Consumer::AvatarFromDailyLimit);

    let report = d.dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    assert!(report.blocked.is_empty());
    assert!(d.cursor(Consumer::AvatarFromDailyLimit) > stuck);
    let a = avatars.inner.by_id(&AvatarId::single()).unwrap().unwrap();
    assert!(!a.daily_limit_met());
}

#[test]
fn a_conflict_is_reread_and_redone() {
    let world = World::new();
    let avatars = FlakyAvatars::new(&[RepositoryError::Conflict, RepositoryError::Conflict]);
    let d = Dispatcher::new();
    let report = d.dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    assert!(report.blocked.is_empty());
    let a = avatars.inner.by_id(&AvatarId::single()).unwrap().unwrap();
    assert!(!a.daily_limit_met());
}

#[test]
fn the_same_events_delivered_twice_give_the_same_avatar() {
    let world = World::new();
    let avatars = InMemoryAvatarRepository::default();
    let d = Dispatcher::new();
    d.dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    let once = avatars.by_id(&AvatarId::single()).unwrap().unwrap();

    // Outro despachante, com os cursores no zero: tudo chega de novo.
    Dispatcher::new().dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    let twice = avatars.by_id(&AvatarId::single()).unwrap().unwrap();
    assert_eq!(once.snapshot(), twice.snapshot());
}

#[test]
fn two_simultaneous_first_reactions_create_a_single_avatar() {
    let world = World::new();
    let avatars = InMemoryAvatarRepository::default();
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                Dispatcher::new().dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW)
            });
        }
    });
    let a = avatars.by_id(&AvatarId::single()).unwrap().unwrap();
    assert!(!a.daily_limit_met());
}

#[test]
fn a_negative_limit_fails_only_with_spending() {
    // Sem conta sincronizada, a conta fixa deixa o limite do dia negativo.
    let app = App::in_memory(ManualClock::at(date!(2026 - 12 - 01)));
    app.register_fixed_bill("aluguel", rent(20)).unwrap();
    assert!(view(&app).daily_limit_met);
    app.set_wallet(dec!(100)).unwrap();
    app.record_cash_expense("cafe", date!(2026 - 12 - 01), dec!(5), "Café", "Mercado")
        .unwrap();
    assert!(!view(&app).daily_limit_met);
}

#[test]
fn a_creation_lost_to_another_is_reread_and_redone() {
    let world = World::new();
    let avatars = FlakyAvatars::new(&[RepositoryError::AlreadyExists]);
    let report = Dispatcher::new().dispatch(&overspent(), &world.targets(&avatars), TODAY, NOW);
    assert!(report.blocked.is_empty());
    let a = avatars.inner.by_id(&AvatarId::single()).unwrap().unwrap();
    assert!(!a.daily_limit_met());
}

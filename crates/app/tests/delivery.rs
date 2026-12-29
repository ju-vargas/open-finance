//! Entrega dos eventos de Ingestion ao Daily Limit (E2, D17).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{
    Consumer, DeliveryStore, DispatchReport, Dispatcher, InMemoryDeliveryStore,
    InMemoryGoalsSettings, InMemoryTieStore, Refusal, RefusalReason, Targets,
};
use common::*;
use daily_limit::{
    DailyLimitError, DailyLimitRepository, RepositoryError, SpendingCategoryRepository,
    in_memory::{InMemoryDailyLimitRepository, InMemorySpendingCategoryRepository},
};
use ingestion::IngestionEvent;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::macros::date;

fn dispatch(
    d: &Dispatcher,
    log: &dyn app::EventLog,
    dls: &dyn DailyLimitRepository,
    cats: &dyn SpendingCategoryRepository,
) -> DispatchReport {
    let goals = goals::in_memory::InMemoryGoalsStore::default();
    let ties = InMemoryTieStore::default();
    let settings = InMemoryGoalsSettings::default();
    let targets = Targets {
        daily_limits: dls,
        categories: cats,
        goals: &goals,
        ties: &ties,
        settings: &settings,
        transactions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        daily_limit_log: &daily_limit::in_memory::InMemoryDailyLimitRepository::default(),
        avatars: &avatar::in_memory::InMemoryAvatarRepository::default(),
        positions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        wealth: &wealth::in_memory::InMemoryWealthRepository::default(),
    };
    d.dispatch(log, &targets, TODAY, NOW)
}

fn spent_today(dls: &dyn DailyLimitRepository) -> Decimal {
    dls.by_month(december())
        .unwrap()
        .unwrap()
        .today_limit()
        .spent()
        .amount()
}

fn checking(dls: &dyn DailyLimitRepository) -> Decimal {
    dls.by_month(december())
        .unwrap()
        .unwrap()
        .balance()
        .amount()
}

fn month_total(cats: &dyn SpendingCategoryRepository, name: &str) -> Option<Decimal> {
    cats.by_name(name).unwrap().map(|c| {
        c.monthly_spending()
            .iter()
            .find(|m| m.month() == december())
            .map_or(dec!(0), |m| m.total().amount())
    })
}

#[test]
fn eventos_sao_entregues_na_ordem_da_fila() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let log = VecLog(vec![
        balance_updated("c", dec!(3000)),
        balance_updated("c", dec!(2000)),
    ]);
    let d = Dispatcher::new();
    let report = dispatch(&d, &log, &dls, &cats);
    assert_eq!(checking(&dls), dec!(2000));
    assert_eq!(d.cursor(Consumer::DailyLimit), 2);
    assert!(report.blocked.is_empty());
}

#[test]
fn entregar_de_novo_nao_muda_nada() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let log = VecLog(vec![
        balance_updated("c", dec!(3000)),
        imported("t", TODAY, dec!(-100), "Mercado"),
        // O mesmo evento duas vezes na fila (entrega repetida).
        imported("t", TODAY, dec!(-100), "Mercado"),
    ]);
    let d = Dispatcher::new();
    dispatch(&d, &log, &dls, &cats);
    let second = dispatch(&d, &log, &dls, &cats);
    assert_eq!(second.delivered, 0);
    assert_eq!(spent_today(&dls), dec!(100));
    assert_eq!(month_total(&cats, "Mercado"), Some(dec!(100)));
}

#[test]
fn falha_tecnica_bloqueia_o_consumidor_ate_ser_refeita() {
    let dls = FlakyDailyLimits::new(
        InMemoryDailyLimitRepository::default(),
        &[RepositoryError::Unavailable],
    );
    let cats = InMemorySpendingCategoryRepository::default();
    let log = VecLog(vec![
        balance_updated("c", dec!(3000)),
        imported("t", TODAY, dec!(-100), "Mercado"),
        balance_updated("c", dec!(2900)),
    ]);
    let d = Dispatcher::new();
    let first = dispatch(&d, &log, &dls, &cats);
    assert_eq!(first.blocked, vec![Consumer::DailyLimit]);
    assert_eq!(
        d.cursor(Consumer::DailyLimit),
        0,
        "nada depois da falha foi entregue"
    );
    assert_eq!(spent_today(&dls), dec!(0));
    // O outro consumidor seguiu.
    assert_eq!(d.cursor(Consumer::SpendingCategory), 3);
    assert_eq!(month_total(&cats, "Mercado"), Some(dec!(100)));

    let second = dispatch(&d, &log, &dls, &cats);
    assert!(second.blocked.is_empty());
    assert_eq!(d.cursor(Consumer::DailyLimit), 3);
    assert_eq!(checking(&dls), dec!(2900));
    assert_eq!(spent_today(&dls), dec!(100));
    assert!(d.refusals().is_empty(), "falha técnica não é recusa");
}

#[test]
fn conflito_de_versao_e_refeito_na_mesma_entrega() {
    let dls = FlakyDailyLimits::new(
        InMemoryDailyLimitRepository::default(),
        &[RepositoryError::Conflict; 4],
    );
    let cats = InMemorySpendingCategoryRepository::default();
    let log = VecLog(vec![balance_updated("c", dec!(3000))]);
    let d = Dispatcher::new();
    let report = dispatch(&d, &log, &dls, &cats);
    assert!(report.blocked.is_empty());
    assert_eq!(checking(&dls), dec!(3000));
}

#[test]
fn conflito_que_nao_passa_em_5_tentativas_vira_falha_tecnica() {
    let dls = FlakyDailyLimits::new(
        InMemoryDailyLimitRepository::default(),
        &[RepositoryError::Conflict; 5],
    );
    let cats = InMemorySpendingCategoryRepository::default();
    let log = VecLog(vec![balance_updated("c", dec!(3000))]);
    let d = Dispatcher::new();
    let report = dispatch(&d, &log, &dls, &cats);
    assert_eq!(report.blocked, vec![Consumer::DailyLimit]);
    assert_eq!(d.cursor(Consumer::DailyLimit), 0);
}

#[test]
fn recusa_por_regra_e_registrada_pulada_e_nao_refeita() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let mut dollars = balance_updated("c", dec!(1));
    if let IngestionEvent::AccountBalanceUpdated { balance, .. } = &mut dollars {
        *balance = ingestion::Money::new(dec!(1), "USD").unwrap();
    }
    let log = VecLog(vec![dollars, balance_updated("c", dec!(3000))]);
    let d = Dispatcher::new();
    let report = dispatch(&d, &log, &dls, &cats);
    assert_eq!(report.refused, 1);
    assert!(report.blocked.is_empty());
    assert_eq!(checking(&dls), dec!(3000), "o evento seguinte foi entregue");

    let refusals = d.refusals();
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].consumer, Consumer::DailyLimit);
    assert_eq!(refusals[0].sequence, 1, "a numeração começa em 1");
    assert_eq!(
        refusals[0].reason,
        RefusalReason::DailyLimit(DailyLimitError::CurrencyMismatch)
    );

    dispatch(&d, &log, &dls, &cats);
    assert_eq!(d.refusals().len(), 1, "não é refeita");
}

#[test]
fn duas_entregas_simultaneas_aplicam_cada_evento_uma_vez() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let mut events = vec![balance_updated("c", dec!(3000))];
    for i in 0..50 {
        events.push(imported(&format!("t{i}"), TODAY, dec!(-1), "Mercado"));
    }
    let log = VecLog(events);
    let d = Dispatcher::new();
    let reports: Vec<DispatchReport> = std::thread::scope(|s| {
        let a = s.spawn(|| dispatch(&d, &log, &dls, &cats));
        let b = s.spawn(|| dispatch(&d, &log, &dls, &cats));
        vec![a.join().unwrap(), b.join().unwrap()]
    });
    let delivered: usize = reports.iter().map(|r| r.delivered).sum();
    // 51 eventos para o DailyLimit, o SpendingCategory e o Goals, uma vez cada.
    assert_eq!(delivered, 153);
    assert_eq!(spent_today(&dls), dec!(50));
    assert_eq!(month_total(&cats, "Mercado"), Some(dec!(50)));
}

#[test]
fn transferencia_interna_e_entrada_nao_criam_categoria() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let mut internal = imported("i", TODAY, dec!(-500), "Transferência");
    if let IngestionEvent::TransactionImported {
        is_internal_transfer,
        ..
    } = &mut internal
    {
        *is_internal_transfer = true;
    }
    let log = VecLog(vec![internal, imported("s", TODAY, dec!(5000), "Salário")]);
    dispatch(&Dispatcher::new(), &log, &dls, &cats);
    assert_eq!(month_total(&cats, "Transferência"), None);
    assert_eq!(month_total(&cats, "Salário"), None);
}

#[test]
fn reclassificacao_chega_aos_dois_aggregates() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let log = VecLog(vec![
        balance_updated("c", dec!(3000)),
        imported("t", TODAY, dec!(-500), "Mercado"),
        imported("u", TODAY, dec!(-30), "Mercado"),
        reclassified("t", TODAY, dec!(-500), true),
    ]);
    dispatch(&Dispatcher::new(), &log, &dls, &cats);
    assert_eq!(spent_today(&dls), dec!(30));
    assert_eq!(month_total(&cats, "Mercado"), Some(dec!(30)));
}

#[test]
fn gasto_de_outro_mes_nao_entra_no_limite_mas_entra_no_historico() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let log = VecLog(vec![imported(
        "n",
        date!(2026 - 11 - 10),
        dec!(-80),
        "Mercado",
    )]);
    dispatch(&Dispatcher::new(), &log, &dls, &cats);
    assert_eq!(spent_today(&dls), dec!(0));
    let nov = cats.by_name("Mercado").unwrap().unwrap().monthly_spending();
    assert_eq!(nov.len(), 1);
    assert_eq!(nov[0].total().amount(), dec!(80));
}

#[test]
fn numeracao_com_buracos_e_respeitada() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let mut dollars = balance_updated("c", dec!(1));
    if let IngestionEvent::AccountBalanceUpdated { balance, .. } = &mut dollars {
        *balance = ingestion::Money::new(dec!(1), "USD").unwrap();
    }
    let log = GappyLog(vec![(5, dollars), (9, balance_updated("c", dec!(3000)))]);
    let d = Dispatcher::new();
    dispatch(&d, &log, &dls, &cats);
    assert_eq!(d.cursor(Consumer::DailyLimit), 9);
    assert_eq!(d.refusals()[0].sequence, 5);
    assert_eq!(checking(&dls), dec!(3000));
}

#[test]
fn recusa_registrada_duas_vezes_fica_uma_so() {
    let store = InMemoryDeliveryStore::default();
    let refusal = Refusal {
        consumer: Consumer::DailyLimit,
        sequence: 4,
        reason: RefusalReason::Translation,
    };
    store.record_refusal(&refusal).unwrap();
    store.record_refusal(&refusal).unwrap();
    assert_eq!(store.refusals().unwrap(), vec![refusal]);
}

#[test]
fn cursores_e_recusas_ficam_na_porta_de_entrega() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let store = std::sync::Arc::new(InMemoryDeliveryStore::default());
    let log = VecLog(vec![balance_updated("c", dec!(3000))]);
    dispatch(
        &Dispatcher::with_store(Box::new(store.clone())),
        &log,
        &dls,
        &cats,
    );
    assert_eq!(store.cursor(Consumer::DailyLimit).unwrap(), 1);

    // Um despachante novo com a mesma porta continua de onde o outro parou.
    let again = Dispatcher::with_store(Box::new(store.clone()));
    assert_eq!(dispatch(&again, &log, &dls, &cats).delivered, 0);
}

// ---------- Goals (GW1) ----------

use app::{GoalsEventLog, PendingTie, TieStore, TieStoreError};
use goals::in_memory::InMemoryGoalsStore;
use goals::{
    FixedBill, FixedBillDetails, FixedBillId, FixedBillRepository, GoalsEvent, SavingsBox,
    SavingsBoxId, SavingsBoxRepository,
};

fn goals_targets<'a>(
    dls: &'a dyn DailyLimitRepository,
    cats: &'a dyn SpendingCategoryRepository,
    goals: &'a dyn app::GoalsStorage,
    ties: &'a dyn TieStore,
    settings: &'a InMemoryGoalsSettings,
) -> Targets<'a> {
    Targets {
        daily_limits: dls,
        categories: cats,
        goals,
        ties,
        settings,
        transactions: Box::leak(Box::default()) as &ingestion::in_memory::InMemoryIngestionStore,
        daily_limit_log: Box::leak(Box::default())
            as &daily_limit::in_memory::InMemoryDailyLimitRepository,
        avatars: Box::leak(Box::default()) as &avatar::in_memory::InMemoryAvatarRepository,
        positions: Box::leak(Box::default()) as &ingestion::in_memory::InMemoryIngestionStore,
        wealth: Box::leak(Box::default()) as &wealth::in_memory::InMemoryWealthRepository,
    }
}

fn dollars_imported(id: &str) -> IngestionEvent {
    let mut event = imported(id, TODAY, dec!(-10), "Mercado");
    if let IngestionEvent::TransactionImported { amount, .. } = &mut event {
        *amount = ingestion::Money::new(dec!(-10), "USD").unwrap();
    }
    event
}

#[test]
fn uma_transacao_que_o_goals_nao_aceita_e_recusada_e_nao_refeita() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let (goals, ties, settings) = (
        InMemoryGoalsStore::default(),
        app::InMemoryTieStore::default(),
        InMemoryGoalsSettings::default(),
    );
    let log = VecLog(vec![dollars_imported("t1")]);
    let d = Dispatcher::new();
    let t = goals_targets(&dls, &cats, &goals, &ties, &settings);
    d.dispatch(&log, &t, TODAY, NOW);
    let goals_refusals: Vec<_> = d
        .refusals()
        .into_iter()
        .filter(|r| r.consumer == Consumer::Goals)
        .collect();
    assert_eq!(goals_refusals.len(), 1);
    assert_eq!(goals_refusals[0].reason, RefusalReason::Translation);
    assert_eq!(d.cursor(Consumer::Goals), 1);
    let again = d.dispatch(&log, &t, TODAY, NOW);
    assert_eq!(again.refused, 0);
}

/// Empates que falham na primeira gravação.
#[derive(Default)]
struct FlakyTies {
    inner: app::InMemoryTieStore,
    failures: std::sync::Mutex<u32>,
}

impl TieStore for FlakyTies {
    fn add_tie(&self, tie: &PendingTie) -> Result<(), TieStoreError> {
        let mut failures = self.failures.lock().unwrap();
        if *failures > 0 {
            *failures = failures.saturating_sub(1);
            return Err(TieStoreError);
        }
        self.inner.add_tie(tie)
    }
    fn ties(&self) -> Result<Vec<PendingTie>, TieStoreError> {
        self.inner.ties()
    }
    fn take_tie(
        &self,
        transaction_id: &goals::TransactionId,
    ) -> Result<Option<PendingTie>, TieStoreError> {
        self.inner.take_tie(transaction_id)
    }
}

fn goals_brl(amount: Decimal) -> goals::Money {
    goals::Money::new(amount, "BRL").unwrap()
}

fn bill(id: &str, keyword: &str) -> FixedBill {
    FixedBill::register(
        FixedBillId::new(id).unwrap(),
        FixedBillDetails {
            description: id,
            amount: goals_brl(dec!(10)),
            due_day: 17,
            match_keyword: Some(keyword),
        },
        NOW,
    )
    .unwrap()
}

#[test]
fn uma_falha_tecnica_do_goals_para_o_consumidor_e_e_refeita() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut bill("luz", "COMPRA")).unwrap();
    FixedBillRepository::add(&goals, &mut bill("agua", "COMPRA")).unwrap();
    let ties = FlakyTies {
        failures: std::sync::Mutex::new(1),
        ..FlakyTies::default()
    };
    let settings = InMemoryGoalsSettings::default();
    let log = VecLog(vec![imported("t1", TODAY, dec!(-10), "Mercado")]);
    let d = Dispatcher::new();
    let t = goals_targets(&dls, &cats, &goals, &ties, &settings);
    let first = d.dispatch(&log, &t, TODAY, NOW);
    assert_eq!(first.blocked, vec![Consumer::Goals]);
    assert_eq!(d.cursor(Consumer::Goals), 0);
    assert!(ties.ties().unwrap().is_empty());
    let second = d.dispatch(&log, &t, TODAY, NOW);
    assert!(second.blocked.is_empty());
    assert_eq!(ties.ties().unwrap().len(), 1);
    assert_eq!(d.cursor(Consumer::Goals), 1);
}

/// A outbox do Goals entregando cada evento duas vezes, com números diferentes.
struct DoubledGoals(InMemoryGoalsStore);

impl GoalsEventLog for DoubledGoals {
    fn read_goals_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, GoalsEvent)>, goals::RepositoryError> {
        Ok((1u64..)
            .zip(self.0.outbox()?.into_iter().flat_map(|e| [e.clone(), e]))
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .collect())
    }
}

impl SavingsBoxRepository for DoubledGoals {
    fn by_id(&self, id: &SavingsBoxId) -> Result<Option<SavingsBox>, goals::RepositoryError> {
        SavingsBoxRepository::by_id(&self.0, id)
    }
    fn all(&self) -> Result<Vec<SavingsBox>, goals::RepositoryError> {
        SavingsBoxRepository::all(&self.0)
    }
    fn add(&self, b: &mut SavingsBox) -> Result<(), goals::RepositoryError> {
        SavingsBoxRepository::add(&self.0, b)
    }
    fn save(&self, b: &mut SavingsBox) -> Result<(), goals::RepositoryError> {
        SavingsBoxRepository::save(&self.0, b)
    }
}

impl FixedBillRepository for DoubledGoals {
    fn by_id(&self, id: &FixedBillId) -> Result<Option<FixedBill>, goals::RepositoryError> {
        FixedBillRepository::by_id(&self.0, id)
    }
    fn all(&self) -> Result<Vec<FixedBill>, goals::RepositoryError> {
        FixedBillRepository::all(&self.0)
    }
    fn add(&self, b: &mut FixedBill) -> Result<(), goals::RepositoryError> {
        FixedBillRepository::add(&self.0, b)
    }
    fn save(&self, b: &mut FixedBill) -> Result<(), goals::RepositoryError> {
        FixedBillRepository::save(&self.0, b)
    }
}

#[test]
fn o_mesmo_evento_do_goals_entregue_duas_vezes_conta_uma_vez() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let goals = DoubledGoals(InMemoryGoalsStore::default());
    let mut b = SavingsBox::create(
        SavingsBoxId::new("viagem").unwrap(),
        goals::SavingsBoxDetails {
            name: "Viagem",
            goal: goals_brl(dec!(1500)),
            deadline: date!(2027 - 02 - 28),
            contribution_day: None,
            match_keyword: Some("COMPRA T1"),
        },
        goals_brl(dec!(0)),
        TODAY,
        NOW,
    )
    .unwrap();
    SavingsBoxRepository::add(&goals, &mut b).unwrap();
    let (ties, settings) = (
        app::InMemoryTieStore::default(),
        InMemoryGoalsSettings::default(),
    );
    let log = VecLog(vec![
        balance_updated("c", dec!(1500)),
        imported("t1", TODAY, dec!(-200), "Mercado"),
    ]);
    let d = Dispatcher::new();
    d.dispatch(
        &log,
        &goals_targets(&dls, &cats, &goals, &ties, &settings),
        TODAY,
        NOW,
    );
    let dl = dls.by_month(december()).unwrap().unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(300));
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
    assert_eq!(d.cursor(Consumer::DailyLimitFromGoals), 4);
}

// ---------- Pagamento já importado (PB1) ----------

/// Transações que falham na primeira leitura do mês.
#[derive(Default)]
struct FlakyTransactions {
    inner: ingestion::in_memory::InMemoryIngestionStore,
    failures: std::sync::Mutex<u32>,
}

impl ingestion::TransactionRepository for FlakyTransactions {
    fn transaction_by_id(
        &self,
        id: &ingestion::TransactionId,
    ) -> Result<Option<ingestion::Transaction>, ingestion::RepositoryError> {
        self.inner.transaction_by_id(id)
    }
    fn contains_hash(
        &self,
        hash: &ingestion::TransactionHash,
    ) -> Result<bool, ingestion::RepositoryError> {
        self.inner.contains_hash(hash)
    }
    fn transactions_between(
        &self,
        from: time::Date,
        to: time::Date,
    ) -> Result<Vec<ingestion::Transaction>, ingestion::RepositoryError> {
        let mut failures = self.failures.lock().unwrap();
        if *failures > 0 {
            *failures = failures.saturating_sub(1);
            return Err(ingestion::RepositoryError::Unavailable);
        }
        self.inner.transactions_between(from, to)
    }
    fn add(&self, t: &mut ingestion::Transaction) -> Result<(), ingestion::RepositoryError> {
        ingestion::TransactionRepository::add(&self.inner, t)
    }
    fn save(&self, t: &mut ingestion::Transaction) -> Result<(), ingestion::RepositoryError> {
        ingestion::TransactionRepository::save(&self.inner, t)
    }
}

#[test]
fn a_technical_failure_of_the_catch_up_stops_it_and_is_retried() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let txs = FlakyTransactions {
        failures: std::sync::Mutex::new(1),
        ..Default::default()
    };
    let mut paid = ingestion::Transaction::import(
        ingestion::NewTransaction {
            transaction_id: ingestion::TransactionId::new("t1").unwrap(),
            source: ingestion::TransactionSource::Account(ingestion::AccountId::new("c").unwrap()),
            date: TODAY,
            amount: ing_brl(dec!(-10)),
            description: "COMPRA LUZ".into(),
            category: "Contas".into(),
            counterparty_is_self: None,
            counterparty_name: None,
        },
        ingestion::Classification::default(),
        NOW,
    )
    .unwrap();
    ingestion::TransactionRepository::add(&txs.inner, &mut paid).unwrap();
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut bill("luz", "LUZ")).unwrap();
    let (ties, settings) = (
        app::InMemoryTieStore::default(),
        InMemoryGoalsSettings::default(),
    );
    let t = Targets {
        daily_limits: &dls,
        categories: &cats,
        goals: &goals,
        ties: &ties,
        settings: &settings,
        transactions: &txs,
        daily_limit_log: &daily_limit::in_memory::InMemoryDailyLimitRepository::default(),
        avatars: &avatar::in_memory::InMemoryAvatarRepository::default(),
        positions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        wealth: &wealth::in_memory::InMemoryWealthRepository::default(),
    };
    let log = VecLog(vec![]);
    let d = Dispatcher::new();
    let first = d.dispatch(&log, &t, TODAY, NOW);
    assert!(first.blocked.contains(&Consumer::GoalsCatchUp));
    assert_eq!(d.cursor(Consumer::GoalsCatchUp), 0);
    let paid_now = |g: &InMemoryGoalsStore| {
        FixedBillRepository::by_id(g, &FixedBillId::new("luz").unwrap())
            .unwrap()
            .unwrap()
            .is_paid_in(goals::YearMonth::of(TODAY))
    };
    assert!(!paid_now(&goals));

    let second = d.dispatch(&log, &t, TODAY, NOW);
    assert!(second.blocked.is_empty());
    assert!(paid_now(&goals));
    assert!(d.cursor(Consumer::GoalsCatchUp) > 0);
    assert!(d.refusals().is_empty());
    // O FixedBillPaid do GoalsCatchUp chega ao limite na mesma entrega.
    assert_eq!(d.cursor(Consumer::DailyLimitFromGoals), 2);
}

struct NoSettings;

impl app::GoalsSettings for NoSettings {
    fn default_contribution_day(&self) -> Result<u8, app::SettingsError> {
        Err(app::SettingsError)
    }
    fn set_default_contribution_day(&self, _: u8) -> Result<(), app::SettingsError> {
        Err(app::SettingsError)
    }
}

fn luz_paid_with(currency: &str) -> ingestion::Transaction {
    ingestion::Transaction::import(
        ingestion::NewTransaction {
            transaction_id: ingestion::TransactionId::new("t1").unwrap(),
            source: ingestion::TransactionSource::Account(ingestion::AccountId::new("c").unwrap()),
            date: TODAY,
            amount: ingestion::Money::new(dec!(-10), currency).unwrap(),
            description: "COMPRA LUZ".into(),
            category: "Contas".into(),
            counterparty_is_self: None,
            counterparty_name: None,
        },
        ingestion::Classification::default(),
        NOW,
    )
    .unwrap()
}

#[test]
fn without_the_default_contribution_day_the_catch_up_waits() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    ingestion::TransactionRepository::add(&txs, &mut luz_paid_with("BRL")).unwrap();
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut bill("luz", "LUZ")).unwrap();
    let ties = app::InMemoryTieStore::default();
    let t = Targets {
        daily_limits: &dls,
        categories: &cats,
        goals: &goals,
        ties: &ties,
        settings: &NoSettings,
        transactions: &txs,
        daily_limit_log: &daily_limit::in_memory::InMemoryDailyLimitRepository::default(),
        avatars: &avatar::in_memory::InMemoryAvatarRepository::default(),
        positions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        wealth: &wealth::in_memory::InMemoryWealthRepository::default(),
    };
    let d = Dispatcher::new();
    let report = d.dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    assert!(report.blocked.contains(&Consumer::GoalsCatchUp));
    assert_eq!(d.cursor(Consumer::GoalsCatchUp), 0);
}

#[test]
fn the_catch_up_ignores_a_payment_in_another_currency() {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    ingestion::TransactionRepository::add(&txs, &mut luz_paid_with("USD")).unwrap();
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut bill("luz", "LUZ")).unwrap();
    let (ties, settings) = (
        app::InMemoryTieStore::default(),
        InMemoryGoalsSettings::default(),
    );
    let t = Targets {
        daily_limits: &dls,
        categories: &cats,
        goals: &goals,
        ties: &ties,
        settings: &settings,
        transactions: &txs,
        daily_limit_log: &daily_limit::in_memory::InMemoryDailyLimitRepository::default(),
        avatars: &avatar::in_memory::InMemoryAvatarRepository::default(),
        positions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        wealth: &wealth::in_memory::InMemoryWealthRepository::default(),
    };
    Dispatcher::new().dispatch(&VecLog(vec![]), &t, TODAY, NOW);
    let luz = FixedBillRepository::by_id(&goals, &FixedBillId::new("luz").unwrap())
        .unwrap()
        .unwrap();
    assert!(!luz.is_paid_in(goals::YearMonth::of(TODAY)));
}

// ---------- Conta atrasada e aporte perdido (OV1–OV5) ----------

/// Contas fixas cujas gravações falham ou dão conflito as primeiras vezes.
#[derive(Default)]
struct FlakyGoals {
    inner: InMemoryGoalsStore,
    bill_save_failures: std::sync::Mutex<u32>,
    bill_save_conflicts: std::sync::Mutex<u32>,
    bill_saves: std::sync::Mutex<u32>,
}

impl FixedBillRepository for FlakyGoals {
    fn by_id(&self, id: &FixedBillId) -> Result<Option<FixedBill>, goals::RepositoryError> {
        FixedBillRepository::by_id(&self.inner, id)
    }
    fn all(&self) -> Result<Vec<FixedBill>, goals::RepositoryError> {
        FixedBillRepository::all(&self.inner)
    }
    fn add(&self, b: &mut FixedBill) -> Result<(), goals::RepositoryError> {
        FixedBillRepository::add(&self.inner, b)
    }
    fn save(&self, b: &mut FixedBill) -> Result<(), goals::RepositoryError> {
        let mut saves = self.bill_saves.lock().unwrap();
        *saves = saves.saturating_add(1);
        drop(saves);
        let mut failures = self.bill_save_failures.lock().unwrap();
        if *failures > 0 {
            *failures = failures.saturating_sub(1);
            return Err(goals::RepositoryError::Unavailable);
        }
        let mut conflicts = self.bill_save_conflicts.lock().unwrap();
        if *conflicts > 0 {
            *conflicts = conflicts.saturating_sub(1);
            return Err(goals::RepositoryError::Conflict);
        }
        FixedBillRepository::save(&self.inner, b)
    }
}

impl SavingsBoxRepository for FlakyGoals {
    fn by_id(&self, id: &SavingsBoxId) -> Result<Option<SavingsBox>, goals::RepositoryError> {
        SavingsBoxRepository::by_id(&self.inner, id)
    }
    fn all(&self) -> Result<Vec<SavingsBox>, goals::RepositoryError> {
        SavingsBoxRepository::all(&self.inner)
    }
    fn add(&self, b: &mut SavingsBox) -> Result<(), goals::RepositoryError> {
        SavingsBoxRepository::add(&self.inner, b)
    }
    fn save(&self, b: &mut SavingsBox) -> Result<(), goals::RepositoryError> {
        SavingsBoxRepository::save(&self.inner, b)
    }
}

impl GoalsEventLog for FlakyGoals {
    fn read_goals_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, GoalsEvent)>, goals::RepositoryError> {
        self.inner.read_goals_after(after, max)
    }
}

/// Aluguel de R$ 10,00 que vence no dia 5; hoje é 17.
fn rent_due_5() -> FixedBill {
    FixedBill::register(
        FixedBillId::new("aluguel").unwrap(),
        FixedBillDetails {
            description: "Aluguel",
            amount: goals_brl(dec!(10)),
            due_day: 5,
            match_keyword: Some("LUZ"),
        },
        NOW,
    )
    .unwrap()
}

fn overdue_events(goals: &InMemoryGoalsStore) -> usize {
    goals
        .outbox()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, GoalsEvent::FixedBillOverdue { .. }))
        .count()
}

fn dispatch_goals(
    d: &Dispatcher,
    goals: &dyn app::GoalsStorage,
    settings: &dyn app::GoalsSettings,
    txs: &dyn ingestion::TransactionRepository,
) -> DispatchReport {
    let (dls, cats) = (
        InMemoryDailyLimitRepository::default(),
        InMemorySpendingCategoryRepository::default(),
    );
    let ties = app::InMemoryTieStore::default();
    let t = Targets {
        daily_limits: &dls,
        categories: &cats,
        goals,
        ties: &ties,
        settings,
        transactions: txs,
        daily_limit_log: &dls,
        avatars: &avatar::in_memory::InMemoryAvatarRepository::default(),
        positions: &ingestion::in_memory::InMemoryIngestionStore::default(),
        wealth: &wealth::in_memory::InMemoryWealthRepository::default(),
    };
    d.dispatch(&VecLog(vec![]), &t, TODAY, NOW)
}

#[test]
fn the_overdue_event_is_raised_once_across_deliveries() {
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    let d = Dispatcher::new();
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    assert_eq!(overdue_events(&goals), 1);
}

#[test]
fn a_payment_found_in_the_same_delivery_comes_before_the_overdue_check() {
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    ingestion::TransactionRepository::add(&txs, &mut luz_paid_with("BRL")).unwrap();
    dispatch_goals(
        &Dispatcher::new(),
        &goals,
        &InMemoryGoalsSettings::default(),
        &txs,
    );
    assert_eq!(overdue_events(&goals), 0);
}

#[test]
fn without_the_default_contribution_day_nothing_is_checked() {
    let goals = InMemoryGoalsStore::default();
    FixedBillRepository::add(&goals, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    dispatch_goals(&Dispatcher::new(), &goals, &NoSettings, &txs);
    assert_eq!(overdue_events(&goals), 0);
}

#[test]
fn a_failed_overdue_check_is_redone_on_the_next_delivery() {
    let goals = FlakyGoals {
        bill_save_failures: std::sync::Mutex::new(1),
        ..Default::default()
    };
    FixedBillRepository::add(&goals.inner, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    let d = Dispatcher::new();
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    assert_eq!(overdue_events(&goals.inner), 0);
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    assert_eq!(overdue_events(&goals.inner), 1);
}

#[test]
fn two_simultaneous_checks_raise_the_overdue_event_once() {
    let goals = std::sync::Arc::new(InMemoryGoalsStore::default());
    FixedBillRepository::add(&*goals, &mut rent_due_5()).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let (goals, barrier) = (goals.clone(), barrier.clone());
            std::thread::spawn(move || {
                let txs = ingestion::in_memory::InMemoryIngestionStore::default();
                let d = Dispatcher::new();
                barrier.wait();
                dispatch_goals(&d, &*goals, &InMemoryGoalsSettings::default(), &txs);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(overdue_events(&goals), 1);
}

#[test]
fn a_version_conflict_in_the_overdue_check_is_retried_at_once() {
    let goals = FlakyGoals {
        bill_save_conflicts: std::sync::Mutex::new(1),
        ..Default::default()
    };
    FixedBillRepository::add(&goals.inner, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    dispatch_goals(
        &Dispatcher::new(),
        &goals,
        &InMemoryGoalsSettings::default(),
        &txs,
    );
    assert_eq!(overdue_events(&goals.inner), 1);
}

#[test]
fn the_overdue_check_writes_nothing_when_nothing_changes() {
    let goals = FlakyGoals::default();
    let mut on_time = FixedBill::register(
        FixedBillId::new("luz").unwrap(),
        FixedBillDetails {
            description: "Luz",
            amount: goals_brl(dec!(10)),
            due_day: 20,
            match_keyword: None,
        },
        NOW,
    )
    .unwrap();
    FixedBillRepository::add(&goals.inner, &mut on_time).unwrap();
    FixedBillRepository::add(&goals.inner, &mut rent_due_5()).unwrap();
    let txs = ingestion::in_memory::InMemoryIngestionStore::default();
    let d = Dispatcher::new();
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    dispatch_goals(&d, &goals, &InMemoryGoalsSettings::default(), &txs);
    assert_eq!(
        *goals.bill_saves.lock().unwrap(),
        1,
        "só o aluguel atrasado é gravado"
    );
}

#[test]
fn two_simultaneous_checks_raise_the_missed_contribution_once() {
    let goals = std::sync::Arc::new(InMemoryGoalsStore::default());
    let mut b = SavingsBox::create(
        SavingsBoxId::new("viagem").unwrap(),
        goals::SavingsBoxDetails {
            name: "Viagem",
            goal: goals_brl(dec!(1200)),
            deadline: time::macros::date!(2027 - 06 - 30),
            contribution_day: None,
            match_keyword: None,
        },
        goals_brl(dec!(0)),
        time::macros::date!(2026 - 12 - 01),
        NOW,
    )
    .unwrap();
    SavingsBoxRepository::add(&*goals, &mut b).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let (goals, barrier) = (goals.clone(), barrier.clone());
            std::thread::spawn(move || {
                let txs = ingestion::in_memory::InMemoryIngestionStore::default();
                let d = Dispatcher::new();
                barrier.wait();
                dispatch_goals(&d, &*goals, &InMemoryGoalsSettings::default(), &txs);
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let missed = goals
        .outbox()
        .unwrap()
        .iter()
        .filter(|e| matches!(e, GoalsEvent::ContributionMissed { .. }))
        .count();
    assert_eq!(missed, 1);
}

macro_rules! delegate_groups {
    ($ty:ty, $field:tt) => {
        impl goals::SavingsGroupRepository for $ty {
            fn by_id(
                &self,
                id: &goals::SavingsGroupId,
            ) -> Result<Option<goals::SavingsGroup>, goals::RepositoryError> {
                goals::SavingsGroupRepository::by_id(&self.$field, id)
            }
            fn all(&self) -> Result<Vec<goals::SavingsGroup>, goals::RepositoryError> {
                goals::SavingsGroupRepository::all(&self.$field)
            }
            fn add(&self, g: &mut goals::SavingsGroup) -> Result<(), goals::RepositoryError> {
                goals::SavingsGroupRepository::add(&self.$field, g)
            }
            fn save(&self, g: &mut goals::SavingsGroup) -> Result<(), goals::RepositoryError> {
                goals::SavingsGroupRepository::save(&self.$field, g)
            }
        }
    };
}

delegate_groups!(DoubledGoals, 0);
delegate_groups!(FlakyGoals, inner);

//! Entrega dos eventos da outbox a cada consumidor (E2, GW1).
//!
//! Cada consumidor tem um cursor: o número do próximo evento a receber.
//! A entrega segue a ordem da fila. Uma falha técnica para o consumidor no
//! evento que falhou, que é refeito na próxima entrega; uma recusa por regra é
//! registrada e pulada. Um só despachante por processo: entregas simultâneas
//! são feitas uma depois da outra.

use std::collections::BTreeMap;
use std::sync::Mutex;

use daily_limit::{DailyLimitRepository, SpendingCategoryRepository};
use ingestion::IngestionEvent;
use ingestion::in_memory::InMemoryIngestionStore;
use time::{Date, OffsetDateTime};

use crate::avatar_link::{
    DailyLimitEventLog, react_avatar, translate_daily_limit, translate_goals,
};
use crate::goals_link::{
    GoalsSettings, GoalsStorage, TieStore, check_overdue, react_catch_up,
    react_daily_limit_from_goals, react_goals, react_group_events, react_groups,
    translate_for_daily_limit, translate_for_goals, translate_position_for_goals, turn_months,
};
use crate::reactions::{Failure, RefusalReason, react_daily_limit, react_spending_category};
use crate::translate::translate;
use crate::wealth_link::{react_wealth, seed_wealth, translate_for_wealth};

/// Quantos eventos ler da outbox de cada vez.
const BATCH: usize = 500;

/// A outbox de Ingestion. Cada evento tem um número de sequência crescente,
/// a partir de 1; pode haver buracos entre os números (P3).
pub trait EventLog {
    /// Até `max` eventos com número maior que `after`, em ordem.
    fn read_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, IngestionEvent)>, ingestion::RepositoryError>;

    /// O número do último evento na fila (0: fila vazia). Lê a fila toda; o
    /// banco responde com uma consulta só.
    fn last_sequence(&self) -> Result<u64, ingestion::RepositoryError> {
        let mut last = 0;
        loop {
            match self.read_after(last, BATCH)?.last() {
                Some((sequence, _)) if *sequence > last => last = *sequence,
                _ => return Ok(last),
            }
        }
    }
}

impl EventLog for InMemoryIngestionStore {
    fn read_after(
        &self,
        after: u64,
        max: usize,
    ) -> Result<Vec<(u64, IngestionEvent)>, ingestion::RepositoryError> {
        Ok((1u64..)
            .zip(self.outbox()?)
            .filter(|(seq, _)| *seq > after)
            .take(max)
            .collect())
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Consumer {
    DailyLimit,
    SpendingCategory,
    /// FixedBill e SavingsBox reagindo às transações de Ingestion (GW1).
    Goals,
    /// O DailyLimit reagindo aos eventos do Goals (GW1).
    DailyLimitFromGoals,
    /// O Goals reagindo aos próprios eventos: FixedBill procurando o
    /// pagamento do mês já importado (PB1) e as caixinhas e os grupos do
    /// banco reagindo uns aos outros (CX10).
    GoalsCatchUp,
    /// O Avatar reagindo aos eventos do Daily Limit (AV4).
    AvatarFromDailyLimit,
    /// O Avatar reagindo aos eventos do Goals (AV4).
    AvatarFromGoals,
    /// O Wealth reagindo às posições de Ingestion (WL6).
    Wealth,
}

impl Consumer {
    pub const ALL: [Self; 8] = [
        Self::DailyLimit,
        Self::SpendingCategory,
        Self::Goals,
        Self::DailyLimitFromGoals,
        Self::GoalsCatchUp,
        Self::AvatarFromDailyLimit,
        Self::AvatarFromGoals,
        Self::Wealth,
    ];
    /// Os consumidores dos eventos de Ingestion, na ordem da entrega.
    pub const OF_INGESTION: [Self; 4] = [
        Self::DailyLimit,
        Self::SpendingCategory,
        Self::Goals,
        Self::Wealth,
    ];
    /// Os consumidores dos eventos do Goals, na ordem da entrega (GW3): o
    /// `FixedBillPaid` do `GoalsCatchUp` chega ao limite na mesma entrega
    /// (PB1); o Avatar vem depois da checagem de atrasos (AV9).
    pub const OF_GOALS: [Self; 3] = [
        Self::GoalsCatchUp,
        Self::DailyLimitFromGoals,
        Self::AvatarFromGoals,
    ];
    /// Os consumidores dos eventos do Daily Limit (AV4).
    pub const OF_DAILY_LIMIT: [Self; 1] = [Self::AvatarFromDailyLimit];
}

/// Evento recusado por regra: só o número e o motivo, sem dados financeiros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub consumer: Consumer,
    pub sequence: u64,
    pub reason: RefusalReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DispatchReport {
    /// Eventos entregues com sucesso (somando os consumidores).
    pub delivered: usize,
    pub refused: usize,
    /// Consumidores parados numa falha técnica.
    pub blocked: Vec<Consumer>,
}

/// Falha técnica ao ler ou gravar cursores e recusas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeliveryError;

/// Onde ficam os cursores e as recusas do despachante (E2, P3).
pub trait DeliveryStore {
    /// O número do último evento entregue ao consumidor (0: nenhum).
    fn cursor(&self, consumer: Consumer) -> Result<u64, DeliveryError>;
    fn advance(&self, consumer: Consumer, to: u64) -> Result<(), DeliveryError>;
    /// Registra a recusa; a mesma (consumidor, número) registrada de novo é ignorada.
    fn record_refusal(&self, refusal: &Refusal) -> Result<(), DeliveryError>;
    fn refusals(&self) -> Result<Vec<Refusal>, DeliveryError>;
    /// Manutenção depois da entrega: tira da fila o que todos os consumidores
    /// da mesma origem já receberam (P5, GW3). Quem não guarda fila não
    /// precisa fazer nada.
    fn prune(&self, _now: OffsetDateTime) -> Result<(), DeliveryError> {
        Ok(())
    }
}

impl<T: DeliveryStore + ?Sized> DeliveryStore for std::sync::Arc<T> {
    fn cursor(&self, consumer: Consumer) -> Result<u64, DeliveryError> {
        (**self).cursor(consumer)
    }
    fn advance(&self, consumer: Consumer, to: u64) -> Result<(), DeliveryError> {
        (**self).advance(consumer, to)
    }
    fn record_refusal(&self, refusal: &Refusal) -> Result<(), DeliveryError> {
        (**self).record_refusal(refusal)
    }
    fn refusals(&self) -> Result<Vec<Refusal>, DeliveryError> {
        (**self).refusals()
    }
    fn prune(&self, now: OffsetDateTime) -> Result<(), DeliveryError> {
        (**self).prune(now)
    }
}

#[derive(Default)]
struct DeliveryState {
    cursors: BTreeMap<Consumer, u64>,
    refusals: Vec<Refusal>,
}

/// Cursores e recusas em memória: para os testes e o app sem banco.
#[derive(Default)]
pub struct InMemoryDeliveryStore {
    state: Mutex<DeliveryState>,
}

impl DeliveryStore for InMemoryDeliveryStore {
    fn cursor(&self, consumer: Consumer) -> Result<u64, DeliveryError> {
        let state = self.state.lock().map_err(|_| DeliveryError)?;
        Ok(state.cursors.get(&consumer).copied().unwrap_or(0))
    }

    fn advance(&self, consumer: Consumer, to: u64) -> Result<(), DeliveryError> {
        let mut state = self.state.lock().map_err(|_| DeliveryError)?;
        state.cursors.insert(consumer, to);
        Ok(())
    }

    fn record_refusal(&self, refusal: &Refusal) -> Result<(), DeliveryError> {
        let mut state = self.state.lock().map_err(|_| DeliveryError)?;
        let known = state
            .refusals
            .iter()
            .any(|r| r.consumer == refusal.consumer && r.sequence == refusal.sequence);
        if !known {
            state.refusals.push(refusal.clone());
        }
        Ok(())
    }

    fn refusals(&self) -> Result<Vec<Refusal>, DeliveryError> {
        let state = self.state.lock().map_err(|_| DeliveryError)?;
        Ok(state.refusals.clone())
    }
}

pub struct Dispatcher {
    /// Serializa as entregas deste processo (P2: um app por banco).
    lock: Mutex<()>,
    store: Box<dyn DeliveryStore + Send + Sync>,
}

impl Default for Dispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Dispatcher {
    /// Despachante com cursores em memória.
    pub fn new() -> Self {
        Self::with_store(Box::new(InMemoryDeliveryStore::default()))
    }

    pub fn with_store(store: Box<dyn DeliveryStore + Send + Sync>) -> Self {
        Self {
            lock: Mutex::new(()),
            store,
        }
    }

    /// O número do último evento entregue ao consumidor.
    pub fn cursor(&self, consumer: Consumer) -> u64 {
        self.store.cursor(consumer).unwrap_or(0)
    }

    pub fn refusals(&self) -> Vec<Refusal> {
        self.store.refusals().unwrap_or_default()
    }

    /// Entrega a cada consumidor tudo o que há na outbox depois do seu cursor,
    /// na ordem do GW1 e do AV9: virada do mês das caixinhas, consumidores de
    /// Ingestion, o Goals e o DailyLimit reagindo ao Goals, a checagem de
    /// atrasos e, por fim, o Avatar.
    pub fn dispatch(
        &self,
        log: &dyn EventLog,
        targets: &Targets<'_>,
        today: Date,
        now: OffsetDateTime,
    ) -> DispatchReport {
        let mut report = DispatchReport::default();
        let Ok(_guard) = self.lock.lock() else {
            report.blocked = Consumer::ALL.to_vec();
            return report;
        };
        // Sem a virada ou sem o dia padrão, o reconhecimento compararia com o
        // aporte errado: o Goals espera a próxima entrega.
        let contribution_day = turn_months(targets.goals, today, now)
            .ok()
            .and_then(|()| targets.settings.default_contribution_day().ok());
        let round = Round {
            targets,
            contribution_day,
            today,
            now,
        };
        self.deliver_ingestion_events(log, &round, &mut report);
        self.deliver_goals_events(&round, &mut report);
        // Depois das reações do Goals, para que um pagamento da mesma entrega
        // já conte (OV5). Uma falha fica para a próxima entrega.
        if let Some(day) = contribution_day {
            let _ = check_overdue(targets.goals, today, day, now);
        }
        self.deliver_avatar_events(&round, &mut report);
        // A limpeza é manutenção: se falhar, a entrega não para (P5).
        let _ = self.store.prune(now);
        report
    }

    fn deliver_ingestion_events(
        &self,
        log: &dyn EventLog,
        round: &Round<'_>,
        report: &mut DispatchReport,
    ) {
        let targets = round.targets;
        for consumer in Consumer::OF_INGESTION {
            let day = match (consumer, round.contribution_day) {
                (Consumer::Goals, None) => {
                    report.blocked.push(consumer);
                    continue;
                }
                (_, day) => day.unwrap_or_default(),
            };
            if consumer == Consumer::Wealth && !self.seed_wealth(log, targets, round.now) {
                report.blocked.push(consumer);
                continue;
            }
            self.deliver(
                consumer,
                report,
                |after| log.read_after(after, BATCH).map_err(|_| DeliveryError),
                |event| react_to_ingestion(consumer, event, targets, day, round.today, round.now),
            );
        }
    }

    /// O próprio Goals e o Daily Limit reagindo ao Goals.
    fn deliver_goals_events(&self, round: &Round<'_>, report: &mut DispatchReport) {
        let targets = round.targets;
        match round.contribution_day {
            None => report.blocked.push(Consumer::GoalsCatchUp),
            Some(day) => self.deliver(
                Consumer::GoalsCatchUp,
                report,
                |after| read_goals(targets, after),
                |event| {
                    react_catch_up(
                        targets.goals,
                        targets.ties,
                        targets.transactions,
                        event,
                        day,
                        round.now,
                    )?;
                    react_group_events(targets.goals, event, round.now)
                },
            ),
        }
        self.deliver(
            Consumer::DailyLimitFromGoals,
            report,
            |after| read_goals(targets, after),
            |event| match translate_for_daily_limit(event)? {
                None => Ok(()),
                Some(input) => react_daily_limit_from_goals(
                    targets.daily_limits,
                    &input,
                    round.today,
                    round.now,
                ),
            },
        );
    }

    /// Por último, depois de quem gera eventos do Goals e do Daily Limit (AV9).
    fn deliver_avatar_events(&self, round: &Round<'_>, report: &mut DispatchReport) {
        let targets = round.targets;
        self.deliver(
            Consumer::AvatarFromGoals,
            report,
            |after| read_goals(targets, after),
            |event| match translate_goals(event)? {
                None => Ok(()),
                Some(input) => react_avatar(targets.avatars, &input, round.today),
            },
        );
        self.deliver(
            Consumer::AvatarFromDailyLimit,
            report,
            |after| {
                targets
                    .daily_limit_log
                    .read_daily_limit_after(after, BATCH)
                    .map_err(|_| DeliveryError)
            },
            |event| match translate_daily_limit(event, round.today) {
                None => Ok(()),
                Some(input) => react_avatar(targets.avatars, &input, round.today),
            },
        );
    }

    /// Cria o Wealth, se ele ainda não existe, e leva o cursor do consumidor
    /// até o último evento que as posições já contêm (WL5). `false`: falhou,
    /// e o consumidor espera a próxima entrega.
    fn seed_wealth(&self, log: &dyn EventLog, targets: &Targets<'_>, now: OffsetDateTime) -> bool {
        match seed_wealth(targets.wealth, targets.positions, log, now) {
            Ok(None) => true,
            Ok(Some(last)) => self
                .store
                .cursor(Consumer::Wealth)
                .and_then(|cursor| {
                    if last > cursor {
                        self.store.advance(Consumer::Wealth, last)
                    } else {
                        Ok(())
                    }
                })
                .is_ok(),
            Err(_) => false,
        }
    }

    /// Entrega ao consumidor, em ordem, tudo depois do seu cursor. Uma falha
    /// técnica para o consumidor no evento que falhou; uma recusa é
    /// registrada e pulada.
    fn deliver<E>(
        &self,
        consumer: Consumer,
        report: &mut DispatchReport,
        read: impl Fn(u64) -> Result<Vec<(u64, E)>, DeliveryError>,
        react: impl Fn(&E) -> Result<(), Failure>,
    ) {
        loop {
            let Ok(after) = self.store.cursor(consumer) else {
                report.blocked.push(consumer);
                return;
            };
            let Ok(events) = read(after) else {
                report.blocked.push(consumer);
                return;
            };
            if events.is_empty() {
                return;
            }
            let mut last = after;
            for (sequence, event) in &events {
                if *sequence <= last {
                    // Outbox fora de ordem: não arriscar entregar errado.
                    report.blocked.push(consumer);
                    return;
                }
                let recorded = match react(event) {
                    Ok(()) => {
                        report.delivered = report.delivered.saturating_add(1);
                        Ok(())
                    }
                    Err(Failure::Refused(reason)) => {
                        report.refused = report.refused.saturating_add(1);
                        self.store.record_refusal(&Refusal {
                            consumer,
                            sequence: *sequence,
                            reason,
                        })
                    }
                    Err(Failure::Technical) => Err(DeliveryError),
                };
                if recorded.is_err() || self.store.advance(consumer, *sequence).is_err() {
                    report.blocked.push(consumer);
                    return;
                }
                last = *sequence;
            }
        }
    }
}

/// Para onde vão os eventos: os Aggregates que reagem e o que eles leem.
pub struct Targets<'a> {
    pub daily_limits: &'a dyn DailyLimitRepository,
    /// A outbox do Daily Limit, lida pelo Avatar (AV4).
    pub daily_limit_log: &'a dyn DailyLimitEventLog,
    pub categories: &'a dyn SpendingCategoryRepository,
    pub goals: &'a dyn GoalsStorage,
    pub ties: &'a dyn TieStore,
    pub settings: &'a dyn GoalsSettings,
    /// As transações já importadas, lidas pelo `GoalsCatchUp` (PB2).
    pub transactions: &'a dyn ingestion::TransactionRepository,
    pub avatars: &'a dyn ::avatar::AvatarRepository,
    /// As posições de Ingestion, lidas na criação do Wealth (WL5).
    pub positions: &'a dyn ingestion::InvestmentPositionRepository,
    pub wealth: &'a dyn ::wealth::WealthRepository,
}

/// O que as etapas de uma mesma entrega dividem.
struct Round<'a> {
    targets: &'a Targets<'a>,
    /// `None`: a virada do mês ou o dia padrão falhou, e o Goals espera.
    contribution_day: Option<u8>,
    today: Date,
    now: OffsetDateTime,
}

fn read_goals(
    targets: &Targets<'_>,
    after: u64,
) -> Result<Vec<(u64, goals::GoalsEvent)>, DeliveryError> {
    targets
        .goals
        .read_goals_after(after, BATCH)
        .map_err(|_| DeliveryError)
}

fn react_to_ingestion(
    consumer: Consumer,
    event: &IngestionEvent,
    t: &Targets<'_>,
    default_contribution_day: u8,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), Failure> {
    let for_daily_limit = || match translate(event) {
        Err(_) => Err(Failure::Refused(RefusalReason::Translation)),
        Ok(input) => Ok(input),
    };
    match consumer {
        Consumer::Goals => match translate_for_goals(event)? {
            Some(tx) => react_goals(t.goals, t.ties, &tx, default_contribution_day, now),
            None => match translate_position_for_goals(event) {
                Some(position) => react_groups(t.goals, &position, today, now),
                None => Ok(()),
            },
        },
        Consumer::DailyLimit => match for_daily_limit()? {
            None => Ok(()),
            Some(input) => react_daily_limit(t.daily_limits, &input, today, now),
        },
        Consumer::SpendingCategory => match for_daily_limit()? {
            None => Ok(()),
            Some(input) => react_spending_category(t.categories, &input, today, now),
        },
        Consumer::Wealth => match translate_for_wealth(event)? {
            None => Ok(()),
            Some((reading, occurred_on)) => react_wealth(t.wealth, &reading, occurred_on, now),
        },
        // Não leem os eventos de Ingestion (GW3).
        Consumer::DailyLimitFromGoals
        | Consumer::GoalsCatchUp
        | Consumer::AvatarFromDailyLimit
        | Consumer::AvatarFromGoals => Ok(()),
    }
}

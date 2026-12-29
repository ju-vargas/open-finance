//! A sincronização na interface: uma de cada vez, fora da linha da tela,
//! com mensagens por erro (UI9, UI10, UI11).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Barrier, Mutex};

use adapters::SystemClock;
use app::{App, AppError, Clock, ConnectionId, OpenFinanceConnector, SyncSummary};
use credentials::CredentialSecret;
use ingestion::{OpenFinanceSource, SourceError, SourceSnapshot};
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};
use ui::sync::{SyncGate, SyncOutcome, Trigger, error_message, run_sync, summary_text};

const ITEM: &str = "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10";

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        date!(2026 - 12 - 20)
    }
    fn now(&self) -> OffsetDateTime {
        datetime!(2026-12-20 15:00 UTC)
    }
}

struct Fixed(Result<SourceSnapshot, SourceError>);

impl OpenFinanceSource for Fixed {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        self.0.clone()
    }
}

struct Connector(Result<SourceSnapshot, SourceError>);

impl OpenFinanceConnector for Connector {
    fn source<'a>(
        &'a self,
        _: &'a CredentialSecret,
        _: &'a [ConnectionId],
        _: Date,
    ) -> Box<dyn OpenFinanceSource + 'a> {
        Box::new(Fixed(self.0.clone()))
    }
}

fn ok() -> Connector {
    Connector(Ok(SourceSnapshot::default()))
}

fn ready_app() -> App<FixedClock> {
    let app = App::in_memory(FixedClock);
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    app.set_open_finance_connections(&[ITEM]).unwrap();
    app
}

fn assert_send_sync<T: Send + Sync + 'static>() {}

#[test]
fn the_app_can_be_shared_with_a_worker_thread() {
    assert_send_sync::<App<SystemClock>>();
    assert_send_sync::<SyncGate>();
}

#[test]
fn a_configured_app_syncs() {
    let app = ready_app();
    let gate = Arc::new(SyncGate::default());
    for trigger in [Trigger::Automatic, Trigger::Manual] {
        assert!(matches!(
            run_sync(&app, &gate, &ok(), trigger),
            SyncOutcome::Done(_)
        ));
    }
}

#[test]
fn without_the_credential_the_automatic_sync_does_not_try() {
    let app = App::in_memory(FixedClock);
    app.set_open_finance_connections(&[ITEM]).unwrap();
    let gate = Arc::new(SyncGate::default());
    assert!(matches!(
        run_sync(&app, &gate, &ok(), Trigger::Automatic),
        SyncOutcome::NotConfigured
    ));
    // O botão tenta e mostra o erro.
    assert!(matches!(
        run_sync(&app, &gate, &ok(), Trigger::Manual),
        SyncOutcome::Failed(AppError::CredentialMissing)
    ));
}

#[test]
fn source_errors_become_failures() {
    let cases = [
        (SourceError::ConnectionExpired, AppError::ConnectionExpired),
        (SourceError::Unauthorized, AppError::SourceUnauthorized),
        (SourceError::Unavailable, AppError::SourceUnavailable),
        (
            SourceError::InvalidResponse,
            AppError::SourceInvalidResponse,
        ),
    ];
    for (source, expected) in cases {
        let gate = Arc::new(SyncGate::default());
        match run_sync(
            &ready_app(),
            &gate,
            &Connector(Err(source)),
            Trigger::Manual,
        ) {
            SyncOutcome::Failed(e) => assert_eq!(e, expected),
            _ => panic!("não falhou"),
        }
    }
}

#[test]
fn no_connections_is_a_failure() {
    let app = App::in_memory(FixedClock);
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    let gate = Arc::new(SyncGate::default());
    assert!(matches!(
        run_sync(&app, &gate, &ok(), Trigger::Automatic),
        SyncOutcome::Failed(AppError::NoConnections)
    ));
}

#[test]
fn only_one_of_many_simultaneous_starts_gets_through() {
    let gate = Arc::new(SyncGate::default());
    let before = Arc::new(Barrier::new(8));
    let after = Arc::new(Barrier::new(8));
    let (tx, rx) = channel();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let gate = gate.clone();
            let before = before.clone();
            let after = after.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                before.wait();
                let ticket = gate.try_start();
                tx.send(ticket.is_some()).unwrap();
                // Quem passou segura o portão até todos terem tentado.
                after.wait();
                drop(ticket);
            })
        })
        .collect();
    drop(tx);
    let started = rx.iter().filter(|s| *s).count();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(started, 1);
    assert!(gate.try_start().is_some());
}

/// Uma fonte que só responde quando o teste mandar.
struct Waiting {
    entered: Mutex<Sender<()>>,
    release: Mutex<Receiver<()>>,
}

impl OpenFinanceSource for Waiting {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        self.entered.lock().unwrap().send(()).unwrap();
        self.release.lock().unwrap().recv().unwrap();
        Err(SourceError::Unavailable)
    }
}

struct WaitingConnector(Waiting);

impl OpenFinanceConnector for WaitingConnector {
    fn source<'a>(
        &'a self,
        _: &'a CredentialSecret,
        _: &'a [ConnectionId],
        _: Date,
    ) -> Box<dyn OpenFinanceSource + 'a> {
        Box::new(Fixed2(&self.0))
    }
}

struct Fixed2<'a>(&'a Waiting);

impl OpenFinanceSource for Fixed2<'_> {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        self.0.fetch()
    }
}

#[test]
fn a_second_sync_while_one_runs_is_told_it_is_busy_and_a_failure_reopens_the_gate() {
    let app = Arc::new(ready_app());
    let gate = Arc::new(SyncGate::default());
    let (entered_tx, entered_rx) = channel();
    let (release_tx, release_rx) = channel();
    let connector = WaitingConnector(Waiting {
        entered: Mutex::new(entered_tx),
        release: Mutex::new(release_rx),
    });
    let first = {
        let app = app.clone();
        let gate = gate.clone();
        std::thread::spawn(move || run_sync(&*app, &gate, &connector, Trigger::Manual))
    };
    entered_rx.recv().unwrap();
    assert!(matches!(
        run_sync(&*app, &gate, &ok(), Trigger::Manual),
        SyncOutcome::Busy
    ));
    release_tx.send(()).unwrap();
    assert!(matches!(
        first.join().unwrap(),
        SyncOutcome::Failed(AppError::SourceUnavailable)
    ));
    // A falha não deixou o portão fechado.
    assert!(matches!(
        run_sync(&*app, &gate, &ok(), Trigger::Manual),
        SyncOutcome::Done(_)
    ));
}

#[test]
fn each_error_has_its_own_message() {
    let all = [
        AppError::SourceUnavailable,
        AppError::SourceUnauthorized,
        AppError::SourceInvalidResponse,
        AppError::StorageUnavailable,
        AppError::InvalidCredential,
        AppError::KeychainUnavailable,
        AppError::CredentialMissing,
        AppError::InvalidConnection,
        AppError::NoConnections,
        AppError::ConnectionExpired,
        AppError::InvalidExpense,
        AppError::InvalidIncome,
        AppError::InvalidWalletAmount,
        AppError::UnknownIncome,
        AppError::InvalidSavingsBox,
        AppError::InvalidFixedBill,
        AppError::UnknownSavingsBox,
        AppError::UnknownFixedBill,
        AppError::InvalidYield,
        AppError::DuplicateId,
        AppError::UnknownTie,
        AppError::TieChoiceRefused,
        AppError::InvalidContributionDay,
        AppError::InvalidSuggestion,
    ];
    let mut seen = std::collections::BTreeSet::new();
    for e in all {
        assert!(!error_message(e).is_empty());
        assert!(seen.insert(error_message(e)), "mensagem repetida");
    }
    assert!(error_message(AppError::ConnectionExpired).contains("Meu Pluggy"));
    assert!(error_message(AppError::SourceUnauthorized).contains("180 dias"));
    assert!(error_message(AppError::NoConnections).contains("conexões"));
    assert!(error_message(AppError::SourceUnavailable).contains("mais tarde"));
    assert_ne!(
        error_message(AppError::ConnectionExpired),
        error_message(AppError::SourceUnauthorized)
    );
}

#[test]
fn the_summary_shows_only_counts() {
    let summary = SyncSummary {
        imported: 12,
        duplicates: 3,
        reclassified: 1,
        rejected: 0,
    };
    assert_eq!(
        summary_text(&summary),
        "12 importadas, 3 já existiam, 1 reclassificada, 0 recusadas"
    );
    let one = SyncSummary {
        imported: 1,
        duplicates: 1,
        reclassified: 2,
        rejected: 1,
    };
    assert_eq!(
        summary_text(&one),
        "1 importada, 1 já existia, 2 reclassificadas, 1 recusada"
    );
}

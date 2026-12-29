//! Sincronização com o segredo do cofre e as conexões do Meu Pluggy (PL1, PL2).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Mutex;

use app::{App, AppError, ConnectionId, CredentialProvider, OpenFinanceConnector};
use common::*;
use credentials::CredentialSecret;
use ingestion::{OpenFinanceSource, SourceError, SourceSnapshot};
use rust_decimal_macros::dec;
use time::Date;

const ITEM_A: &str = "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10";
const ITEM_B: &str = "7c2e4b91-1d3a-4f5e-8b6c-9e0a1b2c3d4e";

/// Client ID, Client Secret, conexões e a data que o adaptador recebeu.
type Seen = (String, String, Vec<String>, Date);

/// O que o adaptador recebeu, para os testes conferirem.
#[derive(Default)]
struct FakeConnector {
    seen: Mutex<Option<Seen>>,
    result: Mutex<Option<Result<SourceSnapshot, SourceError>>>,
}

struct Fixed(Result<SourceSnapshot, SourceError>);

impl OpenFinanceSource for Fixed {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        self.0.clone()
    }
}

impl OpenFinanceConnector for FakeConnector {
    fn source<'a>(
        &'a self,
        secret: &'a CredentialSecret,
        connections: &'a [ConnectionId],
        today: Date,
    ) -> Box<dyn OpenFinanceSource + 'a> {
        let (id, key) = secret.open_finance_parts();
        *self.seen.lock().unwrap() = Some((
            id.to_owned(),
            key.to_owned(),
            connections.iter().map(|c| c.as_str().to_owned()).collect(),
            today,
        ));
        let result = self
            .result
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| Ok(SourceSnapshot::default()));
        Box::new(Fixed(result))
    }
}

fn ready_app() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    app.set_open_finance_connections(&[ITEM_A]).unwrap();
    app
}

#[test]
fn conexoes_comecam_vazias_e_sao_guardadas() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert!(app.open_finance_connections().unwrap().is_empty());
    app.set_open_finance_connections(&[ITEM_A, ITEM_B]).unwrap();
    assert_eq!(
        app.open_finance_connections().unwrap(),
        vec![ITEM_A, ITEM_B]
    );
}

#[test]
fn conexao_e_normalizada_e_repetida_sai() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let upper = ITEM_A.to_uppercase();
    let padded = format!("  {ITEM_A} ");
    app.set_open_finance_connections(&[&upper, &padded])
        .unwrap();
    assert_eq!(app.open_finance_connections().unwrap(), vec![ITEM_A]);
}

#[test]
fn conexao_invalida_e_recusada_sem_mudar_as_guardadas() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.set_open_finance_connections(&[ITEM_A]).unwrap();
    for bad in [
        "",
        "abc",
        "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b1",
        "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b1g",
        "0f6d8a52+6b1e-4c8e-9a43-2a1d7c9e5b10",
        "../items/0f6d8a52-6b1e-4c8e-9a43-2a1d",
    ] {
        assert_eq!(
            app.set_open_finance_connections(&[ITEM_B, bad])
                .unwrap_err(),
            AppError::InvalidConnection,
            "{bad:?}"
        );
    }
    assert_eq!(app.open_finance_connections().unwrap(), vec![ITEM_A]);
}

#[test]
fn no_maximo_20_conexoes() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let ids: Vec<String> = (0..21)
        .map(|i| format!("00000000-0000-4000-8000-{i:012}"))
        .collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    assert_eq!(
        app.set_open_finance_connections(&refs).unwrap_err(),
        AppError::InvalidConnection
    );
    app.set_open_finance_connections(&refs[..20]).unwrap();
    assert_eq!(app.open_finance_connections().unwrap().len(), 20);
}

#[test]
fn sincronizar_sem_credencial() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.set_open_finance_connections(&[ITEM_A]).unwrap();
    let connector = FakeConnector::default();
    assert_eq!(
        app.sync_open_finance_now(&connector).unwrap_err(),
        AppError::CredentialMissing
    );
    assert!(connector.seen.lock().unwrap().is_none());
}

#[test]
fn sincronizar_sem_conexoes() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    let connector = FakeConnector::default();
    assert_eq!(
        app.sync_open_finance_now(&connector).unwrap_err(),
        AppError::NoConnections
    );
    assert!(connector.seen.lock().unwrap().is_none());
}

#[test]
fn sincronizar_entrega_o_segredo_e_as_conexoes_ao_adaptador() {
    let app = ready_app();
    let connector = FakeConnector::default();
    *connector.result.lock().unwrap() = Some(Ok(SourceSnapshot {
        accounts: vec![src_account("a", dec!(1000))],
        ..SourceSnapshot::default()
    }));
    app.sync_open_finance_now(&connector).unwrap();
    let seen = connector.seen.lock().unwrap().clone().unwrap();
    assert_eq!(
        seen,
        (
            "client-123".to_owned(),
            "SEGREDO".to_owned(),
            vec![ITEM_A.to_owned()],
            TODAY
        )
    );
    // O saldo chegou ao Daily Limit.
    assert!(app.today_limit().is_ok());
}

#[test]
fn conexao_vencida_vira_erro_proprio() {
    let app = ready_app();
    let connector = FakeConnector::default();
    *connector.result.lock().unwrap() = Some(Err(SourceError::ConnectionExpired));
    assert_eq!(
        app.sync_open_finance_now(&connector).unwrap_err(),
        AppError::ConnectionExpired
    );
}

#[test]
fn remover_a_credencial_do_open_finance_apaga_as_conexoes() {
    let app = ready_app();
    app.remove_credential(CredentialProvider::OpenFinance)
        .unwrap();
    assert!(app.open_finance_connections().unwrap().is_empty());
}

//! Serviços de credencial para a interface: nunca devolvem o segredo (C3).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use app::{App, AppError, CredentialProvider};
use common::*;

#[test]
fn credencial_comeca_nao_configurada() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let status = app
        .credential_status(CredentialProvider::OpenFinance)
        .unwrap();
    assert!(!status.configured);
    assert_eq!(status.configured_at, None);
}

#[test]
fn configurar_o_pluggy_mostra_so_quando_foi_configurado() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.configure_open_finance("client-123", "SEGREDO").unwrap();
    let status = app
        .credential_status(CredentialProvider::OpenFinance)
        .unwrap();
    assert!(status.configured);
    assert_eq!(
        status.configured_at.as_deref(),
        Some("2026-12-17T13:00:00Z")
    );
    let json = serde_json::to_string(&status).unwrap();
    assert!(!json.contains("SEGREDO") && !json.contains("client-123"));
}

#[test]
fn credencial_invalida_e_recusada() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert_eq!(
        app.configure_open_finance("id", "chave com espaco")
            .unwrap_err(),
        AppError::InvalidCredential
    );
    assert!(
        !app.credential_status(CredentialProvider::OpenFinance)
            .unwrap()
            .configured
    );
}

#[test]
fn remover_a_credencial() {
    let app = App::in_memory(ManualClock::at(TODAY));
    app.configure_open_finance("id", "segredo").unwrap();
    app.remove_credential(CredentialProvider::OpenFinance)
        .unwrap();
    assert!(
        !app.credential_status(CredentialProvider::OpenFinance)
            .unwrap()
            .configured
    );
}

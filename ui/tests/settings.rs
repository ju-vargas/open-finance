//! O status das credenciais e a lista de conexões (UI7, UI8).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use adapters::SystemClock;
use app::CredentialStatusView;
use ui::settings::{configured_label, connection_lines};

fn status(at: Option<&str>) -> CredentialStatusView {
    CredentialStatusView {
        configured: at.is_some(),
        configured_at: at.map(String::from),
    }
}

#[test]
fn the_configuration_date_is_the_date_in_sao_paulo() {
    let clock = SystemClock::new().unwrap();
    // 02h30 UTC do dia 20 ainda é dia 19 em São Paulo.
    assert_eq!(
        configured_label(&status(Some("2026-12-20T02:30:00Z")), &clock),
        "Configurado desde 19/12/2026"
    );
    assert_eq!(
        configured_label(&status(Some("2026-01-05T15:00:00Z")), &clock),
        "Configurado desde 05/01/2026"
    );
}

#[test]
fn an_unconfigured_credential_says_so() {
    let clock = SystemClock::new().unwrap();
    assert_eq!(configured_label(&status(None), &clock), "Não configurado");
}

#[test]
fn an_unreadable_date_still_says_it_is_configured() {
    let clock = SystemClock::new().unwrap();
    assert_eq!(
        configured_label(&status(Some("ontem")), &clock),
        "Configurado"
    );
}

#[test]
fn connection_lines_skip_blanks_and_trim() {
    let text = "  0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10 \n\n\r\n7c2e4b91-1d3a-4f5e-8b6c-9e0a1b2c3d4e\r\n   \n";
    assert_eq!(
        connection_lines(text),
        vec![
            "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10",
            "7c2e4b91-1d3a-4f5e-8b6c-9e0a1b2c3d4e"
        ]
    );
    assert!(connection_lines("").is_empty());
}

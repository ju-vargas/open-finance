//! O status das credenciais e a lista de conexões (UI7, UI8).

use adapters::SystemClock;
use app::CredentialStatusView;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// "Configurado desde DD/MM/AAAA", na data de São Paulo (C3, UI1).
pub fn configured_label(status: &CredentialStatusView, clock: &SystemClock) -> String {
    if !status.configured {
        return "Não configurado".to_owned();
    }
    let date = status
        .configured_at
        .as_deref()
        .and_then(|at| OffsetDateTime::parse(at, &Rfc3339).ok())
        .map(|at| clock.date_at(at));
    match date {
        Some(d) => format!(
            "Configurado desde {:02}/{:02}/{}",
            d.day(),
            u8::from(d.month()),
            d.year()
        ),
        None => "Configurado".to_owned(),
    }
}

/// Um id por linha; linhas vazias não contam.
pub fn connection_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

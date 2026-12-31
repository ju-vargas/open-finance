//! As horas que o banco informa nas transações (HR1): dizem se a data em UTC
//! é a do dia da compra. Nomes, descrições, ids e valores não saem.

use std::collections::BTreeMap;

use ingestion::SourceError;
use time::{Date, Duration, OffsetDateTime};

use super::{PluggySource, TRANSACTION_WINDOW_DAYS, days_before, instant_of, wire};

/// Uma transação perto do dia procurado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeShape {
    pub is_card: bool,
    pub status: &'static str,
    /// `AAAA-MM-DD HH:MM:SS`, em UTC.
    pub utc: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TimeDiagnosis {
    /// De um dia antes a um dia depois, em ordem.
    pub near_day: Vec<TimeShape>,
    /// Na janela inteira, quantas vêm à meia-noite e quantas com hora.
    pub account_times: BTreeMap<&'static str, usize>,
    pub card_times: BTreeMap<&'static str, usize>,
}

/// A meia-noite em UTC é uma data sem hora; 03:00 é a meia-noite em Brasília.
fn time_label(utc: OffsetDateTime) -> &'static str {
    match utc.to_hms() {
        (0, 0, 0) => "00:00:00",
        (3, 0, 0) => "03:00:00",
        _ => "com hora",
    }
}

/// Só estados conhecidos: o texto do banco não sai.
fn status_label(status: &str) -> &'static str {
    match status {
        "POSTED" => "POSTED",
        "PENDING" => "PENDING",
        _ => "OUTRO",
    }
}

fn shown(utc: OffsetDateTime) -> String {
    let (hour, minute, second) = utc.to_hms();
    format!(
        "{:04}-{:02}-{:02} {hour:02}:{minute:02}:{second:02}",
        utc.year(),
        u8::from(utc.month()),
        utc.day()
    )
}

impl PluggySource<'_> {
    pub(super) fn time_diagnosis(&self, day: Date) -> Result<TimeDiagnosis, SourceError> {
        let from = day
            .checked_sub(Duration::DAY)
            .ok_or(SourceError::InvalidResponse)?;
        let to = day
            .checked_add(Duration::DAY)
            .ok_or(SourceError::InvalidResponse)?;
        let key = self.auth()?;
        let date_from = days_before(self.today, TRANSACTION_WINDOW_DAYS)?;
        let mut d = TimeDiagnosis::default();
        for item in self.connections {
            let accounts: Vec<wire::DiagnosisAccount> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            for account in &accounts {
                let is_card = account.kind == "CREDIT";
                let transactions: Vec<wire::DiagnosisTransaction> =
                    self.cursor_pages(&key, &account.id, &date_from)?;
                for t in &transactions {
                    let utc = instant_of(&t.date)?;
                    let times = if is_card {
                        &mut d.card_times
                    } else {
                        &mut d.account_times
                    };
                    let n = times.entry(time_label(utc)).or_default();
                    *n = n.saturating_add(1);
                    if (from..=to).contains(&utc.date()) {
                        d.near_day.push(TimeShape {
                            is_card,
                            status: status_label(&t.status),
                            utc: shown(utc),
                        });
                    }
                }
            }
        }
        d.near_day.sort_by(|a, b| a.utc.cmp(&b.utc));
        Ok(d)
    }
}

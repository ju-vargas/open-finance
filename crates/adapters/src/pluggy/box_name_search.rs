//! Procura os nomes das caixinhas (CX2c) nos investimentos e no extrato da
//! conta. Mostra só contagens e nomes de campos da Pluggy: os nomes
//! procurados, os ids e os valores não saem.

use std::collections::BTreeSet;

use ingestion::SourceError;
use serde_json::Value;

use super::{PluggySource, TRANSACTION_WINDOW_DAYS, days_before, wire};

/// Um nome mais curto acharia qualquer coisa.
pub(super) const MIN_NAME_LEN: usize = 3;
const MAX_FIELD_LEN: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxNameMatch {
    /// A posição do nome na lista passada, a partir de 1.
    pub box_number: usize,
    /// Investimentos com o nome em algum campo de texto.
    pub positions: usize,
    /// Os campos onde o nome apareceu, como `name` ou `metadata.label`.
    pub position_fields: BTreeSet<String>,
    /// Transações das contas (não cartões) com o nome, por sentido.
    pub outflows: usize,
    pub inflows: usize,
    pub transaction_fields: BTreeSet<String>,
}

/// Maiúsculas, sem acentos e com um espaço só entre as palavras.
pub(super) fn normalized(text: &str) -> String {
    let plain: String = text
        .chars()
        .flat_map(char::to_uppercase)
        .map(|c| match c {
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
            'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'Ç' => 'C',
            other => other,
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Só nomes de campo como `descriptionRaw`; outro texto vira "OUTRO".
pub(super) fn field(key: &str) -> &str {
    if !key.is_empty()
        && key.len() <= MAX_FIELD_LEN
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        key
    } else {
        "OUTRO"
    }
}

/// Os campos de texto de `value` que contêm `needle`, pelo caminho.
fn fields_with(value: &Value, needle: &str, path: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if normalized(text).contains(needle) => {
            out.insert(if path.is_empty() {
                "OUTRO".to_owned()
            } else {
                path.to_owned()
            });
        }
        Value::Array(items) => {
            for item in items {
                fields_with(item, needle, path, out);
            }
        }
        Value::Object(map) => {
            for (key, inner) in map {
                let key = field(key);
                let path = if path.is_empty() {
                    key.to_owned()
                } else {
                    format!("{path}.{key}")
                };
                fields_with(inner, needle, &path, out);
            }
        }
        _ => {}
    }
}

pub(super) fn is_outflow(t: &Value) -> bool {
    match t.get("amount") {
        Some(Value::Number(n)) => n.to_string().starts_with('-'),
        _ => false,
    }
}

impl PluggySource<'_> {
    pub(super) fn box_name_search(
        &self,
        names: &[String],
    ) -> Result<Vec<BoxNameMatch>, SourceError> {
        let key = self.auth()?;
        let date_from = days_before(self.today, TRANSACTION_WINDOW_DAYS)?;
        let mut investments: Vec<Value> = Vec::new();
        let mut transactions: Vec<Value> = Vec::new();
        for item in self.connections {
            investments.extend(self.paged::<Value>(
                &key,
                "/investments",
                ("itemId", item.as_str()),
            )?);
            let accounts: Vec<wire::DiagnosisAccount> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            for account in accounts.iter().filter(|a| a.kind != "CREDIT") {
                transactions.extend(self.cursor_pages::<Value>(&key, &account.id, &date_from)?);
            }
        }
        Ok((1..)
            .zip(names)
            .map(|(box_number, name)| {
                let needle = normalized(name);
                let mut m = BoxNameMatch {
                    box_number,
                    positions: 0,
                    position_fields: BTreeSet::new(),
                    outflows: 0,
                    inflows: 0,
                    transaction_fields: BTreeSet::new(),
                };
                if needle.chars().count() < MIN_NAME_LEN {
                    return m;
                }
                for i in &investments {
                    let mut fields = BTreeSet::new();
                    fields_with(i, &needle, "", &mut fields);
                    if !fields.is_empty() {
                        m.positions = m.positions.saturating_add(1);
                        m.position_fields.extend(fields);
                    }
                }
                for t in &transactions {
                    let mut fields = BTreeSet::new();
                    fields_with(t, &needle, "", &mut fields);
                    if fields.is_empty() {
                        continue;
                    }
                    if is_outflow(t) {
                        m.outflows = m.outflows.saturating_add(1);
                    } else {
                        m.inflows = m.inflows.saturating_add(1);
                    }
                    m.transaction_fields.extend(fields);
                }
                m
            })
            .collect())
    }
}

//! Diagnóstico das caixinhas (CX2): como os investimentos e as poupanças
//! chegam, só em contagens, sem valores, ids nem nomes.

use std::collections::BTreeMap;
use std::str::FromStr;

use ingestion::SourceError;
use rust_decimal::Decimal;

use super::{PluggySource, wire};

/// Tamanho máximo de um código da Pluggy mostrado no diagnóstico.
const MAX_CODE_LEN: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionDiagnosis {
    pub investments: usize,
    /// "TIPO / SUBTIPO" com os códigos da Pluggy → quantos.
    pub by_kind: BTreeMap<String, usize>,
    /// Quantos trazem o valor aplicado (`amountOriginal`) como número.
    pub with_amount_original: usize,
    /// Desses, quantos têm o valor aplicado diferente do saldo: o banco
    /// separa o aplicado do rendimento.
    pub amount_original_differs: usize,
    /// "TIPO / SUBTIPO" → quantos têm o valor aplicado diferente do saldo.
    pub amount_original_differs_by_kind: BTreeMap<String, usize>,
    pub savings_accounts: usize,
    /// Renda fixa (CX2b): nomes diferentes, o maior grupo com o mesmo nome e
    /// quantos nomes se repetem. Uma caixinha pode ser um CDB por aplicação.
    pub fixed_income_names: usize,
    pub largest_name_group: usize,
    pub names_with_several_positions: usize,
}

/// Só códigos como `FIXED_INCOME`: qualquer outra coisa vira "OUTRO", para
/// não mostrar um texto livre que o banco tenha posto no campo.
fn code(text: Option<&str>) -> &str {
    match text {
        Some(t)
            if !t.is_empty()
                && t.len() <= MAX_CODE_LEN
                && t.bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') =>
        {
            t
        }
        _ => "OUTRO",
    }
}

fn number(value: Option<&serde_json::Value>) -> Option<Decimal> {
    let value = value?;
    if !value.is_number() {
        return None;
    }
    let text = value.to_string();
    Decimal::from_str(&text)
        .or_else(|_| Decimal::from_scientific(&text))
        .ok()
}

impl PluggySource<'_> {
    pub(super) fn position_diagnosis(&self) -> Result<PositionDiagnosis, SourceError> {
        let key = self.auth()?;
        let mut d = PositionDiagnosis {
            investments: 0,
            by_kind: BTreeMap::new(),
            with_amount_original: 0,
            amount_original_differs: 0,
            amount_original_differs_by_kind: BTreeMap::new(),
            savings_accounts: 0,
            fixed_income_names: 0,
            largest_name_group: 0,
            names_with_several_positions: 0,
        };
        // Os nomes só servem para agrupar, aqui na memória: nunca saem.
        let mut groups: BTreeMap<String, usize> = BTreeMap::new();
        for item in self.connections {
            let accounts: Vec<wire::DiagnosisAccount> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            let savings = accounts
                .iter()
                .filter(|a| a.subtype.as_deref() == Some("SAVINGS_ACCOUNT"))
                .count();
            d.savings_accounts = d.savings_accounts.saturating_add(savings);
            let investments: Vec<wire::DiagnosisInvestment> =
                self.paged(&key, "/investments", ("itemId", item.as_str()))?;
            for i in &investments {
                d.investments = d.investments.saturating_add(1);
                let kind = format!(
                    "{} / {}",
                    code(i.kind.as_deref()),
                    code(i.subtype.as_deref())
                );
                let n = d.by_kind.entry(kind.clone()).or_insert(0);
                *n = n.saturating_add(1);
                if let Some(original) = number(i.amount_original.as_ref()) {
                    d.with_amount_original = d.with_amount_original.saturating_add(1);
                    if number(i.balance.as_ref()) != Some(original) {
                        d.amount_original_differs = d.amount_original_differs.saturating_add(1);
                        let n = d.amount_original_differs_by_kind.entry(kind).or_insert(0);
                        *n = n.saturating_add(1);
                    }
                }
                if i.kind.as_deref() == Some("FIXED_INCOME") {
                    let name = i.name.as_deref().unwrap_or("").trim().to_uppercase();
                    let n = groups.entry(name).or_insert(0);
                    *n = n.saturating_add(1);
                }
            }
        }
        d.fixed_income_names = groups.len();
        d.largest_name_group = groups.values().copied().max().unwrap_or(0);
        d.names_with_several_positions = groups.values().filter(|n| **n > 1).count();
        Ok(d)
    }
}

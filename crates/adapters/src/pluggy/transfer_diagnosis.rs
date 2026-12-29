//! De onde vem o nome de quem mandou uma TED ou um DOC (TD1), e o formato
//! das entradas perto de um dia (TD2). Olha as entradas das contas e mostra
//! só contagens, datas, rótulos e nomes de campos da Pluggy: nomes,
//! documentos, descrições, ids e valores não saem.

use std::collections::{BTreeMap, BTreeSet};

use ingestion::SourceError;
use serde_json::Value;

use super::box_name_search::{MIN_NAME_LEN, field, is_outflow, normalized};
use time::{Date, Duration};

use super::{PluggySource, TRANSACTION_WINDOW_DAYS, date_of, days_before, wire};

/// Transação sem o campo.
const MISSING: &str = "SEM";

/// O que as entradas de um meio (TED ou DOC) trazem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransferFields {
    /// Reconhecidas pelo `paymentData.paymentMethod`.
    pub by_payment_method: usize,
    /// Sem ele, pelo `operationType`.
    pub by_operation_type: usize,
    /// Sem os dois, pela palavra na descrição.
    pub by_description: usize,
    /// Com `paymentData.payer.name` preenchido.
    pub with_payer_name: usize,
    pub payer_name_in_description: usize,
    pub payer_name_in_description_raw: usize,
    pub with_payer_document: usize,
    /// Cada campo de texto preenchido, com quantas entradas o têm.
    pub text_fields: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransferDiagnosis {
    /// Entradas das contas (não cartões) na janela.
    pub inflows: usize,
    /// Os valores de `paymentData.paymentMethod` nas entradas.
    pub payment_methods: BTreeMap<String, usize>,
    /// Os valores de `operationType` nas entradas.
    pub operation_types: BTreeMap<String, usize>,
    pub ted: TransferFields,
    pub doc: TransferFields,
}

/// Uma entrada perto do dia procurado (TD2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InflowShape {
    /// `AAAA-MM-DD`, em UTC.
    pub date: String,
    pub payment_method: String,
    pub operation_type: String,
    pub payer_name: bool,
    pub payer_name_in_description: bool,
    pub payer_document: bool,
    /// O código do banco do pagador, só se forem dígitos.
    pub payer_bank: Option<String>,
    pub text_fields: BTreeSet<String>,
}

/// Código de banco (3 dígitos) ou ISPB (8): nada além de dígitos.
const MAX_BANK_CODE_LEN: usize = 8;

#[derive(Clone, Copy)]
enum Method {
    Ted,
    Doc,
}

impl Method {
    fn of(word: &str) -> Option<Self> {
        match word {
            "TED" => Some(Self::Ted),
            "DOC" => Some(Self::Doc),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Source {
    PaymentMethod,
    OperationType,
    Description,
}

fn text<'a>(t: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(t, |v, key| v.get(key))?
        .as_str()
        .filter(|s| !s.trim().is_empty())
}

fn count(map: &mut BTreeMap<String, usize>, key: &str) {
    let n = map.entry(key.to_owned()).or_default();
    *n = n.saturating_add(1);
}

/// Pelo campo, e a palavra inteira na descrição: "DOCUMENTO" não é DOC.
fn method_of(t: &Value) -> Option<(Method, Source)> {
    if let Some(m) = text(t, &["paymentData", "paymentMethod"]) {
        return Method::of(m).map(|m| (m, Source::PaymentMethod));
    }
    if let Some(m) = text(t, &["operationType"]) {
        return Method::of(m).map(|m| (m, Source::OperationType));
    }
    let description = normalized(text(t, &["description"])?);
    description
        .split(|c: char| !c.is_alphanumeric())
        .find_map(Method::of)
        .map(|m| (m, Source::Description))
}

fn filled_fields(value: &Value, path: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::String(text) if !text.trim().is_empty() => {
            out.insert(if path.is_empty() { "OUTRO" } else { path }.to_owned());
        }
        Value::Array(items) => {
            for item in items {
                filled_fields(item, path, out);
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
                filled_fields(inner, &path, out);
            }
        }
        _ => {}
    }
}

fn payer_name_in(t: &Value, key: &str) -> bool {
    let Some(name) = text(t, &["paymentData", "payer", "name"]).map(normalized) else {
        return false;
    };
    name.chars().count() >= MIN_NAME_LEN
        && text(t, &[key]).is_some_and(|d| normalized(d).contains(&name))
}

fn label(t: &Value, path: &[&str]) -> String {
    text(t, path).map_or(MISSING, field).to_owned()
}

fn bank_code(t: &Value) -> Option<String> {
    ["routingNumber", "routingNumberISPB"]
        .iter()
        .find_map(|key| {
            text(t, &["paymentData", "payer", key])
                .map(str::trim)
                .filter(|c| c.len() <= MAX_BANK_CODE_LEN && c.bytes().all(|b| b.is_ascii_digit()))
                .map(str::to_owned)
        })
}

fn shape(t: &Value, date: Date) -> InflowShape {
    let mut text_fields = BTreeSet::new();
    filled_fields(t, "", &mut text_fields);
    InflowShape {
        date: format!(
            "{:04}-{:02}-{:02}",
            date.year(),
            u8::from(date.month()),
            date.day()
        ),
        payment_method: label(t, &["paymentData", "paymentMethod"]),
        operation_type: label(t, &["operationType"]),
        payer_name: text(t, &["paymentData", "payer", "name"]).is_some(),
        payer_name_in_description: payer_name_in(t, "description"),
        payer_document: text(t, &["paymentData", "payer", "documentNumber", "value"]).is_some(),
        payer_bank: bank_code(t),
        text_fields,
    }
}

fn tally(fields: &mut TransferFields, t: &Value, source: Source) {
    let n = match source {
        Source::PaymentMethod => &mut fields.by_payment_method,
        Source::OperationType => &mut fields.by_operation_type,
        Source::Description => &mut fields.by_description,
    };
    *n = n.saturating_add(1);
    if text(t, &["paymentData", "payer", "name"]).is_some() {
        fields.with_payer_name = fields.with_payer_name.saturating_add(1);
    }
    if payer_name_in(t, "description") {
        fields.payer_name_in_description = fields.payer_name_in_description.saturating_add(1);
    }
    if payer_name_in(t, "descriptionRaw") {
        fields.payer_name_in_description_raw =
            fields.payer_name_in_description_raw.saturating_add(1);
    }
    if text(t, &["paymentData", "payer", "documentNumber", "value"]).is_some() {
        fields.with_payer_document = fields.with_payer_document.saturating_add(1);
    }
    let mut paths = BTreeSet::new();
    filled_fields(t, "", &mut paths);
    for p in &paths {
        count(&mut fields.text_fields, p);
    }
}

impl PluggySource<'_> {
    /// As entradas das contas (não cartões) na janela da sincronização.
    fn account_inflows(&self) -> Result<Vec<Value>, SourceError> {
        let key = self.auth()?;
        let date_from = days_before(self.today, TRANSACTION_WINDOW_DAYS)?;
        let mut inflows = Vec::new();
        for item in self.connections {
            let accounts: Vec<wire::DiagnosisAccount> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            for account in accounts.iter().filter(|a| a.kind != "CREDIT") {
                let transactions: Vec<Value> = self.cursor_pages(&key, &account.id, &date_from)?;
                inflows.extend(transactions.into_iter().filter(|t| !is_outflow(t)));
            }
        }
        Ok(inflows)
    }

    pub(super) fn transfer_diagnosis(&self) -> Result<TransferDiagnosis, SourceError> {
        let mut d = TransferDiagnosis::default();
        for t in &self.account_inflows()? {
            d.inflows = d.inflows.saturating_add(1);
            count(
                &mut d.payment_methods,
                &label(t, &["paymentData", "paymentMethod"]),
            );
            count(&mut d.operation_types, &label(t, &["operationType"]));
            match method_of(t) {
                Some((Method::Ted, source)) => tally(&mut d.ted, t, source),
                Some((Method::Doc, source)) => tally(&mut d.doc, t, source),
                None => {}
            }
        }
        Ok(d)
    }

    /// As entradas de um dia antes a um dia depois de `day`, em ordem de
    /// data: a data em UTC pode cair no dia vizinho.
    pub(super) fn inflows_around(&self, day: Date) -> Result<Vec<InflowShape>, SourceError> {
        let from = day
            .checked_sub(Duration::DAY)
            .ok_or(SourceError::InvalidResponse)?;
        let to = day
            .checked_add(Duration::DAY)
            .ok_or(SourceError::InvalidResponse)?;
        let mut found = Vec::new();
        for t in &self.account_inflows()? {
            let date = date_of(text(t, &["date"]).ok_or(SourceError::InvalidResponse)?)?;
            if (from..=to).contains(&date) {
                found.push((date, shape(t, date)));
            }
        }
        found.sort_by_key(|(date, _)| *date);
        Ok(found.into_iter().map(|(_, s)| s).collect())
    }
}

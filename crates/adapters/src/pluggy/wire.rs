//! O formato das respostas do Pluggy, só com os campos usados. Campos novos
//! da API são ignorados; um campo usado fora do formato recusa a resposta.
//! Valores lidos do texto do JSON direto para decimal (PL5).

use rust_decimal::Decimal;
use serde::de::{Deserializer, Error as _};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AuthRequest<'a> {
    pub client_id: &'a str,
    pub client_secret: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AuthResponse {
    pub api_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Item {
    pub status: String,
    pub execution_status: String,
    /// Quando a Pluggy leu o banco (EX3), sem conferência: um valor fora do
    /// formato não recusa a sincronização.
    #[serde(default)]
    pub last_updated_at: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Page<T> {
    pub results: Vec<T>,
    pub total_pages: u32,
}

#[derive(Deserialize)]
pub(super) struct CursorPage<T> {
    pub results: Vec<T>,
    pub next: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Account {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub subtype: Option<String>,
    pub name: String,
    #[serde(deserialize_with = "decimal")]
    pub balance: Decimal,
    pub currency_code: String,
    #[serde(default)]
    pub tax_number: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Transaction {
    pub id: String,
    pub date: String,
    pub description: String,
    #[serde(deserialize_with = "decimal")]
    pub amount: Decimal,
    #[serde(default, deserialize_with = "optional_decimal")]
    pub amount_in_account_currency: Option<Decimal>,
    pub currency_code: String,
    #[serde(default)]
    pub category: Option<String>,
    pub status: String,
    #[serde(default)]
    pub payment_data: Option<PaymentData>,
}

// ---------- só para o diagnóstico da fatura (CB1) ----------
// Tipos à parte: um campo fora do formato aqui não recusa a sincronização.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiagnosisAccount {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(deserialize_with = "decimal")]
    pub balance: Decimal,
    #[serde(default)]
    pub credit_data: Option<CreditData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreditData {
    #[serde(default, deserialize_with = "optional_decimal")]
    pub credit_limit: Option<Decimal>,
    #[serde(default, deserialize_with = "optional_decimal")]
    pub available_credit_limit: Option<Decimal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiagnosisTransaction {
    pub date: String,
    #[serde(deserialize_with = "decimal")]
    pub amount: Decimal,
    #[serde(default, deserialize_with = "optional_decimal")]
    pub amount_in_account_currency: Option<Decimal>,
    pub status: String,
    #[serde(default)]
    pub credit_card_metadata: Option<CreditCardMetadata>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CreditCardMetadata {
    #[serde(default)]
    pub bill_id: Option<String>,
    #[serde(default)]
    pub total_installments: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Bill {
    pub id: String,
    pub due_date: String,
    #[serde(deserialize_with = "decimal")]
    pub total_amount: Decimal,
}

#[derive(Deserialize)]
pub(super) struct PaymentData {
    #[serde(default)]
    pub payer: Option<Party>,
    #[serde(default)]
    pub receiver: Option<Party>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Party {
    #[serde(default)]
    pub document_number: Option<Document>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Document {
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Investment {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default, deserialize_with = "optional_decimal")]
    pub quantity: Option<Decimal>,
    #[serde(deserialize_with = "decimal")]
    pub balance: Decimal,
    /// O valor aplicado (CX6).
    #[serde(default, deserialize_with = "optional_decimal")]
    pub amount_original: Option<Decimal>,
    /// O tipo e o subtipo (AC2), sem conferência: um valor que não é texto
    /// não recusa a posição.
    #[serde(default, rename = "type")]
    pub kind: Option<serde_json::Value>,
    #[serde(default)]
    pub subtype: Option<serde_json::Value>,
    pub currency_code: String,
}

/// Só para o diagnóstico das caixinhas (CX2): tipo, subtipo e se o valor
/// aplicado vem. Um campo fora do formato não recusa nada.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct DiagnosisInvestment {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(default)]
    pub balance: Option<serde_json::Value>,
    #[serde(default)]
    pub amount_original: Option<serde_json::Value>,
}

/// Um número JSON, pelo seu texto. Texto entre aspas, `null` e afins são recusados.
fn parse_number(text: &str) -> Option<Decimal> {
    let first = text.chars().next()?;
    if first != '-' && !first.is_ascii_digit() {
        return None;
    }
    if text.contains(['e', 'E']) {
        Decimal::from_scientific(text).ok()
    } else {
        Decimal::from_str_exact(text).ok()
    }
}

fn decimal<'de, D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
    let raw = Box::<RawValue>::deserialize(d)?;
    parse_number(raw.get()).ok_or_else(|| D::Error::custom("número inválido"))
}

fn optional_decimal<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decimal>, D::Error> {
    match Option::<Box<RawValue>>::deserialize(d)? {
        None => Ok(None),
        Some(raw) => parse_number(raw.get())
            .map(Some)
            .ok_or_else(|| D::Error::custom("número inválido")),
    }
}

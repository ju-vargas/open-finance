//! A fonte do Open Finance pelo Meu Pluggy (I8, PL1-PL5).
//!
//! Uma sincronização: troca a credencial por uma chave temporária, confere o
//! estado de todas as conexões, e só então lê contas, cartões, transações e
//! posições. Os valores chegam com o sinal do domínio (I4b).

mod billing_cycle_diagnosis;
mod box_name_search;
mod diagnosis;
mod http;
mod position_diagnosis;
mod time_diagnosis;
mod transfer_diagnosis;
mod wire;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use app::{ConnectionId, OpenFinanceConnector};
use credentials::CredentialSecret;
use ingestion::{
    AccountKind, AssetClass, BillingCycle, OpenFinanceSource, SourceAccount, SourceCard,
    SourceError, SourceInstallment, SourcePosition, SourceSnapshot, SourceTransaction,
};
use rust_decimal::Decimal;
use serde::de::DeserializeOwned;
use time::format_description::well_known::Rfc3339;
use time::{Date, Duration, OffsetDateTime, Time, UtcOffset};
use zeroize::Zeroizing;

use crate::clock::SystemClock;

pub use billing_cycle_diagnosis::{BillMatch, BillingCycleDiagnosis};
pub use box_name_search::BoxNameMatch;
pub use diagnosis::CardDiagnosis;
use http::{Http, Reply};
pub use position_diagnosis::PositionDiagnosis;
pub use time_diagnosis::{TimeDiagnosis, TimeShape};
pub use transfer_diagnosis::{InflowShape, TransferDiagnosis, TransferFields};

/// Janela das transações (SL2): o mês anterior inteiro, para achar as partes
/// do salário (SL1), os pares (I3) e os atrasados.
const TRANSACTION_WINDOW_DAYS: i64 = 90;
/// Páginas por lista (PL5).
const MAX_PAGES: u32 = 100;

/// Monta a fonte do Pluggy para uma sincronização.
pub struct PluggyConnector {
    http: Http,
}

/// Endereço de teste recusado: só `http://127.0.0.1:<porta>` ou
/// `http://localhost:<porta>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidBaseUrl;

impl PluggyConnector {
    /// O Pluggy de verdade: `https://api.pluggy.ai`.
    pub fn new() -> Self {
        Self {
            http: Http::production(),
        }
    }

    /// Um servidor local, para os testes. Nada além de um endereço de loopback
    /// é aceito: o app de verdade só fala com o Pluggy por https.
    pub fn with_loopback(base: &str) -> Result<Self, InvalidBaseUrl> {
        let rest = base.strip_prefix("http://").ok_or(InvalidBaseUrl)?;
        let (host, port) = rest.split_once(':').ok_or(InvalidBaseUrl)?;
        let port_ok = !port.is_empty()
            && port.len() <= 5
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|p| p > 0);
        if !matches!(host, "127.0.0.1" | "localhost") || !port_ok {
            return Err(InvalidBaseUrl);
        }
        Ok(Self {
            http: Http::loopback(base.to_owned()),
        })
    }
}

impl PluggyConnector {
    /// Mede a fatura de cada cartão (CB1). Só para o teste manual: não é
    /// usado pela sincronização e não grava nada.
    pub fn card_diagnosis(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
    ) -> Result<Vec<CardDiagnosis>, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .card_diagnosis()
    }

    /// Compara o ciclo informado com as faturas do banco (BC2). Só para o
    /// teste manual: não é usado pela sincronização e não grava nada.
    pub fn billing_cycle_diagnosis(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
        cycle: BillingCycle,
    ) -> Result<Vec<BillingCycleDiagnosis>, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .billing_cycle_diagnosis(cycle)
    }

    /// Como as caixinhas chegam (CX2). Só para o teste manual: não é usado
    /// pela sincronização e não grava nada.
    pub fn position_diagnosis(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
    ) -> Result<PositionDiagnosis, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .position_diagnosis()
    }

    /// Procura os nomes das caixinhas (CX2c). Só para o teste manual: não é
    /// usado pela sincronização e não grava nada.
    pub fn box_name_search(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
        names: &[String],
    ) -> Result<Vec<BoxNameMatch>, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .box_name_search(names)
    }

    /// De onde vem o nome de quem mandou uma TED ou um DOC (TD1). Só para o
    /// teste manual: não é usado pela sincronização e não grava nada.
    pub fn transfer_diagnosis(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
    ) -> Result<TransferDiagnosis, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .transfer_diagnosis()
    }

    /// O formato das entradas perto de um dia (TD2). Só para o teste manual.
    pub fn inflows_around(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
        day: Date,
    ) -> Result<Vec<InflowShape>, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .inflows_around(day)
    }

    /// As horas que o banco informa nas transações (HR1). Só para o teste
    /// manual: não é usado pela sincronização e não grava nada.
    pub fn time_diagnosis(
        &self,
        secret: &CredentialSecret,
        connections: &[ConnectionId],
        today: Date,
        day: Date,
    ) -> Result<TimeDiagnosis, SourceError> {
        PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        }
        .time_diagnosis(day)
    }
}

impl Default for PluggyConnector {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for PluggyConnector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluggyConnector").finish_non_exhaustive()
    }
}

impl OpenFinanceConnector for PluggyConnector {
    fn source<'a>(
        &'a self,
        secret: &'a CredentialSecret,
        connections: &'a [ConnectionId],
        today: Date,
    ) -> Box<dyn OpenFinanceSource + 'a> {
        Box::new(PluggySource {
            http: &self.http,
            secret,
            connections,
            today,
        })
    }
}

struct PluggySource<'a> {
    http: &'a Http,
    secret: &'a CredentialSecret,
    connections: &'a [ConnectionId],
    today: Date,
}

/// O que o estado de uma conexão permite ler (PL2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemState {
    Complete,
    /// Atualização parcial: as posições não são tocadas.
    Partial,
}

fn item_state(item: &wire::Item) -> Result<ItemState, SourceError> {
    match (item.status.as_str(), item.execution_status.as_str()) {
        ("UPDATED", "SUCCESS") => Ok(ItemState::Complete),
        ("UPDATED", "PARTIAL_SUCCESS") => Ok(ItemState::Partial),
        ("LOGIN_ERROR" | "WAITING_USER_INPUT" | "WAITING_USER_ACTION", _) => {
            Err(SourceError::ConnectionExpired)
        }
        _ => Err(SourceError::Unavailable),
    }
}

/// Quando a Pluggy leu o banco (EX3).
fn read_at(item: &wire::Item) -> Option<OffsetDateTime> {
    let text = item.last_updated_at.as_ref()?.as_str()?;
    OffsetDateTime::parse(text, &Rfc3339).ok()
}

fn parse<T: DeserializeOwned>(body: &[u8]) -> Result<T, SourceError> {
    serde_json::from_slice(body).map_err(|_| SourceError::InvalidResponse)
}

/// O valor de `after` no `next` da resposta. O resto do `next` é ignorado:
/// o próximo pedido vai ao endereço fixo (PL5).
fn after_cursor(next: &str) -> Option<String> {
    let (_, query) = next.split_once('?')?;
    let value = query.split('&').find_map(|kv| kv.strip_prefix("after="))?;
    let decoded = percent_encoding::percent_decode_str(value)
        .decode_utf8()
        .ok()?
        .into_owned();
    (!decoded.is_empty()).then_some(decoded)
}

/// O dia `days` dias antes de `today`, no formato `AAAA-MM-DD` da API.
fn days_before(today: Date, days: i64) -> Result<String, SourceError> {
    let date = today
        .checked_sub(Duration::days(days))
        .ok_or(SourceError::InvalidResponse)?;
    Ok(format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    ))
}

fn instant_of(text: &str) -> Result<OffsetDateTime, SourceError> {
    Ok(OffsetDateTime::parse(text, &Rfc3339)
        .map_err(|_| SourceError::InvalidResponse)?
        .to_offset(UtcOffset::UTC))
}

/// Uma data sem hora, como o vencimento da fatura: a data em UTC.
fn date_of(text: &str) -> Result<Date, SourceError> {
    Ok(instant_of(text)?.date())
}

/// O dia de uma transação em São Paulo (HR2). À meia-noite em UTC, o banco
/// mandou só o dia, e vale a data como veio.
fn transaction_date(text: &str) -> Result<Date, SourceError> {
    let instant = instant_of(text)?;
    if instant.time() == Time::MIDNIGHT {
        return Ok(instant.date());
    }
    // O fuso já foi conferido ao abrir o app; sem ele, melhor não importar.
    let clock = SystemClock::new().map_err(|_| SourceError::Unavailable)?;
    Ok(clock.date_at(instant))
}

/// O `balance` de um cartão é o limite usado: tira as parcelas futuras,
/// sem deixar a fatura negativa (CB2).
fn open_bill(balance: Decimal, future_installments: Decimal) -> Result<Decimal, SourceError> {
    let bill = balance
        .checked_sub(future_installments)
        .ok_or(SourceError::InvalidResponse)?;
    Ok(bill.max(Decimal::ZERO))
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// A contraparte: quem recebeu, numa saída; quem pagou, numa entrada.
fn counterparty(payment: Option<&wire::PaymentData>, outflow: bool) -> Option<&wire::Party> {
    let payment = payment?;
    if outflow {
        payment.receiver.as_ref()
    } else {
        payment.payer.as_ref()
    }
}

/// A contraparte é a própria usuária? Compara o CPF ou CNPJ, só na memória (PL4).
fn counterparty_is_self(party: Option<&wire::Party>, owner: Option<&str>) -> Option<bool> {
    let owner = digits(owner?);
    let party = party?;
    let document = digits(party.document_number.as_ref()?.value.as_deref()?);
    if owner.is_empty() || document.is_empty() {
        return None;
    }
    Some(owner == document)
}

/// As parcelas futuras de um cartão e a soma delas no sinal da Pluggy.
#[derive(Default)]
struct FutureInstallments {
    total: Decimal,
    list: Vec<SourceInstallment>,
}

impl FutureInstallments {
    fn push(
        &mut self,
        t: wire::Transaction,
        date: Date,
        holder: &Holder<'_>,
    ) -> Result<(), SourceError> {
        let (amount, currency) = in_account_currency(
            t.amount_in_account_currency,
            t.amount,
            t.currency_code,
            holder,
        );
        self.total = self
            .total
            .checked_add(amount)
            .ok_or(SourceError::InvalidResponse)?;
        self.list.push(SourceInstallment {
            date,
            // Compra positiva na Pluggy, saída negativa no domínio (I4b).
            amount: Decimal::ZERO
                .checked_sub(amount)
                .ok_or(SourceError::InvalidResponse)?,
            currency,
            description: t.description,
            category: t.category,
        });
        Ok(())
    }
}

/// O valor na moeda da conta, quando a Pluggy o informa (PL3).
fn in_account_currency(
    converted: Option<Decimal>,
    amount: Decimal,
    currency: String,
    holder: &Holder<'_>,
) -> (Decimal, String) {
    match converted {
        Some(value) => (value, holder.currency.to_owned()),
        None => (amount, currency),
    }
}

/// Uma conta de onde vêm transações.
struct Holder<'a> {
    id: &'a str,
    is_card: bool,
    currency: &'a str,
    tax_number: Option<&'a str>,
}

/// Lançadas, e as pendentes do cartão com data até hoje (PP1). Uma pendente
/// de conta pode ser um agendamento; uma pendente futura do cartão é parcela.
fn to_source_transaction(
    t: wire::Transaction,
    date: Date,
    holder: &Holder<'_>,
    today: Date,
) -> Result<Option<SourceTransaction>, SourceError> {
    let imported = match t.status.as_str() {
        "POSTED" => true,
        "PENDING" => holder.is_card && date <= today,
        _ => false,
    };
    if !imported {
        return Ok(None);
    }
    let (amount, currency) = in_account_currency(
        t.amount_in_account_currency,
        t.amount,
        t.currency_code,
        holder,
    );
    let amount = if holder.is_card {
        Decimal::ZERO
            .checked_sub(amount)
            .ok_or(SourceError::InvalidResponse)?
    } else {
        amount
    };
    let party = counterparty(t.payment_data.as_ref(), amount.is_sign_negative());
    let counterparty_is_self = counterparty_is_self(party, holder.tax_number);
    // Conferido pelo Ingestion (CP1).
    let counterparty_name = party.and_then(|p| p.name.clone());
    let (account_id, card_id) = if holder.is_card {
        (None, Some(holder.id.to_owned()))
    } else {
        (Some(holder.id.to_owned()), None)
    };
    Ok(Some(SourceTransaction {
        id: t.id,
        account_id,
        card_id,
        date,
        amount,
        currency,
        description: t.description,
        category: t.category,
        counterparty_is_self,
        counterparty_name,
    }))
}

/// A classe, só pelos códigos da Pluggy (AC2): `None` sem o tipo.
fn asset_class(i: &wire::Investment) -> Option<AssetClass> {
    let kind = i.kind.as_ref()?.as_str()?;
    let subtype = i.subtype.as_ref().and_then(|s| s.as_str());
    Some(match (kind, subtype) {
        ("FIXED_INCOME", _) => AssetClass::FixedIncome,
        ("EQUITY", Some("STOCK")) => AssetClass::Stock,
        ("EQUITY", Some("REAL_ESTATE_FUND")) => AssetClass::RealEstateFund,
        _ => AssetClass::Other,
    })
}

fn account_kind(subtype: Option<&str>) -> AccountKind {
    match subtype {
        Some("CHECKING_ACCOUNT") => AccountKind::Checking,
        Some("SAVINGS_ACCOUNT") => AccountKind::Savings,
        _ => AccountKind::Other,
    }
}

impl PluggySource<'_> {
    fn auth(&self) -> Result<Zeroizing<String>, SourceError> {
        let (client_id, client_secret) = self.secret.open_finance_parts();
        let body = Zeroizing::new(
            serde_json::to_vec(&wire::AuthRequest {
                client_id,
                client_secret,
            })
            .map_err(|_| SourceError::Unauthorized)?,
        );
        let reply = self.http.post_json("/auth", &body).body()?;
        let response: wire::AuthResponse = parse(&reply)?;
        let key = Zeroizing::new(response.api_key);
        if key.is_empty() {
            return Err(SourceError::InvalidResponse);
        }
        Ok(key)
    }

    fn item(
        &self,
        key: &str,
        id: &ConnectionId,
    ) -> Result<(ItemState, Option<OffsetDateTime>), SourceError> {
        // O id já é um UUID validado (PL1): não vira outro caminho.
        match self.http.get(&format!("/items/{}", id.as_str()), &[], key) {
            Reply::Ok(body) => {
                let item: wire::Item = parse(&body)?;
                Ok((item_state(&item)?, read_at(&item)))
            }
            Reply::NotFound => Err(SourceError::ConnectionExpired),
            Reply::Failed(e) => Err(e),
        }
    }

    /// Lista paginada por número de página (contas, investimentos e faturas),
    /// filtrada por um parâmetro (`itemId` ou `accountId`).
    fn paged<T: DeserializeOwned>(
        &self,
        key: &str,
        path: &str,
        (filter, value): (&str, &str),
    ) -> Result<Vec<T>, SourceError> {
        let mut out = Vec::new();
        let mut page: u32 = 1;
        loop {
            let page_text = page.to_string();
            let mut query = vec![(filter, value)];
            if page > 1 {
                query.push(("page", &page_text));
            }
            let body = self.http.get(path, &query, key).body()?;
            let parsed: wire::Page<T> = parse(&body)?;
            if parsed.total_pages > MAX_PAGES {
                return Err(SourceError::InvalidResponse);
            }
            out.extend(parsed.results);
            if page >= parsed.total_pages {
                return Ok(out);
            }
            page = page.checked_add(1).ok_or(SourceError::InvalidResponse)?;
        }
    }

    /// Transações de uma conta, pelo cursor do `/v2/transactions`.
    /// Devolve as pendentes com data depois de hoje: num cartão, as parcelas
    /// futuras, que não entram na fatura em aberto (CB2, PI1).
    fn transactions(
        &self,
        key: &str,
        holder: &Holder<'_>,
        date_from: &str,
        out: &mut SourceSnapshot,
    ) -> Result<FutureInstallments, SourceError> {
        let raw: Vec<wire::Transaction> = self.cursor_pages(key, holder.id, date_from)?;
        let mut future = FutureInstallments::default();
        for t in raw {
            let date = transaction_date(&t.date)?;
            let former_date = date_of(&t.date)?;
            if t.status == "PENDING" && date > self.today {
                future.push(t, date, holder)?;
            } else if let Some(t) = to_source_transaction(t, date, holder, self.today)? {
                if former_date != date {
                    out.former_dates.insert(t.id.clone(), former_date);
                }
                out.transactions.push(t);
            }
        }
        Ok(future)
    }

    /// Todas as páginas do `/v2/transactions` de uma conta.
    fn cursor_pages<T: DeserializeOwned>(
        &self,
        key: &str,
        account_id: &str,
        date_from: &str,
    ) -> Result<Vec<T>, SourceError> {
        let mut out = Vec::new();
        let mut after: Option<String> = None;
        let mut seen = BTreeSet::new();
        for _ in 0..MAX_PAGES {
            let mut query = vec![("accountId", account_id), ("dateFrom", date_from)];
            if let Some(cursor) = &after {
                query.push(("after", cursor));
            }
            let body = self.http.get("/v2/transactions", &query, key).body()?;
            let page: wire::CursorPage<T> = parse(&body)?;
            out.extend(page.results);
            let Some(next) = page.next else {
                return Ok(out);
            };
            let cursor = after_cursor(&next).ok_or(SourceError::InvalidResponse)?;
            if !seen.insert(cursor.clone()) {
                return Err(SourceError::InvalidResponse);
            }
            after = Some(cursor);
        }
        Err(SourceError::InvalidResponse)
    }

    fn positions(&self, key: &str) -> Result<Vec<SourcePosition>, SourceError> {
        let mut out = Vec::new();
        for item in self.connections {
            let list: Vec<wire::Investment> =
                self.paged(key, "/investments", ("itemId", item.as_str()))?;
            out.extend(list.into_iter().map(|i| SourcePosition {
                asset_class: asset_class(&i),
                id: i.id,
                asset_name: i.name,
                ticker: i.code,
                quantity: i.quantity.unwrap_or(Decimal::ZERO),
                value: i.balance,
                applied: i.amount_original,
                currency: i.currency_code,
            }));
        }
        Ok(out)
    }
}

impl OpenFinanceSource for PluggySource<'_> {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        let key = self.auth()?;

        // O estado de todas as conexões, antes de ler qualquer uma (PL2).
        let mut complete = true;
        let mut read_dates = Vec::new();
        for item in self.connections {
            let (state, read_at) = self.item(&key, item)?;
            if state == ItemState::Partial {
                complete = false;
            }
            read_dates.push(read_at);
        }

        let date_from = days_before(self.today, TRANSACTION_WINDOW_DAYS)?;
        let mut snapshot = SourceSnapshot {
            // A mais antiga; `None` se faltar a de alguma conexão (EX3).
            updated_at: read_dates.into_iter().min().flatten(),
            ..SourceSnapshot::default()
        };
        for item in self.connections {
            let accounts: Vec<wire::Account> =
                self.paged(&key, "/accounts", ("itemId", item.as_str()))?;
            let mut future_installments = BTreeMap::new();
            for account in &accounts {
                let is_card = account.kind == "CREDIT";
                let holder = Holder {
                    id: &account.id,
                    is_card,
                    currency: &account.currency_code,
                    tax_number: account.tax_number.as_deref(),
                };
                let future = self.transactions(&key, &holder, &date_from, &mut snapshot)?;
                future_installments.insert(account.id.clone(), future);
            }
            for account in accounts {
                if account.kind == "CREDIT" {
                    let future = future_installments.remove(&account.id).unwrap_or_default();
                    snapshot.cards.push(SourceCard {
                        open_bill: open_bill(account.balance, future.total)?,
                        future_installments: future.list,
                        id: account.id,
                        name: account.name,
                        currency: account.currency_code,
                    });
                } else {
                    snapshot.accounts.push(SourceAccount {
                        kind: account_kind(account.subtype.as_deref()),
                        id: account.id,
                        name: account.name,
                        balance: account.balance,
                        currency: account.currency_code,
                    });
                }
            }
        }

        // Posições: só uma lista completa zera as que sumiram (I7).
        snapshot.positions = if complete {
            self.positions(&key).ok()
        } else {
            None
        };
        Ok(snapshot)
    }
}

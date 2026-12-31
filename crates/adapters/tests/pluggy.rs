//! Adaptador do Pluggy contra um servidor HTTP falso, local (PL2-PL5).
//! Nenhum teste chama a API real; os dados são inventados.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects
)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use adapters::PluggyConnector;
use app::{ConnectionId, OpenFinanceConnector};
use credentials::CredentialSecret;
use ingestion::{AccountKind, SourceError, SourceSnapshot};
use rust_decimal_macros::dec;
use serde_json::{Value, json};
use time::macros::{date, datetime};

const ITEM_A: &str = "0f6d8a52-6b1e-4c8e-9a43-2a1d7c9e5b10";
const ITEM_B: &str = "7c2e4b91-1d3a-4f5e-8b6c-9e0a1b2c3d4e";
const CLIENT_ID: &str = "client-123";
const CLIENT_SECRET: &str = "SEGREDO-pluggy_sk_x";
const API_KEY: &str = "KEY-abc-temporaria";
const TODAY: time::Date = date!(2026 - 12 - 17);

// ---------- servidor falso ----------

#[derive(Clone, Debug)]
struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    raw_target: String,
    headers: HashMap<String, String>,
    body: String,
}

/// O `next` de uma página: conta e número da página.
type NextFn = dyn Fn(&str, usize) -> Value + Send + Sync;

type Handler = dyn Fn(&Request) -> (u16, String) + Send + Sync;

struct FakePluggy {
    base: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

impl FakePluggy {
    fn start(handler: Arc<Handler>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let Some(request) = read_request(&mut stream) else {
                    continue;
                };
                log.lock().unwrap().push(request.clone());
                let (status, body) = handler(&request);
                let extra = if (300..400).contains(&status) {
                    "Location: /roubar\r\n"
                } else {
                    ""
                };
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        Self { base, requests }
    }

    fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }

    fn paths(&self) -> Vec<String> {
        self.requests().into_iter().map(|r| r.path).collect()
    }

    fn connector(&self) -> PluggyConnector {
        PluggyConnector::with_loopback(&self.base).unwrap()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let raw_target = parts.next()?.to_owned();
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).ok()?;
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (k, v) = h.split_once(':')?;
        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
    }
    let len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; len];
    reader.read_exact(&mut body).ok()?;
    let (path, query) = match raw_target.split_once('?') {
        Some((p, q)) => (p.to_owned(), q),
        None => (raw_target.clone(), ""),
    };
    let query = query
        .split('&')
        .filter(|kv| !kv.is_empty())
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            Some((decode(k), decode(v)))
        })
        .collect();
    Some(Request {
        method,
        path,
        query,
        raw_target,
        headers,
        body: String::from_utf8(body).ok()?,
    })
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap()
}

// ---------- o mundo do Pluggy falso ----------

/// Estado configurável do Pluggy falso. Cada campo tem um padrão "tudo certo".
#[derive(Clone)]
struct World {
    items: HashMap<String, Value>,
    accounts: HashMap<String, Vec<Value>>,
    accounts_page_size: usize,
    /// Páginas de transações por conta.
    transactions: HashMap<String, Vec<Vec<Value>>>,
    investments: HashMap<String, Vec<Value>>,
    /// Faturas por conta de cartão (CB1).
    bills: HashMap<String, Vec<Value>>,
    /// Resposta fixa para um caminho, no lugar da normal.
    overrides: HashMap<String, (u16, String)>,
    /// `next` devolvido na página `n` (0 = primeira) de uma conta, no lugar do normal.
    next_override: Option<Arc<NextFn>>,
}

fn item(status: &str, execution: &str) -> Value {
    json!({
        "id": ITEM_A,
        "status": status,
        "executionStatus": execution,
        "lastUpdatedAt": "2026-12-17T10:00:00.000Z",
        "connector": {"name": "Banco"}
    })
}

fn account(id: &str, kind: &str, subtype: &str, balance: Value) -> Value {
    json!({
        "id": id,
        "type": kind,
        "subtype": subtype,
        "name": format!("Conta {id}"),
        "marketingName": null,
        "balance": balance,
        "currencyCode": "BRL",
        "taxNumber": "123.456.789-00",
        "itemId": ITEM_A,
    })
}

fn tx(id: &str, account_id: &str, amount: Value, description: &str) -> Value {
    json!({
        "id": id,
        "accountId": account_id,
        "date": "2026-12-15T00:00:00.000Z",
        "description": description,
        "descriptionRaw": format!("RAW {description}"),
        "amount": amount,
        "amountInAccountCurrency": null,
        "currencyCode": "BRL",
        "category": "Groceries",
        "status": "POSTED",
        "type": "DEBIT",
        "paymentData": null,
    })
}

fn position(id: &str, balance: Value) -> Value {
    json!({
        "id": id,
        "name": format!("Fundo {id}"),
        "code": "ITUB4",
        "type": "EQUITY",
        "quantity": 10,
        "balance": balance,
        "currencyCode": "BRL",
        "status": "ACTIVE",
        "itemId": ITEM_A,
    })
}

impl World {
    fn happy() -> Self {
        let mut w = Self {
            items: HashMap::new(),
            accounts: HashMap::new(),
            accounts_page_size: 500,
            transactions: HashMap::new(),
            investments: HashMap::new(),
            bills: HashMap::new(),
            overrides: HashMap::new(),
            next_override: None,
        };
        w.items.insert(ITEM_A.into(), item("UPDATED", "SUCCESS"));
        w.accounts.insert(
            ITEM_A.into(),
            vec![
                account("acc-checking", "BANK", "CHECKING_ACCOUNT", json!(1500.50)),
                account("acc-savings", "BANK", "SAVINGS_ACCOUNT", json!(200)),
                account("acc-card", "CREDIT", "CREDIT_CARD", json!(320.10)),
            ],
        );
        w.transactions.insert(
            "acc-checking".into(),
            vec![vec![
                tx("t1", "acc-checking", json!(-50.25), "PADARIA"),
                tx("t2", "acc-checking", json!(1000), "SALARIO"),
            ]],
        );
        w.transactions.insert(
            "acc-card".into(),
            vec![vec![tx("t3", "acc-card", json!(89.90), "LIVRARIA")]],
        );
        w.investments
            .insert(ITEM_A.into(), vec![position("inv-1", json!(5000.75))]);
        w
    }

    fn serve(self) -> FakePluggy {
        let world = Arc::new(self);
        FakePluggy::start(Arc::new(move |r: &Request| world.respond(r)))
    }

    fn respond(&self, r: &Request) -> (u16, String) {
        if let Some((status, body)) = self.overrides.get(&r.path) {
            return (*status, body.clone());
        }
        if r.method == "POST" && r.path == "/auth" {
            let body: Value = serde_json::from_str(&r.body).unwrap_or(Value::Null);
            return if body["clientId"] == CLIENT_ID && body["clientSecret"] == CLIENT_SECRET {
                (200, json!({"apiKey": API_KEY}).to_string())
            } else {
                unauthorized("CLIENT_KEYS_UNAUTHORIZED")
            };
        }
        if r.headers.get("x-api-key").map(String::as_str) != Some(API_KEY) {
            return unauthorized("UNAUTHORIZED");
        }
        if r.method != "GET" {
            return (405, "{}".into());
        }
        if let Some(id) = r.path.strip_prefix("/items/") {
            return match self.items.get(id) {
                Some(item) => (200, item.to_string()),
                None => (
                    404,
                    json!({"code": 404, "codeDescription": "ITEM_NOT_FOUND"}).to_string(),
                ),
            };
        }
        match r.path.as_str() {
            "/accounts" => {
                let list = self
                    .accounts
                    .get(&r.query["itemId"])
                    .cloned()
                    .unwrap_or_default();
                paged(&list, self.accounts_page_size, r)
            }
            "/bills" => {
                let list = self
                    .bills
                    .get(&r.query["accountId"])
                    .cloned()
                    .unwrap_or_default();
                paged(&list, 500, r)
            }
            "/investments" => {
                let list = self
                    .investments
                    .get(&r.query["itemId"])
                    .cloned()
                    .unwrap_or_default();
                paged(&list, 500, r)
            }
            "/v2/transactions" => {
                let account = r.query["accountId"].clone();
                let pages = self.transactions.get(&account).cloned().unwrap_or_default();
                let n: usize = r
                    .query
                    .get("after")
                    .map(|a| a.trim_start_matches('c').parse().unwrap())
                    .unwrap_or(0);
                let results = pages.get(n).cloned().unwrap_or_default();
                let next = match &self.next_override {
                    Some(f) => f(&account, n),
                    None if n + 1 < pages.len() => {
                        json!(format!(
                            "/v2/transactions?accountId={account}&after=c{}",
                            n + 1
                        ))
                    }
                    None => Value::Null,
                };
                (200, json!({"results": results, "next": next}).to_string())
            }
            _ => (404, "{}".into()),
        }
    }
}

fn unauthorized(code: &str) -> (u16, String) {
    (
        401,
        json!({"code": 401, "codeDescription": code, "message": format!("bad key {API_KEY}")})
            .to_string(),
    )
}

fn paged(list: &[Value], size: usize, r: &Request) -> (u16, String) {
    let page: usize = r.query.get("page").map(|p| p.parse().unwrap()).unwrap_or(1);
    let total_pages = list.len().div_ceil(size).max(1);
    let results: Vec<Value> = list
        .iter()
        .skip((page - 1) * size)
        .take(size)
        .cloned()
        .collect();
    (
        200,
        json!({"page": page, "total": list.len(), "totalPages": total_pages, "results": results})
            .to_string(),
    )
}

// ---------- execução ----------

fn secret() -> CredentialSecret {
    CredentialSecret::open_finance(CLIENT_ID, CLIENT_SECRET).unwrap()
}

fn fetch_items(server: &FakePluggy, items: &[&str]) -> Result<SourceSnapshot, SourceError> {
    let connector = server.connector();
    let secret = secret();
    let ids: Vec<ConnectionId> = items
        .iter()
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let source = connector.source(&secret, &ids, TODAY);
    source.fetch()
}

fn fetch(server: &FakePluggy) -> Result<SourceSnapshot, SourceError> {
    fetch_items(server, &[ITEM_A])
}

fn tx_by_id<'a>(s: &'a SourceSnapshot, id: &str) -> &'a ingestion::SourceTransaction {
    s.transactions.iter().find(|t| t.id == id).unwrap()
}

// ---------- leitura e conversão ----------

#[test]
fn le_contas_cartoes_transacoes_e_posicoes() {
    let server = World::happy().serve();
    let s = fetch(&server).unwrap();

    assert_eq!(s.accounts.len(), 2);
    let checking = s.accounts.iter().find(|a| a.id == "acc-checking").unwrap();
    assert_eq!(checking.kind, AccountKind::Checking);
    assert_eq!(checking.balance, dec!(1500.50));
    assert_eq!(checking.currency, "BRL");
    assert_eq!(checking.name, "Conta acc-checking");
    let savings = s.accounts.iter().find(|a| a.id == "acc-savings").unwrap();
    assert_eq!(savings.kind, AccountKind::Savings);

    assert_eq!(s.cards.len(), 1);
    assert_eq!(s.cards[0].id, "acc-card");
    assert_eq!(
        s.cards[0].open_bill,
        dec!(320.10),
        "fatura positiva = devida"
    );

    let t1 = tx_by_id(&s, "t1");
    assert_eq!(t1.account_id.as_deref(), Some("acc-checking"));
    assert_eq!(t1.card_id, None);
    assert_eq!(t1.amount, dec!(-50.25), "conta: o sinal fica como vem");
    assert_eq!(
        t1.description, "PADARIA",
        "usa description, não descriptionRaw"
    );
    assert_eq!(t1.category.as_deref(), Some("Groceries"));
    assert_eq!(t1.date, date!(2026 - 12 - 15));
    assert_eq!(tx_by_id(&s, "t2").amount, dec!(1000));

    let t3 = tx_by_id(&s, "t3");
    assert_eq!(t3.card_id.as_deref(), Some("acc-card"));
    assert_eq!(t3.account_id, None);
    assert_eq!(
        t3.amount,
        dec!(-89.90),
        "cartão: compra positiva vira saída"
    );

    let positions = s.positions.as_ref().expect("lista completa");
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].id, "inv-1");
    assert_eq!(positions[0].value, dec!(5000.75));
    assert_eq!(positions[0].quantity, dec!(10));
    assert_eq!(positions[0].ticker.as_deref(), Some("ITUB4"));
    assert_eq!(positions[0].asset_name, "Fundo inv-1");
}

#[test]
fn outro_tipo_de_conta_bancaria_vira_outra() {
    let mut w = World::happy();
    w.accounts.insert(
        ITEM_A.into(),
        vec![account("acc-x", "BANK", "SOMETHING_NEW", json!(1))],
    );
    let s = fetch(&w.serve()).unwrap();
    assert_eq!(s.accounts[0].kind, AccountKind::Other);
}

#[test]
fn credencial_vai_no_corpo_e_a_chave_no_cabecalho() {
    let server = World::happy().serve();
    fetch(&server).unwrap();
    let requests = server.requests();
    let auth = &requests[0];
    assert_eq!(
        (auth.method.as_str(), auth.path.as_str()),
        ("POST", "/auth")
    );
    assert!(auth.headers["content-type"].starts_with("application/json"));
    let body: Value = serde_json::from_str(&auth.body).unwrap();
    assert_eq!(
        body,
        json!({"clientId": CLIENT_ID, "clientSecret": CLIENT_SECRET})
    );
    assert!(!auth.headers.contains_key("x-api-key"));
    for r in &requests[1..] {
        assert_eq!(
            r.headers.get("x-api-key").map(String::as_str),
            Some(API_KEY)
        );
        assert_eq!(r.method, "GET");
    }
    for r in &requests {
        assert!(!r.raw_target.contains(CLIENT_SECRET) && !r.raw_target.contains(API_KEY));
    }
    // Uma chave por sincronização: um único /auth.
    assert_eq!(server.paths().iter().filter(|p| *p == "/auth").count(), 1);
}

#[test]
fn nao_pede_atualizacao_ao_pluggy() {
    let server = World::happy().serve();
    fetch(&server).unwrap();
    assert!(server.requests().iter().all(|r| r.method != "PATCH"));
}

#[test]
fn data_e_a_data_utc_sem_voltar_um_dia() {
    let mut w = World::happy();
    let mut a = tx("ta", "acc-checking", json!(-1), "A");
    a["date"] = json!("2026-12-19T00:00:00.000Z");
    let mut b = tx("tb", "acc-checking", json!(-2), "B");
    b["date"] = json!("2026-12-19T23:30:00Z");
    let mut c = tx("tc", "acc-checking", json!(-3), "C");
    c["date"] = json!("2026-12-19T01:00:00-03:00");
    w.transactions
        .insert("acc-checking".into(), vec![vec![a, b, c]]);
    let s = fetch(&w.serve()).unwrap();
    for id in ["ta", "tb", "tc"] {
        assert_eq!(tx_by_id(&s, id).date, date!(2026 - 12 - 19), "{id}");
    }
}

#[test]
fn com_hora_vale_o_dia_em_sao_paulo_hr2() {
    let cases = [
        ("2026-12-16T00:40:00.000Z", date!(2026 - 12 - 15)),
        ("2026-12-16T02:59:59.999Z", date!(2026 - 12 - 15)),
        ("2026-12-16T00:00:01.000Z", date!(2026 - 12 - 15)),
        ("2026-12-16T03:00:00.000Z", date!(2026 - 12 - 16)),
        ("2026-12-16T15:10:00.000Z", date!(2026 - 12 - 16)),
        ("2026-12-15T21:40:00-03:00", date!(2026 - 12 - 15)),
        ("2026-12-01T01:00:00.000Z", date!(2026 - 11 - 30)),
        // Só o dia, sem hora.
        ("2026-12-16T00:00:00.000Z", date!(2026 - 12 - 16)),
        // No horário de verão de 2018, São Paulo estava a 2 horas do UTC.
        ("2018-12-10T02:30:00.000Z", date!(2018 - 12 - 10)),
    ];
    let mut w = World::happy();
    let list = cases
        .iter()
        .enumerate()
        .map(|(i, (text, _))| {
            let name = format!("h{i}");
            on(tx(&name, "acc-checking", json!(-1), &name), text)
        })
        .collect();
    w.transactions.insert("acc-checking".into(), vec![list]);
    let s = fetch(&w.serve()).unwrap();
    for (i, (text, day)) in cases.iter().enumerate() {
        assert_eq!(tx_by_id(&s, &format!("h{i}")).date, *day, "{text}");
    }
    assert_eq!(s.former_dates["h0"], date!(2026 - 12 - 16));
    assert_eq!(s.former_dates["h6"], date!(2026 - 12 - 01));
    let shifted: Vec<&str> = s.former_dates.keys().map(String::as_str).collect();
    assert_eq!(shifted, ["h0", "h1", "h2", "h5", "h6"]);
}

#[test]
fn pendente_de_hoje_a_noite_nao_e_parcela_futura_hr2() {
    let mut w = World::happy();
    let pending = |id: &str, date: &str| {
        let mut t = on(tx(id, "acc-card", json!(30), id), date);
        t["status"] = json!("PENDING");
        t
    };
    w.transactions.insert(
        "acc-card".into(),
        vec![vec![
            pending("noite", "2026-12-18T00:40:00.000Z"),
            pending("parcela", "2026-12-18T03:00:00.000Z"),
        ]],
    );
    let s = fetch(&w.serve()).unwrap();
    assert_eq!(tx_by_id(&s, "noite").date, TODAY);
    assert!(s.transactions.iter().all(|t| t.id != "parcela"));
    let future: Vec<&str> = s
        .cards
        .iter()
        .flat_map(|c| &c.future_installments)
        .map(|i| i.description.as_str())
        .collect();
    assert_eq!(future, ["parcela"]);
}

#[test]
fn pendente_do_cartao_ate_hoje_entra_como_lancada_pp1() {
    let mut w = World::happy();
    let mut pending = tx("tp", "acc-card", json!(30), "PENDENTE");
    pending["status"] = json!("PENDING");
    w.transactions.insert(
        "acc-card".into(),
        vec![vec![
            pending,
            tx("t3", "acc-card", json!(89.90), "LIVRARIA"),
        ]],
    );
    let s = fetch(&w.serve()).unwrap();
    let t = tx_by_id(&s, "tp");
    assert_eq!(t.amount, dec!(-30), "sinal do domínio, como uma lançada");
    assert_eq!(t.card_id.as_deref(), Some("acc-card"));
    assert_eq!(t.date, date!(2026 - 12 - 15));
    assert!(s.transactions.iter().any(|t| t.id == "t3"));
}

#[test]
fn pendente_de_conta_corrente_nao_entra_pp1() {
    let mut w = World::happy();
    let mut pending = tx("bp", "acc-checking", json!(-30), "AGENDADO");
    pending["status"] = json!("PENDING");
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            pending,
            tx("b1", "acc-checking", json!(-10), "PADARIA"),
        ]],
    );
    let s = fetch(&w.serve()).unwrap();
    assert!(s.transactions.iter().all(|t| t.id != "bp"));
    assert!(s.transactions.iter().any(|t| t.id == "b1"));
}

#[test]
fn transacao_de_outro_status_nao_entra() {
    let mut w = World::happy();
    let mut other = tx("tx", "acc-card", json!(30), "OUTRO");
    other["status"] = json!("CANCELLED");
    w.transactions.insert("acc-card".into(), vec![vec![other]]);
    let s = fetch(&w.serve()).unwrap();
    assert!(s.transactions.iter().all(|t| t.id != "tx"));
}

#[test]
fn valor_em_reais_tem_prioridade() {
    let mut w = World::happy();
    let mut abroad = tx("tx-usd", "acc-card", json!(10), "LOJA NY");
    abroad["currencyCode"] = json!("USD");
    abroad["amountInAccountCurrency"] = json!(52.30);
    w.transactions.insert("acc-card".into(), vec![vec![abroad]]);
    let s = fetch(&w.serve()).unwrap();
    let t = tx_by_id(&s, "tx-usd");
    assert_eq!(t.amount, dec!(-52.30));
    assert_eq!(t.currency, "BRL");
}

#[test]
fn valores_nao_passam_por_ponto_flutuante() {
    let mut w = World::happy();
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            tx("big", "acc-checking", json!("__BIG__"), "GRANDE"),
            tx("tenth", "acc-checking", json!("__TENTH__"), "DECIMO"),
        ]],
    );
    // Números escritos à mão no JSON: um f64 perderia os centavos do primeiro.
    let body_fix = |s: String| {
        s.replace(r#""__BIG__""#, "-12345678901234567.89")
            .replace(r#""__TENTH__""#, "-0.10")
    };
    let world = Arc::new(w);
    let server = FakePluggy::start(Arc::new(move |r: &Request| {
        let (status, body) = world.respond(r);
        (status, body_fix(body))
    }));
    let s = fetch(&server).unwrap();
    assert_eq!(tx_by_id(&s, "big").amount, dec!(-12345678901234567.89));
    assert_eq!(tx_by_id(&s, "tenth").amount, dec!(-0.10));
}

#[test]
fn transacoes_dos_ultimos_90_dias_sem_parametros_desconhecidos_sl2() {
    let server = World::happy().serve();
    fetch(&server).unwrap();
    let tx_requests: Vec<Request> = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/v2/transactions")
        .collect();
    assert_eq!(
        tx_requests.len(),
        3,
        "uma por conta: corrente, poupança e cartão"
    );
    for r in &tx_requests {
        assert_eq!(
            r.query.get("dateFrom").map(String::as_str),
            Some("2026-09-18")
        );
        let mut keys: Vec<&str> = r.query.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["accountId", "dateFrom"]);
    }
}

#[test]
fn contas_em_varias_paginas() {
    let mut w = World::happy();
    w.accounts_page_size = 1;
    let server = w.serve();
    let s = fetch(&server).unwrap();
    assert_eq!(s.accounts.len() + s.cards.len(), 3);
    let pages: Vec<String> = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/accounts")
        .map(|r| r.query.get("page").cloned().unwrap_or_else(|| "1".into()))
        .collect();
    assert_eq!(pages, vec!["1", "2", "3"]);
}

// ---------- paginação das transações ----------

#[test]
fn paginacao_usa_so_o_after_mesmo_com_next_para_outro_servidor() {
    let mut w = World::happy();
    w.transactions.insert(
        "acc-checking".into(),
        vec![
            vec![tx("p0", "acc-checking", json!(-1), "P0")],
            vec![tx("p1", "acc-checking", json!(-2), "P1")],
            vec![tx("p2", "acc-checking", json!(-3), "P2")],
        ],
    );
    w.next_override = Some(Arc::new(|account: &str, n: usize| match n {
        0 => json!(format!("/v2/transactions?accountId={account}&after=c1")),
        1 => json!("http://127.0.0.1:9/v2/transactions?accountId=outra&after=c2&x=1"),
        _ => Value::Null,
    }));
    let server = w.serve();
    let s = fetch(&server).unwrap();
    for id in ["p0", "p1", "p2"] {
        assert!(s.transactions.iter().any(|t| t.id == id), "{id}");
    }
    let afters: Vec<(String, Option<String>)> = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/v2/transactions" && r.query["accountId"] == "acc-checking")
        .map(|r| {
            assert!(!r.query.contains_key("x"));
            (r.query["accountId"].clone(), r.query.get("after").cloned())
        })
        .collect();
    assert_eq!(
        afters,
        vec![
            ("acc-checking".into(), None),
            ("acc-checking".into(), Some("c1".into())),
            ("acc-checking".into(), Some("c2".into())),
        ]
    );
}

#[test]
fn next_sem_after_e_recusado() {
    let mut w = World::happy();
    w.next_override = Some(Arc::new(|_: &str, _: usize| {
        json!("/v2/transactions?foo=1")
    }));
    assert_eq!(fetch(&w.serve()).unwrap_err(), SourceError::InvalidResponse);
}

#[test]
fn pagina_repetida_e_recusada() {
    let mut w = World::happy();
    w.next_override = Some(Arc::new(|account: &str, _: usize| {
        json!(format!("/v2/transactions?accountId={account}&after=c1"))
    }));
    let server = w.serve();
    assert_eq!(fetch(&server).unwrap_err(), SourceError::InvalidResponse);
    // Recusada na repetição, não só no limite de páginas.
    let count = server
        .paths()
        .iter()
        .filter(|p| *p == "/v2/transactions")
        .count();
    assert!(count <= 3, "{count} pedidos");
}

#[test]
fn paginas_demais_sao_recusadas() {
    let mut w = World::happy();
    w.next_override = Some(Arc::new(|account: &str, n: usize| {
        json!(format!(
            "/v2/transactions?accountId={account}&after=c{}",
            n + 1
        ))
    }));
    let server = w.serve();
    assert_eq!(fetch(&server).unwrap_err(), SourceError::InvalidResponse);
    let count = server
        .paths()
        .iter()
        .filter(|p| *p == "/v2/transactions")
        .count();
    assert!(count <= 101, "{count} pedidos");
}

// ---------- estado da conexão (PL2) ----------

#[test]
fn conexao_vencida_ou_esperando_acao_para_tudo() {
    for (status, execution) in [
        ("LOGIN_ERROR", "INVALID_CREDENTIALS"),
        ("LOGIN_ERROR", "USER_AUTHORIZATION_REVOKED"),
        ("WAITING_USER_INPUT", "WAITING_USER_INPUT"),
        ("WAITING_USER_ACTION", "USER_AUTHORIZATION_PENDING"),
    ] {
        let mut w = World::happy();
        w.items.insert(ITEM_A.into(), item(status, execution));
        let server = w.serve();
        assert_eq!(
            fetch(&server).unwrap_err(),
            SourceError::ConnectionExpired,
            "{status}"
        );
        assert_eq!(
            server.paths(),
            vec!["/auth".to_owned(), format!("/items/{ITEM_A}")]
        );
    }
}

#[test]
fn conexao_que_nao_existe_e_vencida() {
    let mut w = World::happy();
    w.items.clear();
    assert_eq!(
        fetch(&w.serve()).unwrap_err(),
        SourceError::ConnectionExpired
    );
}

#[test]
fn conexao_atualizando_ou_desatualizada_fica_para_depois() {
    for (status, execution) in [
        ("UPDATING", "TRANSACTIONS_IN_PROGRESS"),
        ("OUTDATED", "ERROR"),
        ("UPDATED", "ERROR"),
        ("UPDATED", "SOMETHING_NEW"),
        ("SOMETHING_NEW", "SUCCESS"),
    ] {
        let mut w = World::happy();
        w.items.insert(ITEM_A.into(), item(status, execution));
        let server = w.serve();
        assert_eq!(
            fetch(&server).unwrap_err(),
            SourceError::Unavailable,
            "{status}/{execution}"
        );
        assert!(!server.paths().contains(&"/accounts".to_owned()));
    }
}

#[test]
fn estado_conferido_antes_de_ler_qualquer_conexao() {
    let mut w = World::happy();
    w.items.insert(ITEM_B.into(), item("LOGIN_ERROR", "ERROR"));
    let server = w.serve();
    assert_eq!(
        fetch_items(&server, &[ITEM_A, ITEM_B]).unwrap_err(),
        SourceError::ConnectionExpired
    );
    assert!(!server.paths().contains(&"/accounts".to_owned()));
}

#[test]
fn sucesso_parcial_nao_toca_as_posicoes() {
    let mut w = World::happy();
    w.items
        .insert(ITEM_A.into(), item("UPDATED", "PARTIAL_SUCCESS"));
    let server = w.serve();
    let s = fetch(&server).unwrap();
    assert_eq!(s.accounts.len(), 2);
    assert!(!s.transactions.is_empty());
    assert!(s.positions.is_none());
    assert!(!server.paths().contains(&"/investments".to_owned()));
}

#[test]
fn falha_nos_investimentos_nao_zera_o_patrimonio() {
    for status in [500, 429, 401] {
        let mut w = World::happy();
        w.overrides
            .insert("/investments".into(), (status, "{}".into()));
        let s = fetch(&w.serve()).unwrap();
        assert!(s.positions.is_none(), "{status}");
        assert_eq!(s.accounts.len(), 2);
    }
    let mut w = World::happy();
    w.overrides
        .insert("/investments".into(), (200, "não é json".into()));
    assert!(fetch(&w.serve()).unwrap().positions.is_none());
}

#[test]
fn varias_conexoes_sao_juntadas() {
    let mut w = World::happy();
    w.items.insert(ITEM_B.into(), item("UPDATED", "SUCCESS"));
    w.accounts.insert(
        ITEM_B.into(),
        vec![account("acc-b", "BANK", "CHECKING_ACCOUNT", json!(10))],
    );
    w.investments
        .insert(ITEM_B.into(), vec![position("inv-b", json!(1))]);
    let s = fetch_items(&w.serve(), &[ITEM_A, ITEM_B]).unwrap();
    assert!(s.accounts.iter().any(|a| a.id == "acc-b"));
    assert!(s.accounts.iter().any(|a| a.id == "acc-checking"));
    let positions = s.positions.unwrap();
    assert!(positions.iter().any(|p| p.id == "inv-b") && positions.iter().any(|p| p.id == "inv-1"));
}

#[test]
fn uma_conexao_parcial_deixa_as_posicoes_de_todas_sem_tocar() {
    let mut w = World::happy();
    w.items
        .insert(ITEM_B.into(), item("UPDATED", "PARTIAL_SUCCESS"));
    let s = fetch_items(&w.serve(), &[ITEM_A, ITEM_B]).unwrap();
    assert!(s.positions.is_none());
}

#[test]
fn conexao_sem_investimentos_e_lista_completa_vazia() {
    let mut w = World::happy();
    w.investments.clear();
    assert_eq!(
        fetch(&w.serve()).unwrap().positions.map(|p| p.len()),
        Some(0)
    );
}

// ---------- contraparte (I3, PL4) ----------

fn with_party(mut t: Value, role: &str, document: Option<&str>) -> Value {
    let party = match document {
        Some(doc) => json!({"name": "Fulano", "documentNumber": {"type": "CPF", "value": doc}}),
        None => json!({"name": "Fulano"}),
    };
    let mut data = serde_json::Map::new();
    data.insert(role.to_owned(), party);
    t["paymentData"] = Value::Object(data);
    t
}

#[test]
fn contraparte_pelo_cpf_da_conta() {
    let mut w = World::happy();
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            with_party(
                tx("self-out", "acc-checking", json!(-100), "PIX A"),
                "receiver",
                Some("12345678900"),
            ),
            with_party(
                tx("other-out", "acc-checking", json!(-100), "PIX B"),
                "receiver",
                Some("98765432100"),
            ),
            with_party(
                tx("self-in", "acc-checking", json!(100), "PIX C"),
                "payer",
                Some("123.456.789-00"),
            ),
            // Numa entrada, o que conta é o pagador, não o recebedor.
            with_party(
                tx("in-receiver", "acc-checking", json!(100), "PIX D"),
                "receiver",
                Some("12345678900"),
            ),
            with_party(
                tx("no-doc", "acc-checking", json!(-100), "PIX E"),
                "receiver",
                None,
            ),
            tx("no-payment", "acc-checking", json!(-100), "PIX F"),
        ]],
    );
    let s = fetch(&w.serve()).unwrap();
    let who = |id: &str| tx_by_id(&s, id).counterparty_is_self;
    assert_eq!(who("self-out"), Some(true));
    assert_eq!(who("other-out"), Some(false));
    assert_eq!(who("self-in"), Some(true));
    assert_eq!(who("in-receiver"), None);
    assert_eq!(who("no-doc"), None);
    assert_eq!(who("no-payment"), None);
}

#[test]
fn sem_cpf_na_conta_a_fonte_nao_informou() {
    let mut w = World::happy();
    let mut acc = account("acc-checking", "BANK", "CHECKING_ACCOUNT", json!(1));
    acc["taxNumber"] = Value::Null;
    w.accounts.insert(ITEM_A.into(), vec![acc]);
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![with_party(
            tx("t", "acc-checking", json!(-1), "PIX"),
            "receiver",
            Some("98765432100"),
        )]],
    );
    let s = fetch(&w.serve()).unwrap();
    assert_eq!(tx_by_id(&s, "t").counterparty_is_self, None);
}

#[test]
fn le_o_nome_de_quem_pagou_ou_recebeu_pelo_sentido_cp1() {
    let mut w = World::happy();
    let mut ted = tx("ted", "acc-checking", json!(5000), "TED RECEBIDA");
    ted["paymentData"] = json!({
        "paymentMethod": "OTHER",
        "payer": {"name": "ACME LTDA"},
        "receiver": {"name": "EU MESMA"},
    });
    let mut rent = tx("rent", "acc-checking", json!(-1500), "TED ENVIADA");
    rent["paymentData"] = json!({
        "payer": {"name": "EU MESMA"},
        "receiver": {"name": "IMOBILIARIA"},
    });
    let mut card = tx("card", "acc-card", json!(30), "LOJA");
    card["paymentData"] = json!({"receiver": {"name": "LOJA X"}});
    let mut nameless = tx("nameless", "acc-checking", json!(10), "PIX");
    nameless["paymentData"] = json!({"payer": {"name": null}});
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            ted,
            rent,
            nameless,
            tx("no-payment", "acc-checking", json!(10), "X"),
        ]],
    );
    w.transactions.insert("acc-card".into(), vec![vec![card]]);
    let s = fetch(&w.serve()).unwrap();
    let name = |id: &str| tx_by_id(&s, id).counterparty_name.clone();
    assert_eq!(name("ted").as_deref(), Some("ACME LTDA"));
    assert_eq!(name("rent").as_deref(), Some("IMOBILIARIA"));
    assert_eq!(
        name("card").as_deref(),
        Some("LOJA X"),
        "compra no cartão é saída"
    );
    assert_eq!(name("nameless"), None);
    assert_eq!(name("no-payment"), None);
}

// ---------- erros (PL2) ----------

#[test]
fn credencial_recusada() {
    let server = World::happy().serve();
    let connector = server.connector();
    let wrong = CredentialSecret::open_finance(CLIENT_ID, "OUTRO").unwrap();
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    assert_eq!(
        connector.source(&wrong, &ids, TODAY).fetch().unwrap_err(),
        SourceError::Unauthorized
    );
    assert_eq!(server.paths(), vec!["/auth"]);
}

#[test]
fn codigos_de_erro_viram_os_erros_da_porta() {
    let cases = [
        ("/auth", 401, SourceError::Unauthorized),
        ("/auth", 403, SourceError::Unauthorized),
        ("/auth", 429, SourceError::Unavailable),
        ("/auth", 500, SourceError::Unavailable),
        ("/auth", 503, SourceError::Unavailable),
        ("/auth", 302, SourceError::InvalidResponse),
        ("/auth", 400, SourceError::InvalidResponse),
        ("/accounts", 401, SourceError::Unauthorized),
        ("/accounts", 429, SourceError::Unavailable),
        ("/accounts", 302, SourceError::InvalidResponse),
        ("/v2/transactions", 500, SourceError::Unavailable),
    ];
    for (path, status, expected) in cases {
        let mut w = World::happy();
        w.overrides.insert(path.into(), (status, "{}".into()));
        let server = w.serve();
        assert_eq!(fetch(&server).unwrap_err(), expected, "{path} {status}");
        assert!(
            !server.paths().contains(&"/roubar".to_owned()),
            "não segue redirecionamento"
        );
    }
}

#[test]
fn resposta_fora_do_formato() {
    for (path, body) in [
        ("/auth", "não é json"),
        ("/auth", r#"{"outro": 1}"#),
        ("/accounts", r#"{"results": "x"}"#),
        (
            "/v2/transactions",
            r#"{"results": [{"id": 1}], "next": null}"#,
        ),
    ] {
        let mut w = World::happy();
        w.overrides.insert(path.into(), (200, body.into()));
        assert_eq!(
            fetch(&w.serve()).unwrap_err(),
            SourceError::InvalidResponse,
            "{path}"
        );
    }
}

#[test]
fn resposta_grande_demais_e_recusada() {
    let mut w = World::happy();
    let huge = format!(r#"{{"apiKey": "{}"}}"#, "x".repeat(17 * 1024 * 1024));
    w.overrides.insert("/auth".into(), (200, huge));
    assert_eq!(fetch(&w.serve()).unwrap_err(), SourceError::InvalidResponse);
}

#[test]
fn servidor_fora_do_ar() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let connector = PluggyConnector::with_loopback(&base).unwrap();
    let secret = secret();
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    assert_eq!(
        connector.source(&secret, &ids, TODAY).fetch().unwrap_err(),
        SourceError::Unavailable
    );
}

// ---------- diagnóstico da fatura do cartão (CB1) ----------

fn card_tx(id: &str, amount: Value, date: &str, status: &str, bill: Option<&str>) -> Value {
    let mut t = tx(id, "acc-card", amount, "COMPRA");
    t["date"] = json!(format!("{date}T12:00:00.000Z"));
    t["status"] = json!(status);
    t["creditCardMetadata"] =
        json!({"billId": bill, "installmentNumber": 1, "totalInstallments": 3});
    t
}

fn bill(id: &str, due: &str, total: Value) -> Value {
    json!({"id": id, "dueDate": format!("{due}T00:00:00.000Z"), "totalAmount": total,
           "totalAmountCurrencyCode": "BRL"})
}

/// Cartão com limite usado de 1000: 300 de uma fatura com `billId`, 600
/// lançados sem `billId`, 50 pendentes hoje e 400 em parcelas futuras.
fn card_world() -> World {
    let mut w = World::happy();
    let mut card = account("acc-card", "CREDIT", "CREDIT_CARD", json!(1000));
    card["creditData"] = json!({"creditLimit": 5000, "availableCreditLimit": 4000,
                                "balanceDueDate": null, "balanceCloseDate": null});
    w.accounts.insert(
        ITEM_A.into(),
        vec![
            account("acc-checking", "BANK", "CHECKING_ACCOUNT", json!(1500.50)),
            card,
        ],
    );
    w.transactions.insert(
        "acc-card".into(),
        vec![
            vec![
                card_tx("c1", json!(300), "2026-11-20", "POSTED", Some("bill-nov")),
                {
                    // Compra em dólar: vale o valor em reais.
                    let mut t = card_tx("c2", json!(80), "2026-12-02", "POSTED", None);
                    t["currencyCode"] = json!("USD");
                    t["amountInAccountCurrency"] = json!(400);
                    t
                },
            ],
            vec![
                card_tx("c3", json!(200), "2026-12-12", "POSTED", None),
                card_tx("c4", json!(50), "2026-12-17", "PENDING", None),
                card_tx("c5", json!(250), "2027-01-15", "PENDING", None),
                card_tx("c6", json!(150), "2027-02-15", "PENDING", None),
            ],
        ],
    );
    w.bills.insert(
        "acc-card".into(),
        vec![
            bill("bill-nov", "2026-12-25", json!(350)),
            bill("bill-out", "2026-11-25", json!(300)),
        ],
    );
    w
}

fn diagnose(server: &FakePluggy) -> Result<Vec<adapters::CardDiagnosis>, SourceError> {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    server.connector().card_diagnosis(&secret(), &ids, TODAY)
}

#[test]
fn diagnostico_conta_transacoes_e_mede_proporcoes_do_balance() {
    let server = card_world().serve();
    let d = diagnose(&server).unwrap();
    assert_eq!(d.len(), 1, "só cartões");
    let c = &d[0];
    assert_eq!(c.posted_with_bill, 1);
    assert_eq!(c.posted_without_bill, 2);
    assert_eq!(c.pending_up_to_today, 1);
    assert_eq!(c.pending_future, 2);
    assert_eq!(c.bills, 2);
    assert_eq!(c.posted_without_bill_ratio, Some(dec!(0.60)));
    assert_eq!(c.balance_minus_future_ratio, Some(dec!(0.60)));
    assert_eq!(c.used_limit_ratio, Some(dec!(1.00)));
    assert_eq!(
        c.latest_bill_ratio,
        Some(dec!(0.35)),
        "a de vencimento mais recente"
    );
    assert_eq!(c.latest_bill_due_after_today, Some(true));
}

#[test]
fn diagnostico_le_90_dias_e_as_faturas_do_cartao() {
    let server = card_world().serve();
    diagnose(&server).unwrap();
    let requests = server.requests();
    let card_txs = requests
        .iter()
        .find(|r| r.path == "/v2/transactions" && r.query["accountId"] == "acc-card")
        .unwrap();
    assert_eq!(card_txs.query["dateFrom"], "2026-09-18");
    assert!(
        requests
            .iter()
            .any(|r| r.path == "/bills" && r.query["accountId"] == "acc-card")
    );
    assert!(
        !requests
            .iter()
            .any(|r| r.path == "/bills" && r.query["accountId"] == "acc-checking")
    );
}

#[test]
fn diagnostico_sem_balance_ou_sem_dados_nao_inventa_proporcao() {
    let mut w = card_world();
    w.accounts.insert(
        ITEM_A.into(),
        vec![account("acc-card", "CREDIT", "CREDIT_CARD", json!(0))],
    );
    w.bills.clear();
    let server = w.serve();
    let c = &diagnose(&server).unwrap()[0];
    assert_eq!(c.posted_without_bill_ratio, None);
    assert_eq!(c.balance_minus_future_ratio, None);
    assert_eq!(c.used_limit_ratio, None);
    assert_eq!(c.latest_bill_ratio, None);
    assert_eq!(c.latest_bill_due_after_today, None);
    assert_eq!(c.bills, 0);
}

#[test]
fn diagnostico_nao_mostra_ids_nomes_nem_valores() {
    let server = card_world().serve();
    let text = format!("{:?}", diagnose(&server).unwrap());
    for secret in ["acc-card", "Conta", "bill-nov", "1000", "350", "COMPRA"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

// ---------- diagnóstico do ciclo da fatura (BC2) ----------

/// Fecha no dia 4 e vence no dia 10; hoje é 17/12. Limite usado de 1000, com
/// 300 em parcelas futuras: a fatura em aberto é 700.
fn cycle_world() -> World {
    let mut w = card_world();
    let installment = |mut t: Value, total: u32| {
        t["creditCardMetadata"]["totalInstallments"] = json!(total);
        t
    };
    let posted = |id: &str, date: &str, bill: &str, total: u32| {
        installment(card_tx(id, json!(10), date, "POSTED", Some(bill)), total)
    };
    let pending = |id: &str, amount: Value, date: &str| card_tx(id, amount, date, "PENDING", None);
    w.transactions.insert(
        "acc-card".into(),
        vec![vec![
            posted("p1", "2026-11-20", "bill-dez", 1),
            // No dia do fechamento: uma em cada fatura.
            posted("p2", "2026-11-04", "bill-nov", 1),
            posted("p3", "2026-11-04", "bill-dez", 1),
            pending("a0", json!(30), "2026-12-03"),
            // Parcela com a data da compra, numa fatura mais nova.
            posted("p4", "2026-10-20", "bill-dez", 3),
            posted("p5", "2026-11-20", "bill-nov", 3),
            posted("p6", "2026-11-20", "bill-sumiu", 1),
            // Pagamento: não é compra.
            card_tx("p7", json!(-90), "2026-11-20", "POSTED", Some("bill-dez")),
            pending("a1", json!(70), "2026-12-04"),
            pending("a2", json!(560), "2026-12-05"),
            pending("a3", json!(-140), "2026-12-17"),
            // O pagamento da última fatura.
            card_tx("a4", json!(-350), "2026-12-10", "POSTED", Some("bill-dez")),
            pending("f1", json!(100), "2027-01-03"),
            installment(card_tx("f2", json!(200), "2027-01-04", "PENDING", None), 1),
        ]],
    );
    w.bills.insert(
        "acc-card".into(),
        vec![
            bill("bill-dez", "2026-12-10", json!(350)),
            // Vencimento empurrado pelo fim de semana.
            bill("bill-nov", "2026-11-12", json!(300)),
        ],
    );
    w
}

fn diagnose_cycle(server: &FakePluggy) -> Vec<adapters::BillingCycleDiagnosis> {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    let cycle = ingestion::BillingCycle::new(4, 10).unwrap();
    server
        .connector()
        .billing_cycle_diagnosis(&secret(), &ids, TODAY, cycle)
        .unwrap()
}

#[test]
fn diagnostico_do_ciclo_compara_a_regra_com_as_faturas_do_banco_bc2() {
    let d = diagnose_cycle(&cycle_world().serve());
    assert_eq!(d.len(), 1, "só cartões");
    let c = &d[0];
    let found = |same, earlier, later| adapters::BillMatch {
        same,
        earlier,
        later,
    };
    assert_eq!(c.single_purchases, found(1, 0, 0));
    assert_eq!(c.installments, found(0, 1, 1));
    assert_eq!(c.on_closing_day, found(1, 1, 0));
    assert_eq!(c.without_known_bill, 1);
    assert_eq!((c.bills, c.bills_on_due_day), (2, 1));
    assert_eq!(c.due_days, [(10, 1), (12, 1)].into());
}

#[test]
fn diagnostico_do_ciclo_mede_a_separacao_da_fatura_bc2() {
    let c = &diagnose_cycle(&cycle_world().serve())[0];
    assert_eq!(c.pending_before_last_closing, 1);
    assert_eq!(c.pending_in_open_bill, 3);
    assert_eq!(c.future_in_open_bill, 1);
    assert_eq!(c.future_in_later_bills, 1);
    assert_eq!(c.future_with_installments, 1);
    assert_eq!((c.credits, c.credits_equal_to_a_bill), (2, 1));
    // Da fatura em aberto de 700: compras de 630, entradas de 490 e a
    // última fatura, de 350.
    assert_eq!(c.purchases_ratio, Some(dec!(0.90)));
    assert_eq!(c.purchases_minus_credits_ratio, Some(dec!(0.20)));
    assert_eq!(c.last_bill_ratio, Some(dec!(0.50)));
    assert_eq!(c.reconciled_ratio, Some(dec!(0.70)));
}

#[test]
fn diagnostico_do_ciclo_nao_mostra_ids_nomes_nem_valores_bc2() {
    let text = format!("{:?}", diagnose_cycle(&cycle_world().serve()));
    for secret in ["acc-card", "Conta", "bill-", "1000", "700", "560", "COMPRA"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn diagnostico_com_credencial_recusada_falha() {
    let server = card_world().serve();
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    let wrong = CredentialSecret::open_finance(CLIENT_ID, "outro").unwrap();
    assert_eq!(
        server
            .connector()
            .card_diagnosis(&wrong, &ids, TODAY)
            .unwrap_err(),
        SourceError::Unauthorized
    );
}

// ---------- a data dos dados do banco (EX3) ----------

#[test]
fn a_data_do_banco_e_a_da_conexao_mais_antiga() {
    let mut w = World::happy();
    let s = fetch(&w.clone().serve()).unwrap();
    assert_eq!(s.updated_at, Some(datetime!(2026-12-17 10:00 UTC)));

    let mut older = item("UPDATED", "SUCCESS");
    older["lastUpdatedAt"] = json!("2026-12-16T08:30:00.000Z");
    w.items.insert(ITEM_B.into(), older);
    let s = fetch_items(&w.serve(), &[ITEM_A, ITEM_B]).unwrap();
    assert_eq!(s.updated_at, Some(datetime!(2026-12-16 08:30 UTC)));
}

#[test]
fn sem_a_data_de_uma_conexao_a_sincronizacao_segue_sem_data() {
    for bad in [Value::Null, json!("ontem"), json!(5)] {
        let mut w = World::happy();
        let mut other = item("UPDATED", "SUCCESS");
        other["lastUpdatedAt"] = bad;
        w.items.insert(ITEM_B.into(), other);
        let s = fetch_items(&w.serve(), &[ITEM_A, ITEM_B]).unwrap();
        assert_eq!(s.updated_at, None);
        assert_eq!(s.transactions.len(), 3);
    }
}

// ---------- fatura em aberto (CB2) ----------

fn open_bill(server: &FakePluggy) -> rust_decimal::Decimal {
    let s = fetch(server).unwrap();
    s.cards
        .iter()
        .find(|c| c.id == "acc-card")
        .unwrap()
        .open_bill
}

#[test]
fn a_fatura_em_aberto_tira_as_parcelas_futuras_do_balance() {
    // Limite usado 1000; parcelas futuras de 250 e 150.
    let server = card_world().serve();
    assert_eq!(open_bill(&server), dec!(600));
}

#[test]
fn as_parcelas_futuras_do_cartao_vem_com_o_sinal_do_dominio_pi1() {
    let mut w = card_world();
    let mut usd = card_tx("c7", json!(20), "2027-03-15", "PENDING", None);
    usd["currencyCode"] = json!("USD");
    usd["amountInAccountCurrency"] = json!(100);
    w.transactions.get_mut("acc-card").unwrap()[1].push(usd);
    let s = fetch(&w.serve()).unwrap();
    let card = s.cards.iter().find(|c| c.id == "acc-card").unwrap();
    let got: Vec<_> = card
        .future_installments
        .iter()
        .map(|i| (i.date, i.amount, i.currency.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (date!(2027 - 01 - 15), dec!(-250), "BRL"),
            (date!(2027 - 02 - 15), dec!(-150), "BRL"),
            (date!(2027 - 03 - 15), dec!(-100), "BRL"),
        ]
    );
}

#[test]
fn pendente_de_hoje_entra_e_parcelas_futuras_nao_pp1() {
    let server = card_world().serve();
    let s = fetch(&server).unwrap();
    let ids: Vec<&str> = s.transactions.iter().map(|t| t.id.as_str()).collect();
    assert!(ids.contains(&"c4"), "pendente com data de hoje");
    for future in ["c5", "c6"] {
        assert!(!ids.contains(&future), "{future}");
    }
    assert!(ids.contains(&"c1"));
    assert_eq!(tx_by_id(&s, "c4").amount, dec!(-50));
}

#[test]
fn pendente_de_amanha_fica_so_na_fatura_pp1() {
    let mut w = card_world();
    w.transactions.get_mut("acc-card").unwrap()[1].push(card_tx(
        "c9",
        json!(70),
        "2026-12-18",
        "PENDING",
        None,
    ));
    let server = w.serve();
    let s = fetch(&server).unwrap();
    assert!(s.transactions.iter().all(|t| t.id != "c9"));
    assert_eq!(open_bill(&server), dec!(530));
}

#[test]
fn parcela_futura_em_dolar_conta_em_reais() {
    let mut w = card_world();
    let mut usd = card_tx("c7", json!(20), "2027-03-15", "PENDING", None);
    usd["currencyCode"] = json!("USD");
    usd["amountInAccountCurrency"] = json!(100);
    w.transactions.get_mut("acc-card").unwrap()[1].push(usd);
    assert_eq!(open_bill(&w.serve()), dec!(500));
}

#[test]
fn a_fatura_nunca_fica_negativa() {
    let mut w = card_world();
    w.transactions.get_mut("acc-card").unwrap()[1].push(card_tx(
        "c8",
        json!(5000),
        "2027-04-15",
        "PENDING",
        None,
    ));
    assert_eq!(open_bill(&w.serve()), dec!(0));
}

#[test]
fn pendente_de_hoje_e_parcela_de_conta_corrente_nao_mudam_a_fatura() {
    let mut w = card_world();
    // Pendente com data futura numa conta corrente: não é do cartão.
    let mut bank = tx("b9", "acc-checking", json!(-300), "AGENDADO");
    bank["date"] = json!("2027-01-10T12:00:00.000Z");
    bank["status"] = json!("PENDING");
    w.transactions
        .insert("acc-checking".into(), vec![vec![bank]]);
    assert_eq!(open_bill(&w.serve()), dec!(600));
}

// ---------- valor aplicado (CX6) ----------

#[test]
fn o_valor_aplicado_vem_do_amount_original_cx6() {
    let mut w = World::happy();
    let mut with = position("pa", json!(1050.25));
    with["amountOriginal"] = json!(1000.10);
    let mut null = position("pb", json!(30));
    null["amountOriginal"] = Value::Null;
    w.investments
        .insert(ITEM_A.into(), vec![with, null, position("pc", json!(5))]);
    let s = fetch(&w.serve()).unwrap();
    let applied = |id: &str| {
        s.positions
            .as_ref()
            .unwrap()
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .applied
    };
    assert_eq!(applied("pa"), Some(dec!(1000.10)));
    assert_eq!(applied("pb"), None);
    assert_eq!(applied("pc"), None);
}

// ---------- diagnóstico das caixinhas (CX2) ----------

fn invested(id: &str, kind: &str, subtype: &str, balance: Value, original: Value) -> Value {
    let mut p = position(id, balance);
    p["type"] = json!(kind);
    p["subtype"] = json!(subtype);
    p["amountOriginal"] = original;
    p
}

fn boxes_world() -> World {
    let mut w = World::happy();
    w.investments.insert(
        ITEM_A.into(),
        vec![
            invested("i1", "FIXED_INCOME", "CDB", json!(1050), json!(1000)),
            invested("i2", "FIXED_INCOME", "CDB", json!(300), json!(300)),
            invested("i3", "FIXED_INCOME", "LCI", json!(80), Value::Null),
            invested("i4", "EQUITY", "STOCK", json!(500), json!("abc")),
            invested("i5", "<script>", "x y", json!(10), Value::Null),
        ],
    );
    w
}

fn diagnose_positions(server: &FakePluggy) -> adapters::PositionDiagnosis {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    server
        .connector()
        .position_diagnosis(&secret(), &ids, TODAY)
        .unwrap()
}

#[test]
fn diagnostico_conta_investimentos_por_tipo_e_valor_aplicado_cx2() {
    let d = diagnose_positions(&boxes_world().serve());
    assert_eq!(d.investments, 5);
    let kinds: Vec<(&str, usize)> = d.by_kind.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    assert_eq!(
        kinds,
        [
            ("EQUITY / STOCK", 1),
            ("FIXED_INCOME / CDB", 2),
            ("FIXED_INCOME / LCI", 1),
            ("OUTRO / OUTRO", 1),
        ]
    );
    assert_eq!(d.with_amount_original, 2, "só números contam");
    assert_eq!(d.amount_original_differs, 1, "aplicado diferente do saldo");
    assert_eq!(d.savings_accounts, 1);
}

#[test]
fn diagnostico_conta_grupos_de_renda_fixa_pelo_nome_cx2b() {
    let mut w = World::happy();
    let named = |id: &str, name: &str, kind: &str, balance: Value, original: Value| {
        let mut p = invested(id, kind, "CDB", balance, original);
        p["name"] = json!(name);
        p
    };
    w.investments.insert(
        ITEM_A.into(),
        vec![
            named(
                "a1",
                "CAIXINHA VIAGEM",
                "FIXED_INCOME",
                json!(110),
                json!(100),
            ),
            named(
                "a2",
                "CAIXINHA VIAGEM",
                "FIXED_INCOME",
                json!(50),
                json!(50),
            ),
            named(
                "a3",
                " Caixinha Viagem ",
                "FIXED_INCOME",
                json!(20),
                json!(20),
            ),
            named("b1", "RESERVA", "FIXED_INCOME", json!(300), json!(290)),
            named("b2", "RESERVA", "FIXED_INCOME", json!(10), Value::Null),
            named("c1", "CDB AVULSO", "FIXED_INCOME", json!(70), json!(70)),
            named("s1", "CAIXINHA VIAGEM", "EQUITY", json!(500), json!(400)),
        ],
    );
    let d = diagnose_positions(&w.serve());
    assert_eq!(d.fixed_income_names, 3);
    assert_eq!(d.largest_name_group, 3);
    assert_eq!(d.names_with_several_positions, 2);
    let differs: Vec<(&str, usize)> = d
        .amount_original_differs_by_kind
        .iter()
        .map(|(k, n)| (k.as_str(), *n))
        .collect();
    assert_eq!(differs, [("EQUITY / CDB", 1), ("FIXED_INCOME / CDB", 2)]);
    let text = format!("{d:?}");
    for secret in ["VIAGEM", "RESERVA", "AVULSO", "a1"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn diagnostico_das_caixinhas_nao_mostra_ids_nomes_nem_valores_cx2() {
    let text = format!("{:?}", diagnose_positions(&boxes_world().serve()));
    for secret in ["i1", "Fundo", "ITUB4", "1050", "1000", "script", "acc-"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn diagnostico_das_caixinhas_com_credencial_recusada_falha_cx2() {
    let server = boxes_world().serve();
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    let wrong = CredentialSecret::open_finance(CLIENT_ID, "outro").unwrap();
    assert_eq!(
        server
            .connector()
            .position_diagnosis(&wrong, &ids, TODAY)
            .unwrap_err(),
        SourceError::Unauthorized
    );
}

// ---------- procurar os nomes das caixinhas (CX2c) ----------

fn named_world() -> World {
    let mut w = World::happy();
    let mut a = invested("p1", "FIXED_INCOME", "CDB", json!(100), json!(100));
    a["name"] = json!("CDB BANCO X");
    a["metadata"] = json!({"label": "VIAGEM CHILE FERIAS"});
    let mut b = invested("p2", "FIXED_INCOME", "CDB", json!(50), json!(50));
    b["name"] = json!("RESERVA DE EMERGENCIA");
    w.investments.insert(ITEM_A.into(), vec![a, b]);
    let mut out = tx(
        "t1",
        "acc-checking",
        json!(-300),
        "Aplicação caixinha Reserva de Emergência",
    );
    out["date"] = json!("2026-12-10T00:00:00.000Z");
    let mut back = tx(
        "t2",
        "acc-checking",
        json!(80),
        "Resgate RESERVA  DE EMERGENCIA",
    );
    back["date"] = json!("2026-12-11T00:00:00.000Z");
    let mut again = tx(
        "t3",
        "acc-checking",
        json!(-100),
        "PIX reserva de emergencia",
    );
    again["date"] = json!("2026-12-12T00:00:00.000Z");
    w.transactions
        .insert("acc-checking".into(), vec![vec![out, back, again]]);
    w
}

fn search(server: &FakePluggy, names: &[&str]) -> Vec<adapters::BoxNameMatch> {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    server
        .connector()
        .box_name_search(&secret(), &ids, TODAY, &names)
        .unwrap()
}

#[test]
fn procura_cada_nome_nos_investimentos_e_no_extrato_cx2c() {
    let found = search(
        &named_world().serve(),
        &[
            "Viajem Chile férias",
            "Viagem Chile férias",
            "Reserva de Emergência",
            "Carro novo",
        ],
    );
    let shown: Vec<(usize, usize, Vec<&str>, usize, usize)> = found
        .iter()
        .map(|m| {
            (
                m.box_number,
                m.positions,
                m.position_fields.iter().map(String::as_str).collect(),
                m.outflows,
                m.inflows,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (1, 0, vec![], 0, 0),
            (2, 1, vec!["metadata.label"], 0, 0),
            (3, 1, vec!["name"], 2, 1),
            (4, 0, vec![], 0, 0),
        ]
    );
}

#[test]
fn a_procura_nao_mostra_nomes_ids_nem_valores_cx2c() {
    let text = format!(
        "{:?}",
        search(&named_world().serve(), &["Reserva de Emergência"])
    );
    for secret in ["RESERVA", "Reserva", "p2", "t1", "300", "CDB"] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn nome_curto_demais_nao_e_procurado_cx2c() {
    let found = search(&named_world().serve(), &["  ", "a"]);
    assert!(
        found
            .iter()
            .all(|m| m.positions == 0 && m.outflows == 0 && m.inflows == 0)
    );
}

// ---------- destino e Debug (PL5) ----------

#[test]
fn endereco_de_teste_so_local() {
    for ok in ["http://127.0.0.1:8080", "http://localhost:1"] {
        assert!(PluggyConnector::with_loopback(ok).is_ok(), "{ok}");
    }
    for bad in [
        "https://api.pluggy.ai",
        "http://api.pluggy.ai",
        "http://127.0.0.1.evil.com:80",
        "http://localhost.evil.com:80",
        "http://user@127.0.0.1:80",
        "http://127.0.0.1:80/caminho",
        "http://127.0.0.1",
        "ftp://127.0.0.1:21",
    ] {
        assert!(PluggyConnector::with_loopback(bad).is_err(), "{bad}");
    }
}

#[test]
fn debug_nao_mostra_nada_sensivel() {
    let connector = PluggyConnector::new();
    let text = format!("{connector:?}");
    assert!(!text.contains(CLIENT_SECRET) && !text.contains(API_KEY));
}

// ---------- API real (manual) ----------

/// Mede a fatura de cada cartão com os dados reais (CB1). Mostra só
/// contagens e proporções. Rode como o teste dos sinais, abaixo, trocando o
/// nome do teste por `diagnostico_da_fatura_com_os_dados_reais`.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn diagnostico_da_fatura_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let cards = PluggyConnector::new()
        .card_diagnosis(&secret, &ids, today)
        .unwrap();
    for (i, card) in cards.iter().enumerate() {
        println!("cartão {}: {card:#?}", i + 1);
    }
}

/// Confere a regra do ciclo da fatura com os dados reais (BC2): só contagens
/// e proporções. Passe também os dias da sua fatura, `CARD_CLOSING_DAY=1
/// CARD_DUE_DAY=8`, e rode como o teste dos sinais, abaixo, com o nome
/// `diagnostico_do_ciclo_com_os_dados_reais`.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn diagnostico_do_ciclo_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let day = |name: &str| std::env::var(name).unwrap().parse::<u8>().unwrap();
    let cycle = ingestion::BillingCycle::new(day("CARD_CLOSING_DAY"), day("CARD_DUE_DAY")).unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let cards = PluggyConnector::new()
        .billing_cycle_diagnosis(&secret, &ids, today, cycle)
        .unwrap();
    for (i, card) in cards.iter().enumerate() {
        println!("cartão {}: {card:#?}", i + 1);
    }
}

/// Como as caixinhas chegam (CX2): só contagens. Rode como o teste da fatura,
/// trocando o nome do teste por `diagnostico_das_caixinhas_com_os_dados_reais`.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn diagnostico_das_caixinhas_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let d = PluggyConnector::new()
        .position_diagnosis(&secret, &ids, today)
        .unwrap();
    println!("{d:#?}");
}

/// Procura os nomes das suas caixinhas (CX2c): só contagens e nomes de
/// campos. Passe os nomes separados por `;`, como no app do banco:
/// `BOX_NAMES='Caixinha 1;Caixinha 2'`, e rode como o teste da fatura,
/// trocando o nome do teste por `procura_das_caixinhas_com_os_dados_reais`.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn procura_das_caixinhas_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let names: Vec<String> = std::env::var("BOX_NAMES")
        .unwrap()
        .split(';')
        .map(str::to_owned)
        .collect();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let found = PluggyConnector::new()
        .box_name_search(&secret, &ids, today, &names)
        .unwrap();
    println!("{found:#?}");
}

/// Confere os sinais com os dados reais (PL4). Não imprime valores.
///
/// Rode na sua máquina, sem deixar o segredo no histórico do shell:
/// ```text
/// read -rs PLUGGY_CLIENT_SECRET && export PLUGGY_CLIENT_SECRET
/// PLUGGY_CLIENT_ID=... PLUGGY_ITEM_IDS=id1,id2 \
///   cargo test -p adapters --test pluggy -- --ignored --nocapture
/// ```
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn sinais_conferem_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let connector = PluggyConnector::new();
    let today = time::OffsetDateTime::now_utc().date();
    let s = connector.source(&secret, &ids, today).fetch().unwrap();

    let card_tx: Vec<_> = s
        .transactions
        .iter()
        .filter(|t| t.card_id.is_some())
        .collect();
    let card_out = card_tx
        .iter()
        .filter(|t| t.amount.is_sign_negative())
        .count();
    let bank_tx: Vec<_> = s
        .transactions
        .iter()
        .filter(|t| t.account_id.is_some())
        .collect();
    let bank_out = bank_tx
        .iter()
        .filter(|t| t.amount.is_sign_negative())
        .count();
    println!(
        "contas: {}, cartões: {}, transações de cartão: {} ({} saídas), de conta: {} ({} saídas), posições: {:?}",
        s.accounts.len(),
        s.cards.len(),
        card_tx.len(),
        card_out,
        bank_tx.len(),
        bank_out,
        s.positions.as_ref().map(Vec::len),
    );
    for card in &s.cards {
        assert!(
            !card.open_bill.is_sign_negative(),
            "fatura negativa: o sinal do balance está invertido"
        );
    }
    if !card_tx.is_empty() {
        assert!(
            card_out * 2 > card_tx.len(),
            "a maioria das transações do cartão deveria ser saída"
        );
    }
}

// ---------- de onde vem o nome de quem mandou uma TED ou um DOC (TD1) ----------

fn from_payer(mut t: Value, method: Option<&str>, payer: Option<&str>) -> Value {
    t["paymentData"] = json!({
        "paymentMethod": method,
        "payer": {
            "name": payer,
            "documentNumber": {"type": "CNPJ", "value": "12.345.678/0001-90"},
        },
        "receiver": null,
    });
    t
}

fn transfers_world() -> World {
    let mut w = World::happy();
    let by_method = from_payer(
        tx("t1", "acc-checking", json!(5000), "TED RECEBIDA"),
        Some("TED"),
        Some("ACME LTDA"),
    );
    let name_in_text = from_payer(
        tx("t2", "acc-checking", json!(300), "TED ACME LTDA"),
        Some("TED"),
        Some("Acme Ltda"),
    );
    let mut by_operation = tx("t3", "acc-checking", json!(200), "CREDITO EM CONTA");
    by_operation["operationType"] = json!("DOC");
    let by_text = tx("t4", "acc-checking", json!(150), "DOC CRED BENEFICIO");
    let pix = from_payer(
        tx("t5", "acc-checking", json!(70), "PIX RECEBIDO"),
        Some("PIX"),
        Some("FULANO"),
    );
    let ted_out = from_payer(
        tx("t6", "acc-checking", json!(-900), "TED ENVIADA"),
        Some("TED"),
        Some("EU MESMA"),
    );
    let document = tx("t7", "acc-checking", json!(40), "DOCUMENTO DEVOLVIDO");
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            by_method,
            name_in_text,
            by_operation,
            by_text,
            pix,
            ted_out,
            document,
        ]],
    );
    w.transactions.insert(
        "acc-card".into(),
        vec![vec![from_payer(
            tx("t8", "acc-card", json!(10), "TED ESTORNO"),
            Some("TED"),
            Some("LOJA"),
        )]],
    );
    w
}

fn diagnose_transfers(server: &FakePluggy) -> adapters::TransferDiagnosis {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    server
        .connector()
        .transfer_diagnosis(&secret(), &ids, TODAY)
        .unwrap()
}

#[test]
fn diagnostico_conta_as_entradas_por_ted_e_doc_td1() {
    let d = diagnose_transfers(&transfers_world().serve());
    assert_eq!(d.inflows, 6, "só entradas das contas, sem o cartão");
    assert_eq!(d.payment_methods.get("TED"), Some(&2));
    assert_eq!(d.payment_methods.get("PIX"), Some(&1));
    assert_eq!(d.payment_methods.get("SEM"), Some(&3));
    assert_eq!(d.operation_types.get("DOC"), Some(&1));

    assert_eq!(d.ted.by_payment_method, 2);
    assert_eq!(d.ted.by_operation_type, 0);
    assert_eq!(d.ted.by_description, 0);
    assert_eq!(d.ted.with_payer_name, 2);
    assert_eq!(d.ted.payer_name_in_description, 1);
    assert_eq!(d.ted.payer_name_in_description_raw, 1);
    assert_eq!(d.ted.with_payer_document, 2);
    assert_eq!(d.ted.text_fields.get("paymentData.payer.name"), Some(&2));
    assert_eq!(d.ted.text_fields.get("description"), Some(&2));

    assert_eq!(d.doc.by_payment_method, 0);
    assert_eq!(d.doc.by_operation_type, 1);
    assert_eq!(d.doc.by_description, 1, "DOCUMENTO não é DOC");
    assert_eq!(d.doc.with_payer_name, 0);
    assert_eq!(d.doc.text_fields.get("paymentData.payer.name"), None);
}

#[test]
fn diagnostico_das_transferencias_nao_mostra_nomes_ids_nem_valores_td1() {
    let text = format!("{:?}", diagnose_transfers(&transfers_world().serve()));
    for secret in [
        "ACME",
        "Acme",
        "FULANO",
        "LOJA",
        "RECEBIDA",
        "BENEFICIO",
        "12.345",
        "5000",
        "t1",
        "acc-",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
}

#[test]
fn diagnostico_das_transferencias_com_credencial_recusada_falha_td1() {
    let server = transfers_world().serve();
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    let wrong = CredentialSecret::open_finance(CLIENT_ID, "outro").unwrap();
    assert_eq!(
        server
            .connector()
            .transfer_diagnosis(&wrong, &ids, TODAY)
            .unwrap_err(),
        SourceError::Unauthorized
    );
}

/// Onde vem o nome de quem mandou as suas TEDs e DOCs (TD1): só contagens e
/// nomes de campos. Rode como o teste da fatura, trocando o nome do teste por
/// `transferencias_com_os_dados_reais`.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn transferencias_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let d = PluggyConnector::new()
        .transfer_diagnosis(&secret, &ids, today)
        .unwrap();
    println!("{d:#?}");
}

// ---------- o formato das entradas de um dia (TD2) ----------

fn on(mut t: Value, date: &str) -> Value {
    t["date"] = json!(date);
    t
}

fn day_world() -> World {
    let mut w = World::happy();
    let mut ted = on(
        tx("t1", "acc-checking", json!(5000), "CREDITO ACME LTDA"),
        "2026-12-02T03:00:00.000Z",
    );
    ted["paymentData"] = json!({
        "paymentMethod": "OTHER",
        "payer": {
            "name": "ACME LTDA",
            "routingNumber": "001",
            "documentNumber": {"type": "CNPJ", "value": "12.345.678/0001-90"},
        },
    });
    ted["operationType"] = json!("OUTROS");
    let before = on(
        tx("t2", "acc-checking", json!(30), "PIX FULANO"),
        "2026-12-01T12:00:00.000Z",
    );
    let far = on(
        tx("t3", "acc-checking", json!(40), "PIX LONGE"),
        "2026-11-20T12:00:00.000Z",
    );
    let out = on(
        tx("t4", "acc-checking", json!(-90), "PADARIA"),
        "2026-12-02T12:00:00.000Z",
    );
    let mut odd_bank = on(
        tx("t5", "acc-checking", json!(10), "ESTORNO"),
        "2026-12-03T12:00:00.000Z",
    );
    odd_bank["paymentData"] = json!({"payer": {"routingNumber": "ACME 001"}});
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![ted, before, far, out, odd_bank]],
    );
    w
}

fn inflows_around(server: &FakePluggy) -> Vec<adapters::InflowShape> {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    server
        .connector()
        .inflows_around(&secret(), &ids, TODAY, date!(2026 - 12 - 02))
        .unwrap()
}

#[test]
fn mostra_o_formato_das_entradas_um_dia_antes_e_depois_td2() {
    let found = inflows_around(&day_world().serve());
    let dates: Vec<String> = found.iter().map(|s| s.date.clone()).collect();
    assert_eq!(dates, ["2026-12-01", "2026-12-02", "2026-12-03"]);
    let ted = &found[1];
    assert_eq!(ted.payment_method, "OTHER");
    assert_eq!(ted.operation_type, "OUTROS");
    assert!(ted.payer_name);
    assert!(ted.payer_name_in_description);
    assert!(ted.payer_document);
    assert_eq!(ted.payer_bank.as_deref(), Some("001"));
    assert!(ted.text_fields.contains("paymentData.payer.name"));
    assert_eq!(found[0].payment_method, "SEM");
    assert!(!found[0].payer_name);
    assert_eq!(found[2].payer_bank, None, "só dígitos de código de banco");
}

#[test]
fn o_formato_das_entradas_nao_mostra_nomes_ids_nem_valores_td2() {
    let text = format!("{:?}", inflows_around(&day_world().serve()));
    for secret in [
        "ACME", "FULANO", "CREDITO", "ESTORNO", "12.345", "5000", "t1", "acc-",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
}

/// O formato das entradas perto de um dia (TD2), como `DAY=AAAA-MM-DD`:
/// só datas, rótulos da Pluggy, código do banco e nomes de campos.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn entradas_do_dia_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let day = time::Date::parse(
        &std::env::var("DAY").unwrap(),
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let found = PluggyConnector::new()
        .inflows_around(&secret, &ids, today, day)
        .unwrap();
    println!("{found:#?}");
}

// ---------- as horas das transações (HR1) ----------

fn time_world() -> World {
    let mut w = World::happy();
    w.transactions.insert(
        "acc-checking".into(),
        vec![vec![
            on(
                tx("t1", "acc-checking", json!(-5000), "PADARIA"),
                "2026-12-10T00:00:00.000Z",
            ),
            on(
                tx("t2", "acc-checking", json!(30), "PIX FULANO"),
                "2026-11-20T12:00:00.000Z",
            ),
        ]],
    );
    let mut pending = on(
        tx("t3", "acc-card", json!(77), "LOJA"),
        "2026-12-09T21:40:00-03:00",
    );
    pending["status"] = json!("PENDING");
    let mut odd = on(
        tx("t4", "acc-card", json!(78), "LOJA"),
        "2026-12-09T03:00:00.000Z",
    );
    odd["status"] = json!("ACME LTDA");
    w.transactions
        .insert("acc-card".into(), vec![vec![pending, odd]]);
    w
}

fn time_diagnosis(server: &FakePluggy) -> adapters::TimeDiagnosis {
    let ids = [ConnectionId::new(ITEM_A).unwrap()];
    server
        .connector()
        .time_diagnosis(&secret(), &ids, TODAY, date!(2026 - 12 - 09))
        .unwrap()
}

#[test]
fn mostra_a_hora_em_utc_das_transacoes_perto_do_dia_hr1() {
    let d = time_diagnosis(&time_world().serve());
    let near: Vec<(bool, &str, &str)> = d
        .near_day
        .iter()
        .map(|t| (t.is_card, t.status, t.utc.as_str()))
        .collect();
    assert_eq!(
        near,
        [
            (true, "OUTRO", "2026-12-09 03:00:00"),
            (false, "POSTED", "2026-12-10 00:00:00"),
            (true, "PENDING", "2026-12-10 00:40:00"),
        ]
    );
    assert_eq!(d.account_times["00:00:00"], 1);
    assert_eq!(d.account_times["com hora"], 1);
    assert_eq!(d.card_times["03:00:00"], 1);
    assert_eq!(d.card_times["com hora"], 1);
}

#[test]
fn as_horas_nao_mostram_nomes_ids_nem_valores_hr1() {
    let text = format!("{:?}", time_diagnosis(&time_world().serve()));
    for secret in [
        "PADARIA", "FULANO", "LOJA", "ACME", "5000", "77", "t1", "acc-",
    ] {
        assert!(!text.contains(secret), "{secret}");
    }
}

/// As horas das transações perto de um dia (HR1), como `DAY=AAAA-MM-DD`: só
/// conta ou cartão, o estado, a data e a hora.
#[test]
#[ignore = "chama a API real do Pluggy com a sua credencial"]
fn horas_com_os_dados_reais() {
    let id = std::env::var("PLUGGY_CLIENT_ID").unwrap();
    let key = zeroize::Zeroizing::new(std::env::var("PLUGGY_CLIENT_SECRET").unwrap());
    let items = std::env::var("PLUGGY_ITEM_IDS").unwrap();
    let day = time::Date::parse(
        &std::env::var("DAY").unwrap(),
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .unwrap();
    let secret = CredentialSecret::open_finance(&id, &key).unwrap();
    let ids: Vec<ConnectionId> = items
        .split(',')
        .map(|i| ConnectionId::new(i).unwrap())
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let d = PluggyConnector::new()
        .time_diagnosis(&secret, &ids, today, day)
        .unwrap();
    println!("{d:#?}");
}

// ---------- a classe do investimento (AC2) ----------

#[test]
fn the_class_comes_from_type_and_subtype_ac2() {
    use ingestion::AssetClass as Class;
    let cases = [
        (
            json!("FIXED_INCOME"),
            json!("CDB"),
            Some(Class::FixedIncome),
        ),
        (json!("FIXED_INCOME"), Value::Null, Some(Class::FixedIncome)),
        (json!("EQUITY"), json!("STOCK"), Some(Class::Stock)),
        (
            json!("EQUITY"),
            json!("REAL_ESTATE_FUND"),
            Some(Class::RealEstateFund),
        ),
        (json!("EQUITY"), Value::Null, Some(Class::Other)),
        (json!("EQUITY"), json!("BDR"), Some(Class::Other)),
        (json!("EQUITY"), json!({"x": 1}), Some(Class::Other)),
        (json!("MUTUAL_FUND"), json!("STOCK"), Some(Class::Other)),
        (Value::Null, json!("STOCK"), None),
        (json!(7), json!("STOCK"), None),
    ];
    let mut w = World::happy();
    let mut list: Vec<Value> = cases
        .iter()
        .enumerate()
        .map(|(i, (kind, subtype, _))| {
            let mut p = position(&format!("p{i}"), json!(10));
            p["type"] = kind.clone();
            p["subtype"] = subtype.clone();
            p
        })
        .collect();
    let mut absent = position("absent", json!(10));
    absent.as_object_mut().unwrap().remove("type");
    list.push(absent);
    w.investments.insert(ITEM_A.into(), list);
    let positions = fetch(&w.serve()).unwrap().positions.unwrap();
    let class = |id: &str| positions.iter().find(|p| p.id == id).unwrap().asset_class;
    for (i, (kind, subtype, expected)) in cases.iter().enumerate() {
        assert_eq!(class(&format!("p{i}")), *expected, "{kind} / {subtype}");
    }
    assert_eq!(class("absent"), None);
}

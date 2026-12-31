//! Comando SyncOpenFinance contra uma fonte falsa (I1, I3, I4, I7, D2).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use std::cell::RefCell;

use common::*;
use ingestion::{
    AccountId, AccountKind, CardRepository, Classification, IngestionEvent, Money, NewTransaction,
    OpenFinanceSource, SourceAccount, SourceCard, SourceError, SourceInstallment, SourcePosition,
    SourceSnapshot, SourceTransaction, SyncError, Transaction, TransactionId,
    TransactionRepository, TransactionSource, in_memory::InMemoryIngestionStore, sync_open_finance,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

struct FakeSource(RefCell<Result<SourceSnapshot, SourceError>>);

impl FakeSource {
    fn new(snapshot: SourceSnapshot) -> Self {
        Self(RefCell::new(Ok(snapshot)))
    }
    fn failing(error: SourceError) -> Self {
        Self(RefCell::new(Err(error)))
    }
    fn set(&self, snapshot: SourceSnapshot) {
        *self.0.borrow_mut() = Ok(snapshot);
    }
}

impl OpenFinanceSource for FakeSource {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        self.0.borrow().clone()
    }
}

fn src_account(id: &str, balance: Decimal) -> SourceAccount {
    SourceAccount {
        id: id.into(),
        name: format!("Conta {id}"),
        kind: AccountKind::Checking,
        balance,
        currency: "BRL".into(),
    }
}

fn src_tx(
    id: &str,
    account: &str,
    date: Date,
    amount: Decimal,
    description: &str,
) -> SourceTransaction {
    SourceTransaction {
        id: id.into(),
        account_id: Some(account.into()),
        card_id: None,
        date,
        amount,
        currency: "BRL".into(),
        description: description.into(),
        category: Some("Mercado".into()),
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

fn named(mut t: SourceTransaction, name: &str) -> SourceTransaction {
    t.counterparty_name = Some(name.into());
    t
}

fn identified(events: &[IngestionEvent]) -> Vec<(String, String, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            IngestionEvent::CounterpartyIdentified {
                transaction_id,
                counterparty_name,
                is_internal_transfer,
                ..
            } => Some((
                transaction_id.as_str().to_owned(),
                counterparty_name.as_str().to_owned(),
                *is_internal_transfer,
            )),
            _ => None,
        })
        .collect()
}

fn snapshot(accounts: Vec<SourceAccount>, transactions: Vec<SourceTransaction>) -> SourceSnapshot {
    SourceSnapshot {
        accounts,
        cards: vec![],
        transactions,
        positions: Some(vec![]),
        ..SourceSnapshot::default()
    }
}

fn imported(events: &[IngestionEvent]) -> Vec<(String, bool, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            IngestionEvent::TransactionImported {
                transaction_id,
                is_internal_transfer,
                is_cash_withdrawal,
                ..
            } => Some((
                transaction_id.as_str().to_owned(),
                *is_internal_transfer,
                *is_cash_withdrawal,
            )),
            _ => None,
        })
        .collect()
}

fn kind(e: &IngestionEvent) -> &'static str {
    match e {
        IngestionEvent::AccountBalanceUpdated { .. } => "account",
        IngestionEvent::CardFetched { .. } => "card",
        IngestionEvent::CardBillsUpdated { .. } => "bills",
        IngestionEvent::TransactionImported { .. } => "imported",
        IngestionEvent::TransactionReclassified { .. } => "reclassified",
        IngestionEvent::CounterpartyIdentified { .. } => "identified",
        IngestionEvent::TransactionDateCorrected { .. } => "date",
        IngestionEvent::CategoryChanged { .. } => "category",
        IngestionEvent::CashExpenseRecorded { .. } => "cash",
        IngestionEvent::InvestmentPositionUpdated { .. } => "position",
    }
}

#[test]
fn importa_transacoes_novas_e_atualiza_contas() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(3000))],
        vec![
            src_tx("t1", "a", TODAY, dec!(-50), "Padaria"),
            src_tx("t2", "a", TODAY, dec!(-30), "Mercado"),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.imported, 2);
    assert_eq!(report.rejected, 0);
    let outbox = store.outbox().unwrap();
    assert_eq!(imported(&outbox).len(), 2);
    assert!(outbox.iter().any(|e| kind(e) == "account"));
}

#[test]
fn sincronizar_de_novo_nao_duplica_nada() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(3000))],
        vec![src_tx("t1", "a", TODAY, dec!(-50), "Padaria")],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    let before = store.outbox().unwrap().len();
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.imported, 0);
    assert_eq!(report.duplicates, 1);
    assert_eq!(store.outbox().unwrap().len(), before, "nenhum evento novo");
}

#[test]
fn transacoes_vao_da_mais_antiga_para_a_mais_nova_e_antes_de_saldos_d2() {
    let store = InMemoryIngestionStore::default();
    let mut snap = snapshot(
        vec![src_account("a", dec!(3000))],
        vec![
            src_tx("novo", "a", TODAY, dec!(-1), "B"),
            src_tx("velho", "a", date!(2026 - 12 - 01), dec!(-1), "A"),
        ],
    );
    snap.cards = vec![SourceCard {
        id: "k".into(),
        name: "Visa".into(),
        open_bill: dec!(100),
        currency: "BRL".into(),
        future_installments: vec![],
    }];
    snap.positions = Some(vec![SourcePosition {
        id: "p".into(),
        asset_name: "CDB".into(),
        ticker: None,
        quantity: dec!(1),
        value: dec!(10),
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    }]);
    sync_open_finance(&FakeSource::new(snap), &store, NOW).unwrap();

    let outbox = store.outbox().unwrap();
    let kinds: Vec<_> = outbox.iter().map(kind).collect();
    assert_eq!(
        kinds,
        ["imported", "imported", "account", "card", "position"]
    );
    let ids: Vec<_> = imported(&outbox).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(ids, ["velho", "novo"]);
}

#[test]
fn duplicata_dentro_da_mesma_sincronizacao_entra_uma_vez_i4() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(3000))],
        vec![
            src_tx("c1", "a", TODAY, dec!(-6), "Café"),
            src_tx("c2", "a", TODAY, dec!(-6), "CAFÉ"),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.duplicates), (1, 1));
}

#[test]
fn par_entre_contas_na_mesma_sincronizacao_marca_as_duas_i3() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(1000)), src_account("b", dec!(500))],
        vec![
            src_tx("out", "a", TODAY, dec!(-500), "TED"),
            src_tx("in", "b", TODAY, dec!(500), "TED RECEBIDA"),
        ],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    let got = imported(&store.outbox().unwrap());
    assert!(got.iter().all(|(_, internal, _)| *internal), "{got:?}");
}

#[test]
fn par_com_transacao_de_outra_sincronizacao_reclassifica_a_antiga_i3() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(1000)), src_account("b", dec!(500))];
    let source = FakeSource::new(snapshot(
        accounts.clone(),
        vec![src_tx("out", "a", TODAY, dec!(-500), "TED")],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(
        imported(&store.outbox().unwrap()),
        [("out".to_owned(), false, false)]
    );

    source.set(snapshot(
        accounts,
        vec![src_tx(
            "in",
            "b",
            date!(2026 - 12 - 18),
            dec!(500),
            "TED RECEBIDA",
        )],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.reclassified, 1);
    let outbox = store.outbox().unwrap();
    assert!(imported(&outbox).contains(&("in".to_owned(), true, false)));
    assert!(outbox.iter().any(|e| matches!(e,
        IngestionEvent::TransactionReclassified { transaction_id, is_internal_transfer: true, .. }
            if transaction_id.as_str() == "out")));
}

#[test]
fn contraparte_de_outra_pessoa_impede_o_par_i3() {
    let store = InMemoryIngestionStore::default();
    let mut pix = src_tx("in", "b", TODAY, dec!(50), "PIX RECEBIDO");
    pix.counterparty_is_self = Some(false);
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(1000)), src_account("b", dec!(500))],
        vec![src_tx("out", "a", TODAY, dec!(-50), "LOJA"), pix],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert!(
        imported(&store.outbox().unwrap())
            .iter()
            .all(|(_, internal, _)| !internal)
    );
}

#[test]
fn regras_de_transferencia_interna_sao_aplicadas_na_importacao() {
    let store = InMemoryIngestionStore::default();
    let mut card_purchase = src_tx("compra", "a", TODAY, dec!(-80), "LOJA");
    card_purchase.account_id = None;
    card_purchase.card_id = Some("k".into());
    let mut snap = snapshot(
        vec![src_account("a", dec!(1000))],
        vec![
            src_tx("saque", "a", TODAY, dec!(-200), "SAQUE 24H"),
            card_purchase,
        ],
    );
    snap.cards = vec![SourceCard {
        id: "k".into(),
        name: "Visa".into(),
        open_bill: dec!(80),
        currency: "BRL".into(),
        future_installments: vec![],
    }];
    sync_open_finance(&FakeSource::new(snap), &store, NOW).unwrap();
    let got = imported(&store.outbox().unwrap());
    assert!(got.contains(&("saque".to_owned(), true, true)));
    assert!(got.contains(&("compra".to_owned(), false, false)));
}

#[test]
fn itens_invalidos_sao_descartados_e_contados_sem_travar_o_resto() {
    let store = InMemoryIngestionStore::default();
    let mut both = src_tx("both", "a", TODAY, dec!(-1), "X");
    both.card_id = Some("k".into());
    let mut neither = src_tx("neither", "a", TODAY, dec!(-2), "X");
    neither.account_id = None;
    let unknown_account = src_tx("unknown", "zzz", TODAY, dec!(-3), "X");
    let control = src_tx("control", "a", TODAY, dec!(-4), "A\u{1b}[31mB");
    let mut bad_currency = src_tx("currency", "a", TODAY, dec!(-5), "X");
    bad_currency.currency = "reais".into();
    let empty_id = src_tx("", "a", TODAY, dec!(-6), "X");
    let mut bad_account = src_account("bad", dec!(1));
    bad_account.name = "\n".into();

    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(1000)), bad_account],
        vec![
            both,
            neither,
            unknown_account,
            control,
            bad_currency,
            empty_id,
            src_tx("ok", "a", TODAY, dec!(-7), "Padaria"),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.imported, 1);
    assert_eq!(report.rejected, 7);
}

#[test]
fn posicao_que_sumiu_vira_zero_e_posicao_igual_nao_gera_evento_i7() {
    let store = InMemoryIngestionStore::default();
    let pos = |id: &str| SourcePosition {
        id: id.into(),
        asset_name: "Ação".into(),
        ticker: Some("itub4".into()),
        quantity: dec!(10),
        value: dec!(350),
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    };
    let mut snap = snapshot(vec![], vec![]);
    snap.positions = Some(vec![pos("p1"), pos("p2")]);
    let source = FakeSource::new(snap.clone());
    sync_open_finance(&source, &store, NOW).unwrap();
    let before = store.outbox().unwrap().len();

    snap.positions = Some(vec![pos("p1")]);
    source.set(snap);
    // CX1: só no terceiro dia em falta.
    sync_open_finance(&source, &store, NOW).unwrap();
    sync_open_finance(&source, &store, NOW + time::Duration::hours(1)).unwrap();
    sync_open_finance(&source, &store, NOW + time::Duration::days(1)).unwrap();
    assert_eq!(
        store.outbox().unwrap().len(),
        before,
        "dois dias: nada muda"
    );
    sync_open_finance(&source, &store, NOW + time::Duration::days(2)).unwrap();
    let new_events: Vec<_> = store.outbox().unwrap().into_iter().skip(before).collect();
    assert!(matches!(new_events.as_slice(),
        [IngestionEvent::InvestmentPositionUpdated { investment_position_id, value, ticker, .. }]
            if investment_position_id.as_str() == "p2" && value.amount().is_zero() && ticker == "ITUB4"));

    sync_open_finance(&source, &store, NOW + time::Duration::days(3)).unwrap();
    assert_eq!(
        store.outbox().unwrap().len(),
        before + 1,
        "zerada uma vez só"
    );
}

#[test]
fn falha_na_fonte_nao_grava_nada() {
    let store = InMemoryIngestionStore::default();
    let err = sync_open_finance(&FakeSource::failing(SourceError::Unauthorized), &store, NOW)
        .unwrap_err();
    assert_eq!(err, SyncError::Source(SourceError::Unauthorized));
    assert!(store.outbox().unwrap().is_empty());
}

#[test]
fn resposta_grande_demais_e_recusada_inteira() {
    let store = InMemoryIngestionStore::default();
    let tx = src_tx("t", "a", TODAY, dec!(-1), "X");
    let source = FakeSource::new(snapshot(vec![src_account("a", dec!(1))], vec![tx; 20_001]));
    let err = sync_open_finance(&source, &store, NOW).unwrap_err();
    assert_eq!(err, SyncError::Source(SourceError::InvalidResponse));
    assert!(store.outbox().unwrap().is_empty());
}

#[test]
fn transacao_ja_gravada_forma_par_com_uma_so_i3() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![
        src_account("a", dec!(1)),
        src_account("b", dec!(1)),
        src_account("c", dec!(1)),
    ];
    let source = FakeSource::new(snapshot(
        accounts.clone(),
        vec![src_tx("out", "a", TODAY, dec!(-500), "TED")],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();

    source.set(snapshot(
        accounts,
        vec![
            src_tx("in-b", "b", TODAY, dec!(500), "TED B"),
            // Um dia depois: sem empate, "out" prefere "in-b".
            src_tx("in-c", "c", date!(2026 - 12 - 18), dec!(500), "TED C"),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.reclassified, 1);
    let internal_new: Vec<_> = imported(&store.outbox().unwrap())
        .into_iter()
        .filter(|(id, internal, _)| id.starts_with("in-") && *internal)
        .collect();
    assert_eq!(internal_new, [("in-b".to_owned(), true, false)]);
}

fn src_pos(id: &str, currency: &str) -> SourcePosition {
    SourcePosition {
        id: id.into(),
        asset_name: "CDB".into(),
        ticker: None,
        quantity: dec!(1),
        value: dec!(1000),
        applied: None,
        asset_class: None,
        currency: currency.into(),
    }
}

#[test]
fn posicao_rejeitada_nao_e_zerada_como_se_tivesse_sumido_i7() {
    let store = InMemoryIngestionStore::default();
    let mut snap = snapshot(vec![], vec![]);
    snap.positions = Some(vec![src_pos("p1", "BRL")]);
    let source = FakeSource::new(snap.clone());
    sync_open_finance(&source, &store, NOW).unwrap();
    let before = store.outbox().unwrap().len();

    snap.positions = Some(vec![src_pos("p1", "real")]);
    source.set(snap);
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.rejected, 1);
    assert_eq!(store.outbox().unwrap().len(), before, "nada zerado");
}

#[test]
fn sincronizacao_sem_posicoes_buscadas_nao_zera_o_patrimonio_i7() {
    let store = InMemoryIngestionStore::default();
    let mut snap = snapshot(vec![], vec![]);
    snap.positions = Some(vec![src_pos("p1", "BRL")]);
    let source = FakeSource::new(snap.clone());
    sync_open_finance(&source, &store, NOW).unwrap();
    let before = store.outbox().unwrap().len();

    snap.positions = None; // a busca de investimentos falhou ou não foi feita
    source.set(snap);
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(store.outbox().unwrap().len(), before);
}

#[test]
fn empate_de_par_visto_de_qualquer_lado_nao_marca_nenhum_i3() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![
            src_account("a", dec!(1)),
            src_account("b", dec!(1)),
            src_account("c", dec!(1)),
        ],
        vec![
            src_tx("out", "a", TODAY, dec!(-500), "TED"),
            src_tx("in-c", "c", date!(2026 - 12 - 16), dec!(500), "TED C"),
            src_tx("in-b", "b", date!(2026 - 12 - 18), dec!(500), "TED B"),
        ],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    let got = imported(&store.outbox().unwrap());
    assert!(got.iter().all(|(_, internal, _)| !internal), "{got:?}");
}

#[test]
fn contraparte_de_outra_pessoa_impede_o_par_tambem_em_outra_sincronizacao_i3() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(1)), src_account("b", dec!(1))];
    let mut pix = src_tx("pix", "b", TODAY, dec!(50), "PIX AMIGO");
    pix.counterparty_is_self = Some(false);
    let source = FakeSource::new(snapshot(accounts.clone(), vec![pix]));
    sync_open_finance(&source, &store, NOW).unwrap();

    source.set(snapshot(
        accounts,
        vec![src_tx("out", "a", TODAY, dec!(-50), "LOJA")],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.reclassified, 0);
    assert!(
        imported(&store.outbox().unwrap())
            .iter()
            .all(|(_, internal, _)| !internal)
    );
}

#[test]
fn conexao_vencida_nao_grava_nada() {
    let store = InMemoryIngestionStore::default();
    let err = sync_open_finance(
        &FakeSource::failing(SourceError::ConnectionExpired),
        &store,
        NOW,
    )
    .unwrap_err();
    assert_eq!(err, SyncError::Source(SourceError::ConnectionExpired));
    assert!(store.outbox().unwrap().is_empty());
}

// ---------- compra pendente do cartão que depois é lançada (PP1) ----------

fn card_tx(id: &str, amount: Decimal, description: &str) -> SourceTransaction {
    SourceTransaction {
        account_id: None,
        card_id: Some("card".into()),
        ..src_tx(id, "card", TODAY, amount, description)
    }
}

fn with_card(transactions: Vec<SourceTransaction>) -> SourceSnapshot {
    SourceSnapshot {
        cards: vec![SourceCard {
            id: "card".into(),
            name: "Cartão".into(),
            open_bill: dec!(80),
            currency: "BRL".into(),
            future_installments: vec![],
        }],
        ..snapshot(vec![], transactions)
    }
}

#[test]
fn pendente_lancada_depois_com_o_mesmo_id_e_outro_valor_entra_uma_vez_pp1() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(with_card(vec![card_tx("c1", dec!(-80), "LOJA")]));
    sync_open_finance(&source, &store, NOW).unwrap();
    source.set(with_card(vec![card_tx("c1", dec!(-79.90), "LOJA LTDA")]));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 1));
    assert_eq!(imported(&store.outbox().unwrap()).len(), 1);
}

#[test]
fn pendente_recriada_com_outro_id_e_o_mesmo_conteudo_entra_uma_vez_pp1() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(with_card(vec![card_tx("c1", dec!(-80), "LOJA")]));
    sync_open_finance(&source, &store, NOW).unwrap();
    source.set(with_card(vec![card_tx("c2", dec!(-80), "LOJA")]));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 1));
    assert_eq!(imported(&store.outbox().unwrap()).len(), 1);
}

#[test]
fn sincronizacao_sem_a_lista_de_investimentos_nao_conta_dia_em_falta_cx1() {
    let store = InMemoryIngestionStore::default();
    let pos = SourcePosition {
        id: "p1".into(),
        asset_name: "Caixinha".into(),
        ticker: None,
        quantity: dec!(1),
        value: dec!(800),
        applied: None,
        asset_class: None,
        currency: "BRL".into(),
    };
    let mut snap = snapshot(vec![], vec![]);
    snap.positions = Some(vec![pos]);
    let source = FakeSource::new(snap.clone());
    sync_open_finance(&source, &store, NOW).unwrap();
    let before = store.outbox().unwrap().len();
    snap.positions = None;
    source.set(snap);
    for day in 0..5 {
        sync_open_finance(&source, &store, NOW + time::Duration::days(day)).unwrap();
    }
    assert_eq!(store.outbox().unwrap().len(), before);
}

#[test]
fn a_sincronizacao_guarda_o_valor_aplicado_cx6() {
    let store = InMemoryIngestionStore::default();
    let mut snap = snapshot(vec![], vec![]);
    snap.positions = Some(vec![SourcePosition {
        id: "p1".into(),
        asset_name: "CDB".into(),
        ticker: None,
        quantity: dec!(1),
        value: dec!(1050),
        applied: Some(dec!(1000)),
        asset_class: None,
        currency: "BRL".into(),
    }]);
    sync_open_finance(&FakeSource::new(snap), &store, NOW).unwrap();
    assert!(store.outbox().unwrap().iter().any(|e| matches!(e,
        IngestionEvent::InvestmentPositionUpdated { applied: Some(a), .. } if a.amount() == dec!(1000))));
}

// ---------- o nome de quem pagou ou recebeu (CP1, CP2) ----------

fn stored_name(store: &InMemoryIngestionStore, id: &str) -> Option<String> {
    use ingestion::TransactionRepository;
    store
        .transaction_by_id(&tx_id(id))
        .unwrap()
        .unwrap()
        .counterparty_name()
        .map(|n| n.as_str().to_owned())
}

#[test]
fn transacao_nova_entra_com_o_nome_da_contraparte_cp1() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(3000))],
        vec![named(
            src_tx("ted", "a", TODAY, dec!(5000), "TED RECEBIDA"),
            "  Acme Ltda ",
        )],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(stored_name(&store, "ted").as_deref(), Some("Acme Ltda"));
    let outbox = store.outbox().unwrap();
    assert!(outbox.iter().any(|e| matches!(e,
        IngestionEvent::TransactionImported { counterparty_name: Some(n), .. }
            if n.as_str() == "Acme Ltda")));
    assert!(identified(&outbox).is_empty(), "o nome veio na importação");
}

#[test]
fn nome_invalido_nao_impede_a_importacao_cp1() {
    let store = InMemoryIngestionStore::default();
    let long = "A".repeat(201);
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(3000))],
        vec![
            named(src_tx("t1", "a", TODAY, dec!(10), "UM"), "ACME\u{7}"),
            named(src_tx("t2", "a", TODAY, dec!(20), "DOIS"), &long),
            named(src_tx("t3", "a", TODAY, dec!(30), "TRES"), "   "),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.imported, 3);
    assert_eq!(report.rejected, 0);
    for id in ["t1", "t2", "t3"] {
        assert_eq!(stored_name(&store, id), None, "{id}");
    }
}

#[test]
fn sincronizacao_completa_o_nome_de_transacao_ja_gravada_uma_vez_cp2() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(3000))];
    let ted = src_tx(
        "ted",
        "a",
        date!(2026 - 12 - 02),
        dec!(5000),
        "TED RECEBIDA",
    );
    let source = FakeSource::new(snapshot(accounts.clone(), vec![ted.clone()]));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(stored_name(&store, "ted"), None);

    source.set(snapshot(
        accounts.clone(),
        vec![named(ted.clone(), "ACME LTDA")],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.imported, 0, "não duplica");
    assert_eq!(report.duplicates, 1);
    assert_eq!(report.identified, 1);
    assert_eq!(stored_name(&store, "ted").as_deref(), Some("ACME LTDA"));
    assert_eq!(
        identified(&store.outbox().unwrap()),
        [("ted".to_owned(), "ACME LTDA".to_owned(), false)]
    );

    let before = store.outbox().unwrap().len();
    source.set(snapshot(accounts, vec![named(ted, "OUTRO NOME")]));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.identified, 0);
    assert_eq!(store.outbox().unwrap().len(), before, "nenhum evento novo");
    assert_eq!(stored_name(&store, "ted").as_deref(), Some("ACME LTDA"));
}

#[test]
fn nome_so_vai_para_a_transacao_de_mesmo_id_e_mesmo_hash_cp2() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(3000))];
    let source = FakeSource::new(snapshot(
        accounts.clone(),
        vec![src_tx("t1", "a", TODAY, dec!(100), "CREDITO")],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();

    // Outro id com o mesmo conteúdo: duplicata, mas não é a mesma transação.
    source.set(snapshot(
        accounts,
        vec![named(
            src_tx("t9", "a", TODAY, dec!(100), "CREDITO"),
            "ACME",
        )],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.duplicates, 1);
    assert_eq!(report.identified, 0);
    assert_eq!(stored_name(&store, "t1"), None);
    assert!(identified(&store.outbox().unwrap()).is_empty());
}

#[test]
fn nome_completado_sai_com_a_marca_interna_da_mesma_sincronizacao_cp2() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(1000)), src_account("b", dec!(500))];
    let out = src_tx("out", "a", TODAY, dec!(-500), "TED");
    let source = FakeSource::new(snapshot(accounts.clone(), vec![out.clone()]));
    sync_open_finance(&source, &store, NOW).unwrap();

    source.set(snapshot(
        accounts,
        vec![
            named(out, "EU MESMA"),
            src_tx("in", "b", date!(2026 - 12 - 18), dec!(500), "TED RECEBIDA"),
        ],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.reclassified, 1);
    let outbox = store.outbox().unwrap();
    assert_eq!(
        identified(&outbox),
        [("out".to_owned(), "EU MESMA".to_owned(), true)]
    );
    let kinds: Vec<_> = outbox.iter().map(kind).collect();
    let reclassified = kinds.iter().position(|k| *k == "reclassified").unwrap();
    let named_at = kinds.iter().position(|k| *k == "identified").unwrap();
    assert!(reclassified < named_at, "{kinds:?}");
}

#[test]
fn mesmo_id_com_o_conteudo_de_outra_transacao_nao_recebe_o_nome_cp2() {
    let store = InMemoryIngestionStore::default();
    let accounts = vec![src_account("a", dec!(3000))];
    let source = FakeSource::new(snapshot(
        accounts.clone(),
        vec![
            src_tx("t1", "a", TODAY, dec!(100), "CREDITO X"),
            src_tx("t2", "a", TODAY, dec!(200), "CREDITO Y"),
        ],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();

    // O id de t1 com o conteúdo (o hash) de t2.
    source.set(snapshot(
        accounts,
        vec![named(
            src_tx("t1", "a", TODAY, dec!(200), "CREDITO Y"),
            "ACME",
        )],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.identified, 0);
    assert_eq!(stored_name(&store, "t1"), None);
    assert_eq!(stored_name(&store, "t2"), None);
}

// ---------- a classe do investimento (AC4) ----------

#[test]
fn the_sync_classifies_a_position_that_already_exists_ac4() {
    let store = InMemoryIngestionStore::default();
    let mut snap = snapshot(vec![], vec![]);
    let mut pos = src_pos("p1", "BRL");
    snap.positions = Some(vec![pos.clone()]);
    let source = FakeSource::new(snap.clone());
    sync_open_finance(&source, &store, NOW).unwrap();
    pos.asset_class = Some(ingestion::AssetClass::FixedIncome);
    snap.positions = Some(vec![pos]);
    source.set(snap);
    for _ in 0..2 {
        sync_open_finance(&source, &store, NOW).unwrap();
    }
    let classes: Vec<_> = store
        .outbox()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            IngestionEvent::InvestmentPositionUpdated { asset_class, .. } => Some(*asset_class),
            _ => None,
        })
        .collect();
    assert_eq!(classes, [None, Some(ingestion::AssetClass::FixedIncome)]);
}

// ---------- parcelas futuras do cartão (PI1) ----------

fn installment(amount: Decimal, description: &str) -> SourceInstallment {
    SourceInstallment {
        date: date!(2027 - 01 - 10),
        amount,
        currency: "BRL".into(),
        description: description.into(),
        category: None,
    }
}

fn card_with(installments: Vec<SourceInstallment>) -> SourceSnapshot {
    let mut snap = with_card(vec![]);
    snap.cards[0].future_installments = installments;
    snap
}

#[test]
fn parcelas_futuras_sao_trocadas_inteiras_sem_evento_nem_transacao_pi1() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(card_with(vec![installment(dec!(-50), "TENIS 2/3")]));
    sync_open_finance(&source, &store, NOW).unwrap();
    let events = store.outbox().unwrap().len();
    let kept = || {
        store.all_cards().unwrap()[0]
            .future_installments()
            .iter()
            .map(|i| (i.description.clone(), i.category.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(), [("TENIS 2/3".to_owned(), "Outros".to_owned())]);

    source.set(card_with(vec![installment(dec!(-50), "TENIS 3/3")]));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(kept(), [("TENIS 3/3".to_owned(), "Outros".to_owned())]);
    assert_eq!(store.outbox().unwrap().len(), events, "nenhum evento novo");
    let far = store
        .transactions_between(date!(2026 - 01 - 01), date!(2027 - 12 - 31))
        .unwrap();
    assert!(far.is_empty(), "não vira transação");
}

#[test]
fn parcela_invalida_e_recusada_sem_perder_o_cartao_pi1() {
    let store = InMemoryIngestionStore::default();
    let mut foreign = installment(dec!(-1), "X");
    foreign.currency = "reais".into();
    let source = FakeSource::new(card_with(vec![
        installment(dec!(-1), "A\u{1b}[31mB"),
        foreign,
        installment(dec!(-2), "BOA"),
    ]));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.rejected, 2);
    let cards = store.all_cards().unwrap();
    assert_eq!(cards[0].future_installments().len(), 1);
    assert_eq!(cards[0].open_bill().amount(), dec!(80));
}

#[test]
fn parcelas_demais_recusam_a_resposta_pi1() {
    let store = InMemoryIngestionStore::default();
    let many = vec![installment(dec!(-1), "X"); 20_001];
    let result = sync_open_finance(&FakeSource::new(card_with(many)), &store, NOW);
    assert_eq!(
        result.unwrap_err(),
        SyncError::Source(SourceError::InvalidResponse)
    );
}

// ---------- regra nova numa transação já gravada (RV2) ----------

/// Grava `description` como as regras antigas gravavam: sem marca nenhuma.
fn stored_unmarked(store: &InMemoryIngestionStore, id: &str, amount: Decimal, description: &str) {
    let new = NewTransaction {
        transaction_id: TransactionId::new(id).unwrap(),
        source: TransactionSource::Account(AccountId::new("a").unwrap()),
        date: TODAY,
        amount: Money::new(amount, "BRL").unwrap(),
        description: description.into(),
        category: "Mercado".into(),
        counterparty_is_self: None,
        counterparty_name: None,
    };
    let mut tx = Transaction::import(new, Classification::default(), NOW).unwrap();
    TransactionRepository::add(store, &mut tx).unwrap();
}

fn is_internal(store: &InMemoryIngestionStore, id: &str) -> bool {
    store
        .transaction_by_id(&TransactionId::new(id).unwrap())
        .unwrap()
        .unwrap()
        .is_internal_transfer()
}

#[test]
fn compra_de_renda_variavel_ja_gravada_e_reclassificada_uma_vez_rv2() {
    let store = InMemoryIngestionStore::default();
    let description = "Compra de Renda Variável";
    stored_unmarked(&store, "acao", dec!(-300), description);
    stored_unmarked(&store, "pao", dec!(-10), "PADARIA");
    stored_unmarked(&store, "saque", dec!(-50), "SAQUE 24H");
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(1000))],
        vec![
            src_tx("acao", "a", TODAY, dec!(-300), description),
            src_tx("pao", "a", TODAY, dec!(-10), "PADARIA"),
            src_tx("saque", "a", TODAY, dec!(-50), "SAQUE 24H"),
        ],
    ));
    let first = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((first.reclassified, first.duplicates), (1, 3));
    assert!(is_internal(&store, "acao"));
    assert!(!is_internal(&store, "pao"));
    assert!(!is_internal(&store, "saque"), "a carteira não muda");

    let second = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(second.reclassified, 0);
}

#[test]
fn a_reclassificada_pela_regra_nao_forma_par_com_uma_nova_rv2() {
    let store = InMemoryIngestionStore::default();
    let description = "Compra de Renda Variável";
    stored_unmarked(&store, "acao", dec!(-300), description);
    let source = FakeSource::new(snapshot(
        vec![src_account("a", dec!(1000)), src_account("b", dec!(500))],
        vec![
            src_tx("acao", "a", TODAY, dec!(-300), description),
            src_tx("pix", "b", TODAY, dec!(300), "PIX RECEBIDO"),
        ],
    ));
    sync_open_finance(&source, &store, NOW).unwrap();
    assert!(is_internal(&store, "acao"));
    assert!(!is_internal(&store, "pix"), "o Pix é dinheiro novo");
}

// ---------- a data em São Paulo (HR3, HR4) ----------

const NIGHT: Date = date!(2026 - 12 - 16);

/// As transações, com o dia em que a versão anterior as lia.
fn formerly(mut s: SourceSnapshot, dates: &[(&str, Date)]) -> SourceSnapshot {
    s.former_dates = dates.iter().map(|(id, d)| ((*id).into(), *d)).collect();
    s
}

fn stored(store: &InMemoryIngestionStore, id: &str) -> Transaction {
    store
        .transaction_by_id(&TransactionId::new(id).unwrap())
        .unwrap()
        .unwrap()
}

/// Grava as compras no dia errado, como a versão anterior.
fn synced_before(transactions: Vec<SourceTransaction>) -> (InMemoryIngestionStore, FakeSource) {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(snapshot(vec![src_account("a", dec!(3000))], transactions));
    sync_open_finance(&source, &store, NOW).unwrap();
    (store, source)
}

#[test]
fn a_compra_gravada_no_dia_seguinte_volta_para_o_dia_dela_hr4() {
    let (store, source) = synced_before(vec![src_tx("t", "a", TODAY, dec!(-50), "BAR")]);
    let mut tx = stored(&store, "t");
    tx.change_own_category("Lazer", NOW).unwrap();
    tx.annotate("aniversário").unwrap();
    TransactionRepository::save(&store, &mut tx).unwrap();
    let before = store.outbox().unwrap().len();

    source.set(formerly(
        snapshot(
            vec![src_account("a", dec!(3000))],
            vec![src_tx("t", "a", NIGHT, dec!(-50), "BAR")],
        ),
        &[("t", TODAY)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(
        (report.imported, report.duplicates, report.dates_corrected),
        (0, 1, 1)
    );
    let tx = stored(&store, "t");
    assert_eq!(tx.date(), NIGHT);
    assert_eq!((tx.category(), tx.note()), ("Lazer", Some("aniversário")));
    let events = store.outbox().unwrap();
    assert_eq!(
        events[before..],
        [IngestionEvent::TransactionDateCorrected {
            transaction_id: TransactionId::new("t").unwrap(),
            occurred_on: NOW,
            previous_date: TODAY,
            date: NIGHT,
            amount: Money::new(dec!(-50), "BRL").unwrap(),
            category: "Lazer".into(),
            is_internal_transfer: false,
            is_cash_withdrawal: false,
            card_id: None,
        }]
    );

    let again = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((again.imported, again.dates_corrected), (0, 0));
    assert_eq!(store.outbox().unwrap().len(), events.len());
}

#[test]
fn compras_iguais_em_dias_seguidos_sao_corrigidas_em_cadeia_hr4() {
    let next = date!(2026 - 12 - 18);
    let (store, source) = synced_before(vec![
        src_tx("t1", "a", TODAY, dec!(-5), "METRO"),
        src_tx("t2", "a", next, dec!(-5), "METRO"),
    ]);
    source.set(formerly(
        snapshot(
            vec![],
            vec![
                src_tx("t2", "a", TODAY, dec!(-5), "METRO"),
                src_tx("t1", "a", NIGHT, dec!(-5), "METRO"),
            ],
        ),
        &[("t1", TODAY), ("t2", next)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.dates_corrected), (0, 2));
    assert_eq!(stored(&store, "t1").date(), NIGHT);
    assert_eq!(stored(&store, "t2").date(), TODAY);
}

#[test]
fn se_o_dia_certo_ja_tem_uma_compra_igual_a_data_nao_muda_hr4() {
    let (store, source) = synced_before(vec![
        src_tx("day", "a", NIGHT, dec!(-5), "METRO"),
        src_tx("night", "a", TODAY, dec!(-5), "METRO"),
    ]);
    source.set(formerly(
        snapshot(
            vec![src_account("a", dec!(10))],
            vec![src_tx("night", "a", NIGHT, dec!(-5), "METRO")],
        ),
        &[("night", TODAY)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.dates_corrected), (0, 0));
    assert_eq!(stored(&store, "night").date(), TODAY);
}

#[test]
fn so_corrige_quem_esta_no_dia_antigo_hr4() {
    let other = date!(2026 - 12 - 10);
    let (store, source) = synced_before(vec![src_tx("t", "a", other, dec!(-50), "BAR")]);
    source.set(formerly(
        snapshot(vec![], vec![src_tx("t", "a", NIGHT, dec!(-50), "BAR")]),
        &[("t", TODAY)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!(report.dates_corrected, 0);
    assert_eq!(stored(&store, "t").date(), other);
}

#[test]
fn a_pendente_recriada_com_outro_id_nao_entra_duas_vezes_hr3() {
    let (store, source) = synced_before(vec![src_tx("old", "a", TODAY, dec!(-50), "BAR")]);
    source.set(formerly(
        snapshot(vec![], vec![src_tx("new", "a", NIGHT, dec!(-50), "BAR")]),
        &[("new", TODAY)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.duplicates), (0, 1));
}

#[test]
fn a_compra_da_noite_e_a_igual_do_dia_seguinte_entram_as_duas_hr3() {
    let store = InMemoryIngestionStore::default();
    let source = FakeSource::new(formerly(
        snapshot(
            vec![src_account("a", dec!(3000))],
            vec![
                src_tx("night", "a", NIGHT, dec!(-5), "METRO"),
                src_tx("day", "a", TODAY, dec!(-5), "METRO"),
            ],
        ),
        &[("night", TODAY)],
    ));
    let report = sync_open_finance(&source, &store, NOW).unwrap();
    assert_eq!((report.imported, report.duplicates), (2, 0));
}

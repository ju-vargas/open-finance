//! As faturas com vencimento, publicadas para o limite (BC8, BC10).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod common;

use common::*;
use ingestion::{
    BillingCycle, Card, CardId, CardRepository, DatedBill, IngestionEvent, OpenFinanceSource,
    SourceCard, SourceError, SourceInstallment, SourceSnapshot, SourceTransaction,
    in_memory::InMemoryIngestionStore, sync_open_finance, update_card_bills,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

struct Fixed(SourceSnapshot);

impl OpenFinanceSource for Fixed {
    fn fetch(&self) -> Result<SourceSnapshot, SourceError> {
        Ok(self.0.clone())
    }
}

const TODAY: Date = date!(2026 - 12 - 28);

fn id() -> CardId {
    CardId::new("nu").unwrap()
}

fn purchase(name: &str, on: Date, amount: Decimal) -> SourceTransaction {
    SourceTransaction {
        id: name.into(),
        account_id: None,
        card_id: Some("nu".into()),
        date: on,
        amount,
        currency: "BRL".into(),
        description: name.into(),
        category: None,
        counterparty_is_self: None,
        counterparty_name: None,
    }
}

fn sync(
    store: &InMemoryIngestionStore,
    owed: Decimal,
    transactions: Vec<SourceTransaction>,
    installments: &[(&str, Date, Decimal)],
) {
    let source = Fixed(SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: owed,
            currency: "BRL".into(),
            future_installments: installments
                .iter()
                .map(|(name, date, amount)| SourceInstallment {
                    date: *date,
                    amount: *amount,
                    currency: "BRL".into(),
                    description: (*name).into(),
                    category: None,
                })
                .collect(),
        }],
        transactions,
        ..SourceSnapshot::default()
    });
    sync_open_finance(&source, store, NOW).unwrap();
}

fn set_dates(store: &InMemoryIngestionStore) {
    let mut card: Card = store.card_by_id(&id()).unwrap().unwrap();
    card.set_billing_cycle(BillingCycle::new(4, 10).unwrap());
    CardRepository::save(store, &mut card).unwrap();
}

fn published(store: &InMemoryIngestionStore) -> Vec<Vec<DatedBill>> {
    store
        .outbox()
        .unwrap()
        .into_iter()
        .filter_map(|e| match e {
            IngestionEvent::CardBillsUpdated { bills, .. } => Some(bills),
            _ => None,
        })
        .collect()
}

fn bill(due: Date, owed: Decimal, installments: Decimal, is_open: bool) -> DatedBill {
    DatedBill {
        due,
        owed: brl(owed),
        installments: brl(installments),
        is_open,
    }
}

#[test]
fn faturas_saem_com_o_vencimento_e_so_quando_mudam() {
    let store = InMemoryIngestionStore::default();
    let bought = vec![purchase("A", date!(2027 - 01 - 05), dec!(-50))];
    let parts = [
        ("P 1/2", date!(2027 - 01 - 20), dec!(-30)),
        ("P 2/2", date!(2027 - 02 - 20), dec!(-30)),
    ];
    sync(&store, dec!(1050), bought, &parts);
    let today = date!(2027 - 01 - 06);
    update_card_bills(&store, today, NOW).unwrap();
    assert!(published(&store).is_empty(), "sem as datas");

    set_dates(&store);
    update_card_bills(&store, today, NOW).unwrap();
    let expected = vec![
        bill(date!(2027 - 01 - 10), dec!(1000), dec!(0), false),
        bill(date!(2027 - 02 - 10), dec!(50), dec!(30), true),
        bill(date!(2027 - 03 - 10), dec!(0), dec!(30), false),
    ];
    assert_eq!(published(&store), std::slice::from_ref(&expected));
    update_card_bills(&store, today, NOW).unwrap();
    assert_eq!(published(&store), [expected], "nada mudou");
}

fn arrival(with_dates: bool, amount: Decimal) -> (Option<CardId>, bool) {
    let store = InMemoryIngestionStore::default();
    let part = ("TENIS 2/3", date!(2026 - 12 - 28), dec!(-90));
    sync(&store, dec!(0), vec![], &[part]);
    if with_dates {
        set_dates(&store);
        update_card_bills(&store, date!(2026 - 12 - 27), NOW).unwrap();
    }
    sync(
        &store,
        dec!(90),
        vec![purchase("TENIS 2/3", TODAY, amount)],
        &[],
    );
    store
        .outbox()
        .unwrap()
        .into_iter()
        .find_map(|e| match e {
            IngestionEvent::TransactionImported {
                card_id,
                was_future_installment,
                ..
            } => Some((card_id, was_future_installment)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_parcela_ja_publicada_chega_marcada() {
    assert_eq!(arrival(true, dec!(-90)), (Some(id()), true));
    assert_eq!(
        arrival(true, dec!(-91)),
        (Some(id()), false),
        "outra compra"
    );
    assert_eq!(
        arrival(false, dec!(-90)),
        (Some(id()), false),
        "o limite não a reservou"
    );
}

#[test]
fn faturas_publicadas_sobrevivem_ao_restore() {
    let store = InMemoryIngestionStore::default();
    sync(&store, dec!(10), vec![], &[]);
    set_dates(&store);
    update_card_bills(&store, TODAY, NOW).unwrap();
    let card = store.card_by_id(&id()).unwrap().unwrap();
    assert!(!card.snapshot().dated_bills.is_empty());
    assert_eq!(
        Card::restore(card.snapshot()).unwrap().snapshot(),
        card.snapshot()
    );
}

#[test]
fn o_cartao_so_levanta_o_evento_quando_as_faturas_mudam() {
    let store = InMemoryIngestionStore::default();
    sync(&store, dec!(10), vec![], &[]);
    set_dates(&store);
    let mut card = store.card_by_id(&id()).unwrap().unwrap();
    card.update_bills(&[], TODAY, NOW).unwrap();
    assert_eq!(card.take_events().len(), 1);
    card.update_bills(&[], TODAY, NOW).unwrap();
    assert!(card.take_events().is_empty());
}

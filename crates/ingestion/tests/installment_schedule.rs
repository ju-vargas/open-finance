//! As compras parceladas, fatura a fatura (BC13).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{
    BillingCycle, Card, CardId, CardRepository, InstallmentSchedule, OpenFinanceSource, SourceCard,
    SourceError, SourceInstallment, SourceSnapshot, SourceTransaction,
    in_memory::InMemoryIngestionStore, installment_schedule, sync_open_finance,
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

type Row<'a> = (&'a str, Date, Decimal);

const TODAY: Date = date!(2026 - 12 - 28);

/// Fecha dia 4 e vence dia 10: a fatura aberta vence em 10/01.
fn plan(charged: &[Row], future: &[Row], with_dates: bool) -> Option<InstallmentSchedule> {
    let store = InMemoryIngestionStore::default();
    let source = Fixed(SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Nu".into(),
            open_bill: dec!(0),
            currency: "BRL".into(),
            future_installments: future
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
        transactions: charged
            .iter()
            .enumerate()
            .map(|(i, (name, date, amount))| SourceTransaction {
                id: format!("{i}"),
                account_id: None,
                card_id: Some("nu".into()),
                date: *date,
                amount: *amount,
                currency: "BRL".into(),
                description: (*name).into(),
                category: None,
                counterparty_is_self: None,
                counterparty_name: None,
            })
            .collect(),
        ..SourceSnapshot::default()
    });
    sync_open_finance(&source, &store, NOW).unwrap();
    let mut card: Card = store
        .card_by_id(&CardId::new("nu").unwrap())
        .unwrap()
        .unwrap();
    if with_dates {
        card.set_billing_cycle(BillingCycle::new(4, 10).unwrap());
    }
    installment_schedule(&store, &card, TODAY).unwrap()
}

/// Uma linha como texto: "·" vazio, "~" previsto.
fn cells(s: &InstallmentSchedule, i: usize) -> Vec<String> {
    s.purchases[i]
        .installments
        .iter()
        .map(|c| {
            c.map_or("·".into(), |c| {
                let mark = if c.is_forecast { "~" } else { "" };
                format!("{mark}{}", c.amount.amount().normalize())
            })
        })
        .collect()
}

fn dues(s: &InstallmentSchedule) -> Vec<Date> {
    s.bills.iter().map(|b| b.dates.due).collect()
}

#[test]
fn cada_compra_vai_ate_a_ultima_parcela() {
    let s = plan(
        &[
            ("PADARIA", date!(2026 - 10 - 20), dec!(-7)),
            ("NOTEBOOK 2/5", date!(2026 - 11 - 12), dec!(-400)),
            ("MERCADO", date!(2026 - 11 - 15), dec!(-100)),
            ("ESTORNO", date!(2026 - 11 - 16), dec!(30)),
            ("NOTEBOOK 3/5", date!(2026 - 12 - 12), dec!(-400)),
            ("PADARIA", date!(2026 - 12 - 20), dec!(-10)),
        ],
        &[
            ("NOTEBOOK 4/5", date!(2027 - 01 - 12), dec!(-400)),
            ("NOTEBOOK 5/5", date!(2027 - 02 - 12), dec!(-400.01)),
            ("TENIS 2/2", date!(2027 - 01 - 03), dec!(-90)),
        ],
        true,
    )
    .unwrap();
    assert_eq!(
        dues(&s),
        [
            date!(2026 - 12 - 10),
            date!(2027 - 01 - 10),
            date!(2027 - 02 - 10),
            date!(2027 - 03 - 10),
        ],
        "a de novembro pode estar incompleta"
    );
    let totals: Vec<_> = s
        .bills
        .iter()
        .map(|b| (b.installments.amount(), b.other.amount(), b.is_open))
        .collect();
    assert_eq!(
        totals,
        [
            (dec!(400), dec!(100), false),
            (dec!(490), dec!(10), true),
            (dec!(400), dec!(0), false),
            (dec!(400.01), dec!(0), false),
        ]
    );
    let names: Vec<_> = s.purchases.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["TENIS", "NOTEBOOK"], "primeiro a que acaba antes");
    assert_eq!(cells(&s, 0), ["·", "90", "·", "·"]);
    assert_eq!(cells(&s, 1), ["400", "400", "400", "400.01"]);
    assert_eq!(s.purchases[1].remaining, brl(dec!(800.01)));
    assert_eq!(s.purchases[1].last_due, date!(2027 - 03 - 10));
}

#[test]
fn o_que_o_banco_ainda_nao_informou_sai_do_numero_da_parcela() {
    let s = plan(
        &[],
        &[("NOTEBOOK 4/6", date!(2027 - 01 - 12), dec!(-400))],
        true,
    )
    .unwrap();
    assert_eq!(cells(&s, 0), ["·", "400", "~400", "~400"]);
    assert_eq!(s.purchases[0].last_due, date!(2027 - 04 - 10));
    assert_eq!(s.purchases[0].remaining, brl(dec!(1200)));
}

#[test]
fn uma_compra_que_o_banco_nao_espera_mais_nao_e_prevista() {
    let s = plan(
        &[("NOTEBOOK 3/10", date!(2026 - 12 - 12), dec!(-400))],
        &[],
        true,
    )
    .unwrap();
    assert_eq!(cells(&s, 0), ["400"]);
    assert_eq!(s.purchases[0].remaining, brl(dec!(0)));
}

#[test]
fn duas_compras_na_mesma_loja_ficam_em_linhas_separadas() {
    let on = date!(2027 - 01 - 12);
    let s = plan(
        &[],
        &[
            ("LOJA 2/2", on, dec!(-50)),
            ("LOJA 2/2", on, dec!(-50.5)),
            ("LOJA 2/2", on, dec!(-300)),
            ("LOJA 3/3", on, dec!(-50)),
        ],
        true,
    )
    .unwrap();
    assert_eq!(s.purchases.len(), 4);
}

#[test]
fn sem_numero_o_nome_e_o_valor_juntam_as_parcelas() {
    let s = plan(
        &[],
        &[
            ("CURSO", date!(2027 - 01 - 12), dec!(-60)),
            ("CURSO", date!(2027 - 02 - 12), dec!(-60)),
        ],
        true,
    )
    .unwrap();
    assert_eq!(s.purchases.len(), 1);
    assert_eq!(cells(&s, 0), ["·", "60", "60"]);
}

#[test]
fn sem_datas_ou_sem_parcelas_nao_ha_grafico() {
    let part = [("NOTEBOOK 4/6", date!(2027 - 01 - 12), dec!(-400))];
    assert!(plan(&[], &part, false).is_none());
    let old = [
        ("NOTEBOOK 2/2", date!(2026 - 11 - 12), dec!(-400)),
        ("PADARIA", date!(2026 - 12 - 12), dec!(-4)),
    ];
    assert!(plan(&old, &[], true).is_none());
}

#[test]
fn uma_data_absurda_nao_alonga_a_conta() {
    let s = plan(&[], &[("X", date!(9000 - 01 - 12), dec!(-1))], true).unwrap();
    assert_eq!(s.bills.len(), 110);
}

#[test]
fn valores_diferentes_nao_se_juntam_e_a_que_acabou_so_conta_no_total() {
    let s = plan(
        &[
            ("PADARIA", date!(2026 - 10 - 20), dec!(-7)),
            ("VELHA 2/2", date!(2026 - 11 - 12), dec!(-80)),
            ("LOJA 1/3", date!(2026 - 12 - 12), dec!(-50)),
        ],
        &[
            ("LOJA 2/3", date!(2027 - 01 - 12), dec!(-50)),
            ("LOJA 3/3", date!(2027 - 01 - 15), dec!(-300)),
        ],
        true,
    )
    .unwrap();
    assert_eq!(s.bills[0].installments, brl(dec!(80)));
    let names: Vec<_> = s.purchases.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["LOJA", "LOJA"]);
}

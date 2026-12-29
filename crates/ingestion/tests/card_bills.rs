//! A fatura separada em aberta, fechada e próximas (BC5).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{BillDates, BillingCycle, Card, CardBills, CardId, FutureInstallment, Money};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn card(owed: Decimal, installments: &[(Date, Decimal)]) -> Card {
    let mut card = Card::fetched(CardId::new("nu").unwrap(), "Nu", brl(owed), NOW).unwrap();
    card.set_billing_cycle(BillingCycle::new(4, 10).unwrap());
    card.replace_future_installments(
        installments
            .iter()
            .map(|(date, amount)| FutureInstallment::new(*date, brl(*amount), "X", "Y").unwrap())
            .collect(),
    );
    card
}

fn bills(owed: Decimal, transactions: &[(Date, Decimal)], today: Date) -> CardBills {
    let list: Vec<(Date, Money)> = transactions.iter().map(|(d, a)| (*d, brl(*a))).collect();
    card(owed, &[]).bills(&list, today).unwrap().unwrap()
}

#[test]
fn sem_as_datas_nao_ha_faturas_separadas() {
    let card = Card::fetched(CardId::new("nu").unwrap(), "Nu", brl(dec!(10)), NOW).unwrap();
    assert_eq!(card.bills(&[], date!(2026 - 12 - 28)).unwrap(), None);
}

#[test]
fn compras_desde_o_fechamento_sao_da_fatura_aberta() {
    let b = bills(
        dec!(300),
        &[
            (date!(2026 - 12 - 03), dec!(-900)),
            (date!(2026 - 12 - 04), dec!(-100)),
            (date!(2026 - 12 - 28), dec!(-200)),
        ],
        date!(2026 - 12 - 28),
    );
    assert_eq!(
        b.open.dates,
        BillDates {
            closing: date!(2027 - 01 - 04),
            due: date!(2027 - 01 - 10)
        }
    );
    assert_eq!(b.open.purchases, brl(dec!(300)));
    assert_eq!(b.open.owed, brl(dec!(300)));
    assert_eq!(b.open.paid_ahead, brl(dec!(0)));
    assert_eq!(b.open.carried_over, brl(dec!(0)));
    assert_eq!(b.closed, None);
}

#[test]
fn o_que_passa_das_compras_novas_e_da_fatura_fechada() {
    let b = bills(
        dec!(1050),
        &[(date!(2027 - 01 - 05), dec!(-50))],
        date!(2027 - 01 - 06),
    );
    let closed = b.closed.unwrap();
    assert_eq!(closed.owed, brl(dec!(1000)));
    assert_eq!(closed.dates.closing, date!(2027 - 01 - 04));
    assert_eq!(closed.dates.due, date!(2027 - 01 - 10));
    assert_eq!(b.open.owed, brl(dec!(50)));
    assert_eq!(b.open.dates.due, date!(2027 - 02 - 10));
}

#[test]
fn no_dia_do_fechamento_a_fatura_ja_esta_fechada() {
    let b = bills(
        dec!(1050),
        &[(date!(2027 - 01 - 04), dec!(-50))],
        date!(2027 - 01 - 04),
    );
    assert_eq!(b.closed.unwrap().owed, brl(dec!(1000)));
    assert_eq!(b.open.owed, brl(dec!(50)));
}

#[test]
fn fatura_fechada_paga_some() {
    let b = bills(
        dec!(50),
        &[
            (date!(2027 - 01 - 05), dec!(-50)),
            (date!(2027 - 01 - 08), dec!(1000)),
        ],
        date!(2027 - 01 - 08),
    );
    assert_eq!(b.closed, None);
    assert_eq!(b.open.owed, brl(dec!(50)));
}

#[test]
fn pagamento_antecipado_reduz_o_que_falta_e_nao_as_compras() {
    let b = bills(
        dec!(800),
        &[
            (date!(2026 - 12 - 10), dec!(-2000)),
            (date!(2026 - 12 - 20), dec!(1200)),
        ],
        date!(2026 - 12 - 28),
    );
    assert_eq!(b.open.purchases, brl(dec!(2000)));
    assert_eq!(b.open.paid_ahead, brl(dec!(1200)));
    assert_eq!(b.open.owed, brl(dec!(800)));
    assert_eq!(b.closed, None);
}

#[test]
fn o_banco_pode_vencer_ate_cinco_dias_depois_do_dia_informado() {
    let on = |today| bills(dec!(1000), &[], today);
    assert_eq!(
        on(date!(2027 - 01 - 15)).closed.unwrap().owed,
        brl(dec!(1000))
    );
    let after = on(date!(2027 - 01 - 16));
    assert_eq!(after.closed, None);
    assert_eq!(after.open.owed, brl(dec!(1000)), "o que sobrou é devido");
    assert_eq!(after.open.carried_over, brl(dec!(1000)));
    assert_eq!(after.open.paid_ahead, brl(dec!(0)));
}

#[test]
fn a_soma_das_faturas_e_sempre_a_fatura_em_aberto() {
    for owed in [dec!(0), dec!(-20), dec!(30), dec!(500)] {
        for day in 1..=31 {
            let today = Date::from_calendar_date(2027, time::Month::January, day).unwrap();
            let b = bills(owed, &[(date!(2027 - 01 - 04), dec!(-100))], today);
            let closed = b.closed.map_or(dec!(0), |c| c.owed.amount());
            assert_eq!(b.open.owed.amount() + closed, owed, "{owed} no dia {day}");
        }
    }
}

#[test]
fn parcelas_futuras_vao_para_a_fatura_da_data_delas() {
    let card = card(
        dec!(0),
        &[
            (date!(2027 - 01 - 03), dec!(-10)),
            (date!(2027 - 01 - 04), dec!(-20)),
            (date!(2027 - 02 - 03), dec!(-30)),
            (date!(2027 - 03 - 15), dec!(-40)),
        ],
    );
    let b = card.bills(&[], date!(2026 - 12 - 28)).unwrap().unwrap();
    assert_eq!(b.open.coming, brl(dec!(10)));
    let later: Vec<_> = b
        .later
        .iter()
        .map(|l| (l.dates.due, l.installments.amount()))
        .collect();
    assert_eq!(
        later,
        [
            (date!(2027 - 02 - 10), dec!(50)),
            (date!(2027 - 04 - 10), dec!(40))
        ]
    );
}

#[test]
fn as_datas_sobrevivem_a_uma_sincronizacao_e_nao_levantam_evento() {
    let mut card = card(dec!(100), &[]);
    card.take_events();
    card.set_billing_cycle(BillingCycle::new(5, 12).unwrap());
    assert!(card.take_events().is_empty());
    card.update_from_source("Nu", brl(dec!(200)), NOW).unwrap();
    assert_eq!(
        card.billing_cycle(),
        Some(BillingCycle::new(5, 12).unwrap())
    );
    let restored = Card::restore(card.snapshot()).unwrap();
    assert_eq!(restored.billing_cycle(), card.billing_cycle());
}

#[test]
fn datas_gravadas_invalidas_sao_recusadas() {
    let mut s = card(dec!(1), &[]).snapshot();
    s.billing_cycle.as_mut().unwrap().closing_day = 40;
    assert!(Card::restore(s).is_err());
}

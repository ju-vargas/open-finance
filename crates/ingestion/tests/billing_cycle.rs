//! O ciclo da fatura: em que fatura cai uma compra (BC1).
#![allow(clippy::unwrap_used)]

use ingestion::{BillDates, BillingCycle, IngestionError};
use time::Date;
use time::macros::date;

fn bill(closing_day: u8, due_day: u8, purchase: Date) -> BillDates {
    BillingCycle::new(closing_day, due_day)
        .unwrap()
        .bill_of(purchase)
        .unwrap()
}

fn dates(closing: Date, due: Date) -> BillDates {
    BillDates { closing, due }
}

#[test]
fn compra_antes_do_fechamento_cai_na_fatura_que_fecha_no_mes() {
    let january = dates(date!(2027 - 01 - 04), date!(2027 - 01 - 10));
    assert_eq!(bill(4, 10, date!(2026 - 12 - 04)), january);
    assert_eq!(bill(4, 10, date!(2026 - 12 - 31)), january);
    assert_eq!(bill(4, 10, date!(2027 - 01 - 03)), january);
}

#[test]
fn compra_desde_o_dia_do_fechamento_cai_na_fatura_seguinte() {
    let february = dates(date!(2027 - 02 - 04), date!(2027 - 02 - 10));
    assert_eq!(bill(4, 10, date!(2027 - 01 - 04)), february);
    assert_eq!(bill(4, 10, date!(2027 - 01 - 05)), february);
}

#[test]
fn vencimento_menor_que_o_fechamento_e_do_mes_seguinte() {
    assert_eq!(
        bill(28, 5, date!(2026 - 12 - 20)),
        dates(date!(2026 - 12 - 28), date!(2027 - 01 - 05))
    );
}

#[test]
fn dia_que_o_mes_nao_tem_vale_o_ultimo() {
    assert_eq!(
        bill(31, 10, date!(2027 - 02 - 27)),
        dates(date!(2027 - 02 - 28), date!(2027 - 03 - 10))
    );
    assert_eq!(
        bill(20, 31, date!(2027 - 02 - 10)),
        dates(date!(2027 - 02 - 20), date!(2027 - 02 - 28))
    );
}

#[test]
fn ultimo_fechamento_ate_um_dia() {
    let cycle = BillingCycle::new(4, 10).unwrap();
    let last = |day| cycle.last_closing(day).unwrap();
    assert_eq!(last(date!(2026 - 12 - 28)), date!(2026 - 12 - 04));
    assert_eq!(last(date!(2027 - 01 - 03)), date!(2026 - 12 - 04));
    // As compras do dia do fechamento já são da fatura seguinte.
    assert_eq!(last(date!(2027 - 01 - 04)), date!(2027 - 01 - 04));
    assert_eq!(last(date!(2027 - 01 - 05)), date!(2027 - 01 - 04));
}

#[test]
fn dias_invalidos_sao_recusados() {
    for (closing, due) in [(0, 10), (32, 10), (4, 0), (4, 32), (4, 4)] {
        assert_eq!(
            BillingCycle::new(closing, due).unwrap_err(),
            IngestionError::InvalidBillingCycle
        );
    }
}

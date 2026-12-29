//! Gasto em dinheiro, carteira e receitas esperadas sobrevivem a fechar e
//! reabrir o banco (AP1, P1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;

use adapters::open_app;
use app::{CashExpenseOutcome, Clock};
use common::*;
use rust_decimal_macros::dec;
use time::{Date, OffsetDateTime};

struct FixedClock;

impl Clock for FixedClock {
    fn today(&self) -> Date {
        TODAY
    }
    fn now(&self) -> OffsetDateTime {
        NOW
    }
}

#[test]
fn entries_are_still_there_after_reopening() {
    let (_dir, path) = temp_db();
    let keychain = Arc::new(FakeKeychain::default());
    {
        let opened = open_app(&path, keychain.clone(), FixedClock).unwrap();
        let app = &opened.app;
        app.set_wallet(dec!(200)).unwrap();
        app.register_expected_income("salario", "Salário", dec!(3000), 20, Some("empresa"))
            .unwrap();
        assert_eq!(
            app.record_cash_expense("gasto-1", TODAY, dec!(25), "Feira", "Mercado")
                .unwrap(),
            CashExpenseOutcome::Recorded
        );
    }
    let opened = open_app(&path, keychain, FixedClock).unwrap();
    let app = &opened.app;
    assert_eq!(app.wallet().unwrap(), "175.00");
    let incomes = app.expected_incomes().unwrap();
    assert_eq!(incomes.len(), 1);
    assert_eq!(incomes[0].amount, "3000.00");
    assert_eq!(app.today_limit().unwrap().spent, "25.00");
    // O mesmo envio, depois de reabrir, continua não contando duas vezes.
    assert_eq!(
        app.record_cash_expense("gasto-1", TODAY, dec!(25), "Feira", "Mercado")
            .unwrap(),
        CashExpenseOutcome::AlreadyRecorded
    );
    assert_eq!(app.today_limit().unwrap().spent, "25.00");
}

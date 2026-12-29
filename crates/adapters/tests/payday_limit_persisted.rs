//! O vencimento das contas fixas e o saldo até a véspera de cada receita no
//! banco local (PD3–PD5).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::{AccountId, AccountKind, DailyLimitRepository, ExpectedIncomeId, YearMonth};
use goals::{FixedBill, FixedBillDetails, FixedBillRepository};
use rusqlite::Connection;
use rust_decimal_macros::dec;

fn raw(path: &std::path::Path) -> Connection {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", "07".repeat(32)))
        .unwrap();
    conn
}

fn state(conn: &Connection) -> String {
    conn.query_row("SELECT state FROM daily_limits", [], |r| r.get(0))
        .unwrap()
}

fn money(amount: rust_decimal::Decimal) -> daily_limit::Money {
    daily_limit::Money::new(amount, "BRL").unwrap()
}

fn bill_id(id: &str) -> daily_limit::FixedBillId {
    daily_limit::FixedBillId::new(id).unwrap()
}

#[test]
fn a_format_19_database_gets_the_due_day_of_each_bill() {
    let (_dir, path) = temp_db();
    {
        let store = open(&path);
        let mut rent = FixedBill::register(
            goals::FixedBillId::new("aluguel").unwrap(),
            FixedBillDetails {
                description: "Aluguel",
                amount: goals::Money::new(dec!(900.50), "BRL").unwrap(),
                due_day: 27,
                match_keyword: None,
            },
            NOW,
        )
        .unwrap();
        FixedBillRepository::add(&store, &mut rent).unwrap();
        let mut dl = daily_limit(TODAY);
        // A "luz" não existe mais no Goals: fica sem o dia.
        for id in ["aluguel", "luz"] {
            dl.register_fixed_bill(bill_id(id), money(dec!(900.50)), 1, NOW)
                .unwrap();
        }
        DailyLimitRepository::add(&store, &mut dl).unwrap();
    }
    let conn = raw(&path);
    let old = state(&conn).replace(r#","due_day":1"#, "");
    assert!(!old.contains("due_day"));
    conn.execute("UPDATE daily_limits SET state = ?1", [&old])
        .unwrap();
    conn.execute_batch("PRAGMA user_version = 19;").unwrap();
    drop(conn);

    let store = open(&path);
    let dl = store.by_month(YearMonth::of(TODAY)).unwrap().unwrap();
    let bills = dl.snapshot().fixed_bills;
    let due = |id: &str| bills.get(&bill_id(id)).unwrap().due_day;
    assert_eq!((due("aluguel"), due("luz")), (Some(27), None));
    drop(store);
    let conn = raw(&path);
    assert_eq!(
        state(&conn).replace(r#","due_day":27"#, ""),
        old,
        "o resto da linha não muda"
    );
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 21);
}

#[test]
fn a_row_without_bills_stays_the_same() {
    let (_dir, path) = temp_db();
    DailyLimitRepository::add(&open(&path), &mut daily_limit(TODAY)).unwrap();
    let conn = raw(&path);
    let old = state(&conn);
    conn.execute_batch("PRAGMA user_version = 19;").unwrap();
    drop(conn);
    drop(open(&path));
    assert_eq!(state(&raw(&path)), old);
}

#[test]
fn an_old_row_gets_the_income_horizon_when_it_is_recalculated() {
    let mut dl = daily_limit(TODAY);
    dl.register_expected_income(
        ExpectedIncomeId::new("s").unwrap(),
        "Salário",
        money(dec!(100)),
        5,
        None,
        NOW,
    )
    .unwrap();
    let account = AccountId::new("c").unwrap();
    dl.update_account_balance(
        account.clone(),
        AccountKind::Checking,
        money(dec!(570)),
        NOW,
    )
    .unwrap();
    let mut old = dl.snapshot();
    old.payday_bases.clear();
    let mut read = daily_limit::DailyLimit::restore(old).unwrap();
    assert_eq!(read.today_limit().limit(), money(dec!(38)), "570 ÷ 15");
    read.update_account_balance(account, AccountKind::Checking, money(dec!(570)), NOW)
        .unwrap();
    assert_eq!(read.today_limit().limit(), money(dec!(30)), "570 ÷ 19");
}

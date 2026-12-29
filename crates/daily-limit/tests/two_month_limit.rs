//! O limite com as faturas pelo vencimento: o menor entre os prazos deste mês
//! e o que passa por todo o mês que vem (BC8, BC9, PD1).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

mod common;

use common::*;
use daily_limit::inbound::{CardPurchase, TransactionImported};
use daily_limit::{
    AccountKind, CardId, DailyLimit, DailyLimitError, DailyLimitId, DatedBill, ExpectedIncomeId,
    FixedBillId, Money, YearMonth,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn card() -> CardId {
    CardId::new("nu").unwrap()
}

fn open(due: Date, owed: Decimal, installments: Decimal) -> DatedBill {
    DatedBill {
        due,
        owed: brl(owed),
        installments: brl(installments),
        is_open: true,
    }
}

fn set_bills(dl: &mut DailyLimit, owed: Decimal, bills: Vec<DatedBill>) {
    dl.update_card_open_bill(card(), brl(owed), NOW).unwrap();
    dl.update_card_bills(card(), bills, NOW).unwrap();
}

/// 28/12, R$ 1.000 na conta, fatura de 3.000 que vence em 10/01, salário de
/// 5.000 já recebido em dezembro e 1.500 de contas, já pagas em dezembro.
fn example(cash: Decimal) -> DailyLimit {
    let mut dl = daily_limit_with_balance(date!(2026 - 12 - 28), cash);
    let salary = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(salary.clone(), "Salário", brl(dec!(5000)), 5, None, NOW)
        .unwrap();
    dl.mark_expected_income_received(salary, NOW).unwrap();
    let rent = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(rent.clone(), brl(dec!(1500)), 31, NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(rent, tx_id("pagto-aluguel"), december(), NOW)
        .unwrap();
    set_bills(
        &mut dl,
        dec!(3000),
        vec![open(date!(2027 - 01 - 10), dec!(3000), dec!(0))],
    );
    dl
}

fn limit(dl: &DailyLimit) -> Decimal {
    dl.today_limit().limit().amount()
}

fn next_day_limit(dl: &DailyLimit) -> Decimal {
    dl.days()[1].limit().amount()
}

fn on_card(id: &str, day: Date, amount: Decimal) -> TransactionImported {
    TransactionImported {
        card_purchase: Some(CardPurchase {
            card_id: card(),
            was_future_installment: false,
        }),
        ..spend(id, day, amount)
    }
}

fn next_month_of(dl: &DailyLimit, today: Date) -> DailyLimit {
    let month = YearMonth::of(today);
    DailyLimit::start_next(DailyLimitId::for_month(month), month, today, dl, NOW).unwrap()
}

#[test]
fn next_salary_pays_the_bill_and_must_last_the_whole_next_month() {
    // (1.000 − 3.000 + 5.000 − 1.500) ÷ (4 + 31 + 4 dias): até 4 de fevereiro.
    let dl = example(dec!(1000));
    assert_eq!(limit(&dl), dec!(38.46));
    assert!(dl.days().iter().all(|d| d.limit().amount() == dec!(38.46)));
    assert_eq!(dl.days().len(), 4, "os dias são só os deste mês");
}

#[test]
fn money_that_has_not_arrived_is_not_spent_this_month() {
    // Só 40 na conta até 4 de janeiro: 40 ÷ 8, embora depois sobre.
    let mut dl = example(dec!(40));
    set_bills(
        &mut dl,
        dec!(100),
        vec![open(date!(2027 - 01 - 10), dec!(100), dec!(0))],
    );
    assert_eq!(limit(&dl), dec!(5));
}

#[test]
fn a_bill_due_this_month_leaves_this_months_money() {
    let mut dl = example(dec!(1000));
    set_bills(
        &mut dl,
        dec!(900),
        vec![
            DatedBill {
                is_open: false,
                ..open(date!(2026 - 12 - 30), dec!(900), dec!(0))
            },
            open(date!(2027 - 01 - 30), dec!(0), dec!(0)),
        ],
    );
    assert_eq!(limit(&dl), dec!(12.50)); // (1.000 − 900) ÷ 8
}

#[test]
fn known_installments_are_reserved_until_the_end_of_next_month_only() {
    let mut dl = example(dec!(1000));
    set_bills(
        &mut dl,
        dec!(3000),
        vec![
            open(date!(2027 - 01 - 10), dec!(3000), dec!(350)),
            DatedBill {
                is_open: false,
                ..open(date!(2027 - 02 - 10), dec!(0), dec!(9999))
            },
        ],
    );
    assert_eq!(limit(&dl), dec!(29.48)); // (1.500 − 350) ÷ 39
}

#[test]
fn without_the_dates_nothing_changes() {
    let mut dl = example(dec!(1000));
    set_bills(&mut dl, dec!(3000), vec![]);
    assert_eq!(limit(&dl), dec!(-500));
}

#[test]
fn a_card_without_dates_is_owed_now_even_beside_one_with_dates() {
    let mut dl = example(dec!(1000));
    dl.update_card_open_bill(CardId::new("azul").unwrap(), brl(dec!(960)), NOW)
        .unwrap();
    assert_eq!(limit(&dl), dec!(5)); // (1.000 − 960) ÷ 8
}

#[test]
fn a_card_purchase_lowers_today_and_the_next_days() {
    let mut dl = example(dec!(1000));
    dl.apply_transaction_imported(on_card("tv", date!(2026 - 12 - 28), dec!(350)), NOW)
        .unwrap();
    assert_eq!(limit(&dl), dec!(38.46), "o limite de hoje não anda");
    assert_eq!(dl.today_limit().remaining().amount(), dec!(-311.54));
    // (1.500 − 350) ÷ 38.
    assert_eq!(next_day_limit(&dl), dec!(30.26));

    // A fatura nova traz a mesma compra: ela não conta outra vez.
    set_bills(
        &mut dl,
        dec!(3350),
        vec![open(date!(2027 - 01 - 10), dec!(3350), dec!(0))],
    );
    assert_eq!(limit(&dl), dec!(38.46));
    assert_eq!(next_day_limit(&dl), dec!(30.26));
}

#[test]
fn when_cash_is_short_a_card_purchase_does_not_take_this_months_cash() {
    let mut dl = example(dec!(40));
    set_bills(
        &mut dl,
        dec!(0),
        vec![open(date!(2027 - 01 - 10), dec!(0), dec!(0))],
    );
    let day = date!(2026 - 12 - 28);
    dl.apply_transaction_imported(on_card("a", day, dec!(30)), NOW)
        .unwrap();
    assert_eq!(limit(&dl), dec!(5));
    assert_eq!(dl.today_limit().remaining().amount(), dec!(-25));
    assert_eq!(next_day_limit(&dl), dec!(5));
    set_bills(
        &mut dl,
        dec!(30),
        vec![open(date!(2027 - 01 - 10), dec!(30), dec!(0))],
    );
    assert_eq!(limit(&dl), dec!(5), "a compra não volta ao dinheiro do mês");
    assert_eq!(next_day_limit(&dl), dec!(5));

    // No débito, o dinheiro sai agora: (40 − 30) ÷ 7.
    let mut cash = example(dec!(40));
    set_bills(
        &mut cash,
        dec!(0),
        vec![open(date!(2027 - 01 - 10), dec!(0), dec!(0))],
    );
    cash.apply_transaction_imported(spend("b", day, dec!(30)), NOW)
        .unwrap();
    assert_eq!(next_day_limit(&cash), dec!(1.42));
}

#[test]
fn a_reserved_installment_that_arrives_does_not_change_the_limit() {
    let mut dl = example(dec!(1000));
    let due = date!(2027 - 01 - 10);
    set_bills(&mut dl, dec!(3000), vec![open(due, dec!(3000), dec!(350))]);
    let before = dl.days();
    let mut tx = on_card("p", date!(2026 - 12 - 28), dec!(350));
    tx.card_purchase = Some(CardPurchase {
        card_id: card(),
        was_future_installment: true,
    });
    dl.apply_transaction_imported(tx, NOW).unwrap();
    assert_eq!(dl.days(), before);
    set_bills(&mut dl, dec!(3350), vec![open(due, dec!(3350), dec!(0))]);
    assert_eq!(dl.days(), before);
}

#[test]
fn paying_the_bill_does_not_change_the_limit() {
    let mut dl = example(dec!(5000));
    let due = date!(2027 - 01 - 10);
    set_bills(&mut dl, dec!(3000), vec![open(due, dec!(3000), dec!(0))]);
    let before = limit(&dl);
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(3500)), NOW)
        .unwrap();
    set_bills(&mut dl, dec!(1500), vec![open(due, dec!(1500), dec!(0))]);
    assert_eq!(limit(&dl), before);
}

#[test]
fn the_limit_does_not_jump_when_the_month_turns() {
    let mut dl = example(dec!(1000));
    // Com uma parcela reservada, que também precisa passar para janeiro.
    set_bills(
        &mut dl,
        dec!(3000),
        vec![open(date!(2027 - 01 - 10), dec!(3000), dec!(350))],
    );
    assert_eq!(limit(&dl), dec!(29.48));
    // Gastou o limite em cada um dos 4 dias.
    dl.update_account_balance(
        account(),
        AccountKind::Checking,
        brl(dec!(1000) - dec!(29.48) * dec!(4)),
        NOW,
    )
    .unwrap();
    let january = next_month_of(&dl, date!(2027 - 01 - 01));
    assert_eq!(limit(&january), dec!(29.48));
}

#[test]
fn the_dated_bills_and_the_base_survive_a_restore() {
    let mut dl = example(dec!(40));
    set_bills(
        &mut dl,
        dec!(0),
        vec![open(date!(2027 - 01 - 10), dec!(0), dec!(0))],
    );
    let day = date!(2026 - 12 - 28);
    dl.apply_transaction_imported(on_card("a", day, dec!(5)), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("b", day, dec!(7)), NOW)
        .unwrap();
    let restored = DailyLimit::restore(dl.snapshot()).unwrap();
    assert_eq!(restored.days(), dl.days());
    assert_eq!(restored.snapshot(), dl.snapshot());
}

#[test]
fn a_bill_in_another_currency_is_refused() {
    let mut dl = example(dec!(1000));
    let usd = Money::new(dec!(1), "USD").unwrap();
    let due = date!(2027 - 01 - 10);
    for bill in [
        DatedBill {
            owed: usd,
            ..open(due, dec!(0), dec!(0))
        },
        DatedBill {
            installments: usd,
            ..open(due, dec!(0), dec!(0))
        },
    ] {
        assert_eq!(
            dl.update_card_bills(card(), vec![bill], NOW).unwrap_err(),
            DailyLimitError::CurrencyMismatch
        );
    }
}

#[test]
fn the_breakdown_of_each_horizon_adds_up() {
    let mut dl = example(dec!(1000));
    let day = date!(2026 - 12 - 28);
    dl.apply_transaction_imported(on_card("a", day, dec!(350)), NOW)
        .unwrap();
    set_bills(
        &mut dl,
        dec!(3350),
        vec![open(date!(2027 - 01 - 10), dec!(3350), dec!(35))],
    );
    let parts = dl.breakdown().unwrap();
    assert_eq!(parts.len(), 3);
    let (this, both) = (&parts[0], &parts[1]);
    assert!(!this.until_next_month && both.until_next_month);
    assert_eq!(this.money.amount(), dec!(1000));
    assert_eq!(this.card_bills.unwrap().amount(), dec!(0));
    assert_eq!(this.per_day.amount(), dec!(250));
    assert_eq!(both.money.amount(), dec!(1000));
    assert_eq!(
        both.card_bills.unwrap().amount(),
        dec!(3035),
        "sem a compra de hoje"
    );
    assert_eq!(both.income.amount(), dec!(5000));
    assert_eq!(both.fixed_bills.amount(), dec!(1500));
    assert_eq!(both.days, 39);
    assert_eq!(both.until, date!(2027 - 02 - 04));
    assert_eq!(both.before_income.as_deref(), Some("Salário"));
    assert_eq!(parts[2].until, date!(2027 - 01 - 04));
    assert_eq!(parts[2].per_day.amount(), dec!(125));
    assert_eq!(both.per_day, dl.today_limit().limit());
}

// ---------- a previsão do mês que vem (CL5) ----------

#[test]
fn the_forecast_is_what_the_limit_becomes_when_the_month_turns() {
    let dl = example(dec!(1000));
    let f = dl.forecast_next_month(NOW).unwrap();
    assert_eq!(f.month, YearMonth::of(date!(2027 - 01 - 01)));
    assert_eq!(f.starting_cash.amount(), dec!(846.16), "1.000 − 4 × 38,46");
    assert_eq!(f.income.amount(), dec!(5000));
    assert_eq!(f.card_bills.amount(), dec!(3000));
    assert_eq!(f.fixed_bills.amount(), dec!(1500));
    assert_eq!(f.available.amount(), dec!(1346.16));
    assert_eq!(f.days[0].limit().amount(), dec!(38.46));
    assert!(f.is_held_back, "guarda até 4 de fevereiro");
    assert_eq!(f.incomes.len(), 1);
    assert_eq!(
        (f.incomes[0].day, f.incomes[0].amount.amount()),
        (5, dec!(5000))
    );
}

#[test]
fn the_forecast_settles_what_is_pending_this_month_first() {
    let mut dl = example(dec!(1000));
    dl.register_expected_income(
        ExpectedIncomeId::new("extra").unwrap(),
        "Extra",
        brl(dec!(200)),
        30,
        None,
        NOW,
    )
    .unwrap();
    dl.register_fixed_bill(FixedBillId::new("luz").unwrap(), brl(dec!(100)), 31, NOW)
        .unwrap();
    set_bills(
        &mut dl,
        dec!(500),
        vec![
            DatedBill {
                is_open: false,
                ..open(date!(2026 - 12 - 30), dec!(400), dec!(20))
            },
            open(date!(2027 - 01 - 30), dec!(100), dec!(30)),
        ],
    );
    let spending: Decimal = dl.days().iter().map(|d| d.limit().amount()).sum();
    let f = dl.forecast_next_month(NOW).unwrap();
    // 1.000 + 200 − 100 − 420 e o limite dos dias que faltam.
    assert_eq!(f.starting_cash.amount(), dec!(680) - spending);
    assert_eq!(f.card_bills.amount(), dec!(130), "só a de janeiro");
}

#[test]
fn what_was_already_spent_today_is_not_taken_again() {
    let mut dl = example(dec!(1000));
    dl.apply_transaction_imported(on_card("tv", date!(2026 - 12 - 28), dec!(350)), NOW)
        .unwrap();
    set_bills(
        &mut dl,
        dec!(3350),
        vec![open(date!(2027 - 01 - 10), dec!(3350), dec!(0))],
    );
    let f = dl.forecast_next_month(NOW).unwrap();
    assert_eq!(f.starting_cash.amount(), dec!(1000) - dec!(30.26) * dec!(3));
    assert_eq!(f.days[0].limit().amount(), dec!(30.26));
}

#[test]
fn a_heavy_bill_in_the_following_month_holds_the_forecast_back() {
    let mut dl = example(dec!(1000));
    set_bills(
        &mut dl,
        dec!(0),
        vec![
            open(date!(2027 - 01 - 10), dec!(0), dec!(0)),
            DatedBill {
                is_open: false,
                ..open(date!(2027 - 02 - 10), dec!(0), dec!(6000))
            },
        ],
    );
    let f = dl.forecast_next_month(NOW).unwrap();
    assert!(f.is_held_back);
    assert!(f.days[0].limit().amount() * dec!(31) < f.available.amount());
}

#[test]
fn without_dates_the_whole_bill_is_the_next_months_card_bill() {
    let mut dl = example(dec!(4000));
    set_bills(&mut dl, dec!(3000), vec![]);
    let f = dl.forecast_next_month(NOW).unwrap();
    assert_eq!(
        f.starting_cash.amount(),
        dec!(3500),
        "4.000 − 4 × (1.000 ÷ 8)"
    );
    assert_eq!(f.card_bills.amount(), dec!(3000));
    assert_eq!(f.available.amount(), dec!(4000));
}

#[test]
fn a_bill_paid_before_or_after_the_forecast_gives_the_same_limit() {
    // A de fevereiro pesa, então vale o segundo prazo de janeiro.
    let later = DatedBill {
        is_open: false,
        ..open(date!(2027 - 02 - 10), dec!(0), dec!(6000))
    };
    let next = open(date!(2027 - 01 - 10), dec!(0), dec!(0));
    let mut paid = example(dec!(3000));
    set_bills(&mut paid, dec!(0), vec![next.clone(), later.clone()]);
    let mut unpaid = example(dec!(3900));
    let due_now = DatedBill {
        is_open: false,
        ..open(date!(2026 - 12 - 30), dec!(900), dec!(0))
    };
    set_bills(&mut unpaid, dec!(900), vec![due_now, next, later]);
    let (paid, unpaid) = (
        paid.forecast_next_month(NOW).unwrap(),
        unpaid.forecast_next_month(NOW).unwrap(),
    );
    assert!(paid.is_held_back);
    assert!(paid == unpaid);
}

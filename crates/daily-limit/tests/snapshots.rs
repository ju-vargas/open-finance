//! Snapshot e restauração dos Aggregates do Daily Limit (P1).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::*;
use daily_limit::{
    CardId, CashExpenseId, DailyLimit, DailyLimitError, ExpectedIncomeId, FixedBillId, Money,
    SavingsBoxId, SpendingCategory, SpendingCategoryError, SpendingCategoryId,
    inbound::{CashExpenseRecorded, TransactionImported, TransactionReclassified},
};
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

#[test]
fn saldo_base_do_dia_e_guardado_e_nao_recalculado_d2() {
    // Gasto importado antes da atualização do saldo: saldo-base 3000, gasto 100.
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("t", TODAY, dec!(100)), NOW)
        .unwrap();
    let restored = DailyLimit::restore(dl.snapshot()).unwrap();
    assert_eq!(restored.today_limit(), dl.today_limit());
    assert_eq!(restored.today_limit().limit().amount(), dec!(200));
    assert_eq!(restored.snapshot(), dl.snapshot());
}

fn cash(id: &str, date: Date, amount: rust_decimal::Decimal) -> CashExpenseRecorded {
    CashExpenseRecorded {
        cash_expense_id: CashExpenseId::new(id).unwrap(),
        date,
        amount: brl(amount),
        category: "Feira".into(),
    }
}

fn withdrawal(id: &str) -> TransactionImported {
    let mut tx = spend(id, TODAY, dec!(200));
    tx.is_internal_transfer = true;
    tx.is_cash_withdrawal = true;
    tx
}

/// DailyLimit com histórico de tudo o que vira estado guardado.
fn rich() -> (DailyLimit, Vec<TransactionImported>) {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.update_card_open_bill(CardId::new("nu").unwrap(), brl(dec!(300)), NOW)
        .unwrap();
    let salario = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(
        salario.clone(),
        "Salário",
        brl(dec!(5000)),
        20,
        Some("ACME"),
        NOW,
    )
    .unwrap();
    dl.register_expected_income(
        ExpectedIncomeId::new("freela").unwrap(),
        "Freela",
        brl(dec!(700)),
        25,
        None,
        NOW,
    )
    .unwrap();
    dl.mark_expected_income_received(salario, NOW).unwrap();
    let aluguel = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(aluguel.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    dl.register_fixed_bill(FixedBillId::new("luz").unwrap(), brl(dec!(150)), 31, NOW)
        .unwrap();
    let viagem = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(viagem.clone(), brl(dec!(300)), NOW)
        .unwrap();

    let imported = vec![
        spend("hoje", TODAY, dec!(80)),
        spend("amanha", date!(2026 - 12 - 18), dec!(50)),
        withdrawal("saque"),
        spend("pagto-aluguel", TODAY, dec!(900)),
        spend("aporte", TODAY, dec!(100)),
    ];
    for tx in &imported {
        dl.apply_transaction_imported(tx.clone(), NOW).unwrap();
    }
    dl.mark_fixed_bill_paid(aluguel, tx_id("pagto-aluguel"), december(), NOW)
        .unwrap();
    dl.record_goal_contribution(viagem, tx_id("aporte"), brl(dec!(100)), december(), NOW)
        .unwrap();
    dl.apply_cash_expense_recorded(cash("c1", TODAY, dec!(25)), NOW)
        .unwrap();
    dl.take_events();
    (dl, imported)
}

#[test]
fn daily_limit_restaurado_se_comporta_igual() {
    let (mut original, _) = rich();
    let mut restored = DailyLimit::restore(original.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), original.snapshot());
    assert_eq!(restored.days(), original.days());
    assert_eq!(restored.balance(), original.balance());
    assert_eq!(restored.pending_income(), original.pending_income());
    assert_eq!(
        restored.pending_fixed_bills(),
        original.pending_fixed_bills()
    );
    assert_eq!(
        restored.pending_goal_contributions(),
        original.pending_goal_contributions()
    );
    assert!(restored.take_events().is_empty());

    for dl in [&mut original, &mut restored] {
        dl.apply_transaction_imported(spend("novo", TODAY, dec!(20)), NOW)
            .unwrap();
        dl.apply_transaction_reclassified(
            TransactionReclassified {
                transaction_id: tx_id("saque"),
                date: TODAY,
                amount: brl(dec!(-200)),
                category: "Saque".into(),
                is_internal_transfer: false,
                is_cash_withdrawal: false,
            },
            NOW,
        )
        .unwrap();
        dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
    }
    assert_eq!(restored.take_events(), original.take_events());
    assert_eq!(restored.days(), original.days());
    assert_eq!(restored.wallet(), original.wallet());
}

#[test]
fn eventos_ja_aplicados_continuam_ignorados_depois_de_restaurar() {
    let (original, imported) = rich();
    let mut restored = DailyLimit::restore(original.snapshot()).unwrap();
    for tx in imported {
        restored.apply_transaction_imported(tx, NOW).unwrap();
    }
    restored
        .apply_cash_expense_recorded(cash("c1", TODAY, dec!(25)), NOW)
        .unwrap();
    assert_eq!(restored.snapshot(), original.snapshot());
    assert_eq!(restored.days(), original.days());
    assert!(restored.take_events().is_empty());
}

#[test]
fn daily_limit_restaurado_passa_pelas_validacoes() {
    let (dl, _) = rich();

    let mut s = dl.snapshot();
    s.wallet = Money::new(dec!(10), "USD").unwrap();
    assert_eq!(
        DailyLimit::restore(s).unwrap_err(),
        DailyLimitError::CurrencyMismatch
    );

    let mut s = dl.snapshot();
    s.today = date!(2027 - 01 - 02);
    assert_eq!(
        DailyLimit::restore(s).unwrap_err(),
        DailyLimitError::DateOutsideMonth
    );

    let mut s = dl.snapshot();
    if let Some(income) = s.expected_incomes.values_mut().next() {
        income.description = "x\u{7}".into();
    }
    assert_eq!(
        DailyLimit::restore(s).unwrap_err(),
        DailyLimitError::InvalidText
    );

    let mut s = dl.snapshot();
    if let Some(e) = s.expenses.first_mut() {
        e.amount = brl(dec!(-1));
    }
    assert_eq!(
        DailyLimit::restore(s).unwrap_err(),
        DailyLimitError::NonPositiveAmount
    );

    let mut s = dl.snapshot();
    s.id = daily_limit::DailyLimitId::for_month(daily_limit::YearMonth::new(
        2027,
        time::Month::January,
    ));
    assert_eq!(
        DailyLimit::restore(s).unwrap_err(),
        DailyLimitError::InvalidSnapshot
    );
}

#[test]
fn versao_do_daily_limit_e_definida_pelo_repositorio() {
    let (dl, _) = rich();
    let mut restored = DailyLimit::restore(dl.snapshot()).unwrap();
    restored.set_version(3);
    assert_eq!(restored.version(), 3);
}

// ---------- SpendingCategory ----------

fn category_with_history() -> SpendingCategory {
    let mut cat = SpendingCategory::new(
        SpendingCategoryId::new("mercado").unwrap(),
        "Mercado",
        "BRL",
    )
    .unwrap();
    cat.apply_transaction_imported(spend("nov", date!(2026 - 11 - 10), dec!(100)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("t", TODAY, dec!(500)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_imported(spend("u", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    cat.apply_transaction_reclassified(
        TransactionReclassified {
            transaction_id: tx_id("t"),
            date: TODAY,
            amount: brl(dec!(-500)),
            category: "Mercado".into(),
            is_internal_transfer: true,
            is_cash_withdrawal: false,
        },
        TODAY,
        NOW,
    )
    .unwrap();
    cat.take_events();
    cat
}

#[test]
fn categoria_restaurada_se_comporta_igual() {
    let mut original = category_with_history();
    let mut restored = SpendingCategory::restore(original.snapshot()).unwrap();
    assert_eq!(restored.snapshot(), original.snapshot());
    assert_eq!(restored.deviations(), original.deviations());
    assert_eq!(restored.monthly_spending(), original.monthly_spending());

    // Já aplicadas: nada muda.
    restored
        .apply_transaction_imported(spend("u", TODAY, dec!(30)), TODAY, NOW)
        .unwrap();
    assert_eq!(restored.snapshot(), original.snapshot());

    // A reclassificação inversa usa o valor guardado em `counted`.
    let back = TransactionReclassified {
        transaction_id: tx_id("u"),
        date: TODAY,
        amount: brl(dec!(-30)),
        category: "Mercado".into(),
        is_internal_transfer: true,
        is_cash_withdrawal: false,
    };
    original
        .apply_transaction_reclassified(back.clone(), TODAY, NOW)
        .unwrap();
    restored
        .apply_transaction_reclassified(back, TODAY, NOW)
        .unwrap();
    assert_eq!(restored.monthly_spending(), original.monthly_spending());
    assert_eq!(restored.take_events(), original.take_events());
}

#[test]
fn categoria_restaurada_passa_pelas_validacoes() {
    let mut s = category_with_history().snapshot();
    s.name = "  ".into();
    assert_eq!(
        SpendingCategory::restore(s).unwrap_err(),
        SpendingCategoryError::InvalidName
    );
    let mut s = category_with_history().snapshot();
    if let Some(total) = s.monthly.values_mut().next() {
        *total = Money::new(dec!(1), "EUR").unwrap();
    }
    assert_eq!(
        SpendingCategory::restore(s).unwrap_err(),
        SpendingCategoryError::CurrencyMismatch
    );
}

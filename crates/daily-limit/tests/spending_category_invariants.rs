//! Invariantes do Aggregate SpendingCategory e decisão D12 do DECISIONS.md.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{
    CashExpenseId, SpendingCategory, SpendingCategoryEvent, SpendingCategoryId,
    inbound::CashExpenseRecorded,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn category() -> SpendingCategory {
    SpendingCategory::new(
        SpendingCategoryId::new("mercado").unwrap(),
        "Mercado",
        "BRL",
    )
    .unwrap()
}

fn spend_on(cat: &mut SpendingCategory, id: &str, on: Date, amount: Decimal) {
    cat.apply_transaction_imported(spend(id, on, amount), TODAY, NOW)
        .unwrap();
}

#[test]
fn media_historica_e_a_media_movel_dos_3_meses_anteriores() {
    let mut cat = category();
    spend_on(&mut cat, "ago", date!(2026 - 08 - 10), dec!(5000)); // fora da janela
    spend_on(&mut cat, "set", date!(2026 - 09 - 10), dec!(300));
    spend_on(&mut cat, "out", date!(2026 - 10 - 10), dec!(600));
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    assert_eq!(
        cat.historical_average(december()).unwrap().amount(),
        dec!(600)
    );
}

#[test]
fn gasto_acima_de_20_porcento_da_media_e_desvio() {
    let mut cat = category();
    spend_on(&mut cat, "set", date!(2026 - 09 - 10), dec!(300));
    spend_on(&mut cat, "out", date!(2026 - 10 - 10), dec!(600));
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    cat.take_events();

    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(700));
    assert!(cat.take_events().is_empty(), "700 < 720");
    spend_on(&mut cat, "d2", date!(2026 - 12 - 06), dec!(30));

    let events = cat.take_events();
    assert!(matches!(
        events.as_slice(),
        [SpendingCategoryEvent::SpendingDeviationDetected { name, spent, average, .. }]
            if name == "Mercado" && spent.amount() == dec!(730) && average.amount() == dec!(600)
    ));
    assert_eq!(cat.deviations().len(), 1);
}

#[test]
fn exatamente_20_porcento_nao_e_desvio() {
    let mut cat = category();
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(600));
    cat.take_events();
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(720));
    assert!(cat.take_events().is_empty());
}

#[test]
fn no_maximo_um_desvio_por_mes_d12() {
    let mut cat = category();
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(100));
    cat.take_events();
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(200));
    spend_on(&mut cat, "d2", date!(2026 - 12 - 06), dec!(200));
    assert_eq!(cat.take_events().len(), 1);
}

#[test]
fn sem_mes_anterior_nao_ha_desvio_d12() {
    let mut cat = category();
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(10000));
    assert!(cat.historical_average(december()).is_none());
    assert!(cat.take_events().is_empty());
}

#[test]
fn meses_antes_da_categoria_aparecer_nao_diluem_a_media_d12() {
    let mut cat = category();
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    assert_eq!(
        cat.historical_average(december()).unwrap().amount(),
        dec!(900)
    );
}

#[test]
fn mes_sem_gasto_dentro_da_janela_conta_como_zero_d12() {
    let mut cat = category();
    spend_on(&mut cat, "set", date!(2026 - 09 - 10), dec!(900));
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    assert_eq!(
        cat.historical_average(december()).unwrap().amount(),
        dec!(600)
    );
}

#[test]
fn mesmo_gasto_recebido_duas_vezes_conta_uma_vez() {
    let mut cat = category();
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(100));
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(100));
    let dec_total = cat
        .monthly_spending()
        .iter()
        .find(|m| m.month() == december())
        .unwrap()
        .total()
        .amount();
    assert_eq!(dec_total, dec!(100));
}

#[test]
fn entrada_e_transferencia_interna_nao_entram_no_historico() {
    let mut cat = category();
    cat.apply_transaction_imported(
        income("pix", date!(2026 - 12 - 05), dec!(100), "PIX"),
        TODAY,
        NOW,
    )
    .unwrap();
    let mut ted = spend("ted", date!(2026 - 12 - 05), dec!(100));
    ted.is_internal_transfer = true;
    cat.apply_transaction_imported(ted, TODAY, NOW).unwrap();
    assert!(cat.monthly_spending().is_empty());
}

#[test]
fn gasto_em_dinheiro_entra_no_historico() {
    let mut cat = category();
    let cash = CashExpenseRecorded {
        cash_expense_id: CashExpenseId::new("c1").unwrap(),
        date: date!(2026 - 12 - 05),
        amount: brl(dec!(40)),
        category: "Mercado".into(),
    };
    cat.apply_cash_expense_recorded(cash.clone(), TODAY, NOW)
        .unwrap();
    cat.apply_cash_expense_recorded(cash, TODAY, NOW).unwrap();
    assert_eq!(cat.monthly_spending()[0].total().amount(), dec!(40));
}

#[test]
fn nome_de_categoria_vazio_e_recusado() {
    assert!(SpendingCategory::new(SpendingCategoryId::new("x").unwrap(), "  ", "BRL").is_err());
}

#[test]
fn historico_de_meses_passados_nao_gera_alerta_d12() {
    // Primeira sincronização: setembro → novembro crescem muito, mas são passado.
    let mut cat = category();
    spend_on(&mut cat, "set", date!(2026 - 09 - 10), dec!(100));
    spend_on(&mut cat, "out", date!(2026 - 10 - 10), dec!(1000));
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(5000));
    assert!(cat.take_events().is_empty());
    assert!(cat.deviations().is_empty());
    assert_eq!(cat.monthly_spending().len(), 3, "o histórico é guardado");
}

// ---------- consultas da aba Categorias (DV4) ----------

#[test]
fn total_do_mes_soma_so_aquele_mes() {
    let mut cat = category();
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(70));
    spend_on(&mut cat, "d2", date!(2026 - 12 - 06), dec!(30.50));
    assert_eq!(cat.month_total(december()).amount(), dec!(100.50));
    assert_eq!(
        cat.month_total(daily_limit::YearMonth::new(2026, time::Month::October))
            .amount(),
        dec!(0)
    );
}

#[test]
fn desvio_do_mes_usa_a_mesma_regra_do_alerta() {
    let mut cat = category();
    spend_on(&mut cat, "set", date!(2026 - 09 - 10), dec!(300));
    spend_on(&mut cat, "out", date!(2026 - 10 - 10), dec!(600));
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(720));
    assert!(!cat.deviates_in(december()).unwrap(), "720 = 1,2 × 600");
    spend_on(&mut cat, "d2", date!(2026 - 12 - 06), dec!(0.01));
    assert!(cat.deviates_in(december()).unwrap(), "720,01 > 720");
}

#[test]
fn sem_historico_nao_ha_desvio() {
    let mut cat = category();
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(5000));
    assert!(!cat.deviates_in(december()).unwrap());
}

#[test]
fn media_zero_com_gasto_e_desvio() {
    let mut cat = category();
    spend_on(&mut cat, "ago", date!(2026 - 08 - 10), dec!(50));
    spend_on(&mut cat, "d1", date!(2026 - 12 - 05), dec!(10));
    assert_eq!(
        cat.historical_average(december()).unwrap().amount(),
        dec!(0)
    );
    assert!(cat.deviates_in(december()).unwrap());
}

// ---------- os gastos do mês (VS1) ----------

#[test]
fn os_gastos_do_mes_somam_o_total_e_nao_trazem_outros_meses() {
    let mut cat = category();
    spend_on(&mut cat, "nov", date!(2026 - 11 - 10), dec!(900));
    spend_on(&mut cat, "a", date!(2026 - 12 - 05), dec!(10.50));
    spend_on(&mut cat, "b", date!(2026 - 12 - 06), dec!(20));
    let expenses = cat.expenses_in(december());
    assert_eq!(expenses.len(), 2);
    assert!(expenses.iter().all(|e| e.month == december()));
    let sum: Decimal = expenses.iter().map(|e| e.amount.amount()).sum();
    assert_eq!(sum, cat.month_total(december()).amount());
}

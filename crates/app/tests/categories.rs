//! A aba Categorias: total do mês, média do D12 e % da média (DV1–DV6).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use app::{App, CategoryExpenseView, CategorySpendingView};
use common::*;
use ingestion::{SourceCard, SourceInstallment, SourceSnapshot, SourceTransaction};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::Date;
use time::macros::date;

fn spend(app: &App<ManualClock>, id: &str, on: Date, amount: Decimal, category: &str) {
    app.record_cash_expense(id, on, amount, "gasto", category)
        .unwrap();
}

fn row<'a>(rows: &'a [CategorySpendingView], name: &str) -> &'a CategorySpendingView {
    rows.iter().find(|r| r.name == name).unwrap()
}

fn names(rows: &[CategorySpendingView]) -> Vec<&str> {
    rows.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn no_categories_means_an_empty_list() {
    let app = App::in_memory(ManualClock::at(TODAY));
    assert!(app.spending_categories().unwrap().is_empty());
}

/// Mercado: média 600, dezembro 730 (121,67%).
/// Lazer e Bar: média de 1 mês, dezembro em 120% exatos.
/// Transporte: média 90, nada em dezembro.
/// Farmácia: só dezembro, sem histórico.
/// Antiga: só agosto, média zero e nada em dezembro (some).
/// Pet: agosto e dezembro, média zero com gasto (DV3).
fn app_with_history() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    spend(&app, "m9", date!(2026 - 09 - 10), dec!(300), "Mercado");
    spend(&app, "m10", date!(2026 - 10 - 10), dec!(600), "Mercado");
    spend(&app, "m11", date!(2026 - 11 - 10), dec!(900), "Mercado");
    spend(&app, "m12", date!(2026 - 12 - 05), dec!(730), "Mercado");
    spend(&app, "l11", date!(2026 - 11 - 10), dec!(300), "Lazer");
    spend(&app, "l12", date!(2026 - 12 - 05), dec!(360), "Lazer");
    spend(&app, "b11", date!(2026 - 11 - 10), dec!(100), "Bar");
    spend(&app, "b12", date!(2026 - 12 - 05), dec!(120), "Bar");
    spend(&app, "t11", date!(2026 - 11 - 10), dec!(90), "Transporte");
    spend(&app, "f12", date!(2026 - 12 - 05), dec!(50), "Farmácia");
    spend(&app, "a8", date!(2026 - 08 - 10), dec!(50), "Antiga");
    spend(&app, "p8", date!(2026 - 08 - 10), dec!(20), "Pet");
    spend(&app, "p12", date!(2026 - 12 - 05), dec!(10), "Pet");
    app
}

#[test]
fn rows_show_total_average_and_percent() {
    let rows = app_with_history().spending_categories().unwrap();
    let mercado = row(&rows, "Mercado");
    assert_eq!(mercado.month_total, "730.00");
    assert_eq!(mercado.average.as_deref(), Some("600.00"));
    assert_eq!(
        mercado.percent_of_average,
        Some(122),
        "121,67% sobe para 122"
    );
    assert!(mercado.above_average);
}

#[test]
fn exactly_120_percent_is_not_highlighted() {
    let rows = app_with_history().spending_categories().unwrap();
    let lazer = row(&rows, "Lazer");
    assert_eq!(lazer.percent_of_average, Some(120));
    assert!(!lazer.above_average);
}

#[test]
fn a_category_with_average_but_no_spending_this_month_shows_zero_percent() {
    let rows = app_with_history().spending_categories().unwrap();
    let t = row(&rows, "Transporte");
    assert_eq!(t.month_total, "0.00");
    assert_eq!(t.percent_of_average, Some(0));
    assert!(!t.above_average);
}

#[test]
fn without_history_there_is_no_average_nor_highlight() {
    let rows = app_with_history().spending_categories().unwrap();
    let f = row(&rows, "Farmácia");
    assert_eq!(f.average, None);
    assert_eq!(f.percent_of_average, None);
    assert!(!f.above_average);
}

#[test]
fn zero_average_with_spending_is_highlighted_without_percent() {
    let rows = app_with_history().spending_categories().unwrap();
    let p = row(&rows, "Pet");
    assert_eq!(p.average.as_deref(), Some("0.00"));
    assert_eq!(p.percent_of_average, None);
    assert!(p.above_average);
}

#[test]
fn a_stale_category_with_zero_average_and_no_spending_is_hidden() {
    let rows = app_with_history().spending_categories().unwrap();
    assert!(!names(&rows).contains(&"Antiga"));
}

#[test]
fn order_is_zero_average_then_ratio_then_no_history_with_ties_by_name() {
    let rows = app_with_history().spending_categories().unwrap();
    assert_eq!(
        names(&rows),
        vec!["Pet", "Mercado", "Bar", "Lazer", "Transporte", "Farmácia"]
    );
}

#[test]
fn a_past_alert_does_not_highlight_the_new_month() {
    // O destaque vem do cálculo de agora, não do alerta já emitido (DV4).
    let app = App::in_memory(ManualClock::at(TODAY));
    spend(&app, "m11", date!(2026 - 11 - 10), dec!(100), "Mercado");
    spend(&app, "m12", date!(2026 - 12 - 05), dec!(130), "Mercado");
    assert!(row(&app.spending_categories().unwrap(), "Mercado").above_average);
    app.clock().move_to(date!(2027 - 01 - 02));
    let jan = app.spending_categories().unwrap();
    let m = row(&jan, "Mercado");
    assert_eq!(m.month_total, "0.00");
    assert!(!m.above_average);
}

// ---------- os meses (VS2) ----------

#[test]
fn the_history_has_the_3_months_before_this_one_and_the_2_after() {
    let history = app_with_history().spending_history().unwrap();
    assert_eq!(
        history.months,
        [
            "2026-09", "2026-10", "2026-11", "2026-12", "2027-01", "2027-02"
        ]
    );
    assert_eq!(history.current, 3);
    let totals = |name: &str| {
        history
            .categories
            .iter()
            .find(|c| c.name == name)
            .map(|c| c.totals.clone())
    };
    assert_eq!(
        totals("Mercado").unwrap(),
        ["300.00", "600.00", "900.00", "730.00", "0.00", "0.00"]
    );
    // Só novembro: some da comparação de um mês sem média, mas não do mapa.
    assert_eq!(
        totals("Transporte").unwrap(),
        ["0.00", "0.00", "90.00", "0.00", "0.00", "0.00"]
    );
    // Só agosto: fora dos 4 meses.
    assert_eq!(totals("Antiga"), None);
}

#[test]
fn the_history_crosses_the_year() {
    let app = app_with_history();
    app.clock().move_to(date!(2027 - 01 - 02));
    let history = app.spending_history().unwrap();
    assert_eq!(
        history.months,
        [
            "2026-10", "2026-11", "2026-12", "2027-01", "2027-02", "2027-03"
        ]
    );
}

#[test]
fn the_comparison_of_the_history_is_the_one_of_this_month() {
    let app = app_with_history();
    assert_eq!(
        app.spending_history().unwrap().comparison,
        app.spending_categories().unwrap()
    );
}

// ---------- os gastos de uma categoria (VS1) ----------

fn sum(list: &[CategoryExpenseView]) -> Decimal {
    list.iter()
        .map(|e| e.amount.parse::<Decimal>().unwrap())
        .sum()
}

fn descriptions(list: &[CategoryExpenseView]) -> Vec<Option<&str>> {
    list.iter().map(|e| e.description.as_deref()).collect()
}

fn total_of(app: &App<ManualClock>, name: &str) -> Decimal {
    row(&app.spending_categories().unwrap(), name)
        .month_total
        .parse()
        .unwrap()
}

fn synced(transactions: Vec<SourceTransaction>) -> (App<ManualClock>, FakeSource) {
    let app = App::in_memory(ManualClock::at(TODAY));
    let accounts = vec![src_account("c", dec!(1000)), src_account("d", dec!(1000))];
    let source = FakeSource::new(snapshot(accounts, transactions));
    app.sync_open_finance(&source).unwrap();
    (app, source)
}

#[test]
fn the_expenses_mix_bank_and_cash_from_the_newest_and_add_up_to_the_total() {
    let (app, _) = synced(vec![
        src_tx("t1", "c", date!(2026 - 12 - 03), dec!(-40), "SUPERMERCADO"),
        src_tx("t2", "c", date!(2026 - 12 - 10), dec!(-15.50), "PADARIA"),
        src_tx("t3", "c", date!(2026 - 11 - 10), dec!(-99), "NOVEMBRO"),
        src_tx("t4", "c", date!(2026 - 12 - 04), dec!(500), "ENTRADA"),
    ]);
    app.record_cash_expense("e1", date!(2026 - 12 - 10), dec!(20), "Feira", "mercado")
        .unwrap();
    spend(&app, "e2", date!(2026 - 12 - 11), dec!(7), "Lazer");
    let list = app.category_expenses("Mercado", "2026-12").unwrap();
    assert_eq!(
        descriptions(&list),
        [Some("Feira"), Some("PADARIA"), Some("SUPERMERCADO")]
    );
    assert_eq!(list[0].day, Some(10));
    assert_eq!(list[0].amount, "20.00");
    assert_eq!(sum(&list), dec!(75.50));
    assert_eq!(sum(&list), total_of(&app, "Mercado"));
}

#[test]
fn an_expense_that_became_an_internal_transfer_leaves_the_list() {
    let sent = src_tx("t1", "c", date!(2026 - 12 - 03), dec!(-40), "PIX ENVIADO");
    let (app, source) = synced(vec![
        sent.clone(),
        src_tx("t2", "c", date!(2026 - 12 - 04), dec!(-10), "PADARIA"),
    ]);
    assert_eq!(
        app.category_expenses("Mercado", "2026-12").unwrap().len(),
        2
    );
    let accounts = vec![src_account("c", dec!(1000)), src_account("d", dec!(1000))];
    let received = src_tx("t3", "d", date!(2026 - 12 - 03), dec!(40), "PIX RECEBIDO");
    source.set(snapshot(accounts, vec![sent, received]));
    assert_eq!(app.sync_open_finance(&source).unwrap().reclassified, 1);
    let list = app.category_expenses("Mercado", "2026-12").unwrap();
    assert_eq!(descriptions(&list), [Some("PADARIA")]);
    assert_eq!(sum(&list), total_of(&app, "Mercado"));
}

#[test]
fn an_unknown_category_or_month_has_no_expenses() {
    let app = app_with_history();
    assert!(app.category_expenses("Nada", "2026-12").unwrap().is_empty());
    assert!(app.category_expenses("Mercado", "x").unwrap().is_empty());
    assert!(
        app.category_expenses("Mercado", "2026-08")
            .unwrap()
            .is_empty()
    );
}

// ---------- as parcelas dos próximos meses (PI2) ----------

fn installment(on: Date, amount: Decimal, desc: &str, category: &str) -> SourceInstallment {
    SourceInstallment {
        date: on,
        amount,
        currency: "BRL".into(),
        description: desc.into(),
        category: Some(category.into()),
    }
}

fn with_installments(future_installments: Vec<SourceInstallment>) -> SourceSnapshot {
    SourceSnapshot {
        cards: vec![SourceCard {
            id: "nu".into(),
            name: "Cartão".into(),
            open_bill: dec!(100),
            currency: "BRL".into(),
            future_installments,
        }],
        ..snapshot(vec![src_account("c", dec!(1000))], vec![])
    }
}

fn totals_of(app: &App<ManualClock>, name: &str) -> Vec<String> {
    app.spending_history()
        .unwrap()
        .categories
        .into_iter()
        .find(|c| c.name == name)
        .map(|c| c.totals)
        .unwrap_or_default()
}

#[test]
fn the_next_months_have_the_installments_the_bank_knows() {
    let app = App::in_memory(ManualClock::at(TODAY));
    spend(&app, "e", date!(2026 - 12 - 05), dec!(30), "Lazer");
    let source = FakeSource::new(with_installments(vec![
        installment(date!(2027 - 01 - 10), dec!(-50), "TENIS 2/3", "Vestuário"),
        installment(date!(2027 - 01 - 20), dec!(-9.90), "LIVRO 2/2", "VESTUÁRIO"),
        installment(date!(2027 - 02 - 28), dec!(-50), "TENIS 3/3", "Vestuário"),
        installment(date!(2027 - 01 - 31), dec!(-7), "CINEMA", "lazer"),
        // Fora: ainda neste mês, depois dos 2 meses, e uma entrada.
        installment(date!(2026 - 12 - 30), dec!(-1), "DEZEMBRO", "Lazer"),
        installment(date!(2027 - 03 - 01), dec!(-1), "MARCO", "Lazer"),
        installment(date!(2027 - 01 - 15), dec!(20), "ESTORNO", "Lazer"),
    ]));
    let comparison_before = app.spending_categories().unwrap();
    app.sync_open_finance(&source).unwrap();

    assert_eq!(
        totals_of(&app, "Vestuário"),
        ["0.00", "0.00", "0.00", "0.00", "59.90", "50.00"]
    );
    assert_eq!(
        totals_of(&app, "Lazer"),
        ["0.00", "0.00", "0.00", "30.00", "7.00", "0.00"],
        "junta com a categoria que já existe"
    );
    // A comparação com a média é só do mês atual.
    assert!(app.spending_categories().unwrap() == comparison_before);
    let january = app.category_expenses("vestuário", "2027-01").unwrap();
    assert_eq!(
        descriptions(&january),
        [Some("LIVRO 2/2"), Some("TENIS 2/3")]
    );
    assert_eq!(january[0].day, Some(20));
    assert_eq!(sum(&january), dec!(59.90));
    let leisure = app.category_expenses("Lazer", "2027-01").unwrap();
    assert_eq!(descriptions(&leisure), [Some("CINEMA")]);
}

// ---------- no débito e no crédito (DC1) ----------

#[test]
fn the_history_says_how_each_category_was_paid() {
    let on_card = |id: &str, on: Date, amount: Decimal, desc: &str| SourceTransaction {
        account_id: None,
        card_id: Some("nu".into()),
        ..src_tx(id, "c", on, amount, desc)
    };
    let app = App::in_memory(ManualClock::at(TODAY));
    let mut data = with_installments(vec![installment(
        date!(2027 - 01 - 10),
        dec!(-90),
        "TENIS 02/02",
        "Mercado",
    )]);
    data.transactions = vec![
        src_tx("t1", "c", date!(2026 - 12 - 03), dec!(-40), "SUPERMERCADO"),
        on_card("t2", date!(2026 - 12 - 05), dec!(-15.50), "PADARIA"),
        on_card("t3", date!(2026 - 12 - 01), dec!(-4.50), "QUITANDA"),
        on_card("t4", date!(2026 - 11 - 30), dec!(-60), "ATACADO"),
    ];
    app.sync_open_finance(&FakeSource::new(data)).unwrap();
    spend(&app, "e1", date!(2026 - 12 - 10), dec!(20), "Mercado");

    let history = app.spending_history().unwrap();
    let mercado = history
        .categories
        .iter()
        .find(|c| c.name == "Mercado")
        .unwrap();
    let paid: Vec<_> = mercado
        .paid_with
        .iter()
        .map(|p| (p.account.as_str(), p.card.as_str(), p.wallet.as_str()))
        .collect();
    assert_eq!(
        paid,
        [
            ("0.00", "0.00", "0.00"),
            ("0.00", "0.00", "0.00"),
            ("0.00", "60.00", "0.00"),
            ("40.00", "20.00", "20.00"),
            ("0.00", "90.00", "0.00"),
            ("0.00", "0.00", "0.00"),
        ]
    );
    let number = |text: &str| text.parse::<Decimal>().unwrap();
    for (p, total) in mercado.paid_with.iter().zip(&mercado.totals) {
        assert_eq!(
            number(&p.account) + number(&p.card) + number(&p.wallet),
            number(total)
        );
    }
}

#[test]
fn a_cancelled_installment_leaves_on_the_next_sync() {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(with_installments(vec![installment(
        date!(2027 - 01 - 10),
        dec!(-50),
        "TENIS 2/3",
        "Vestuário",
    )]));
    app.sync_open_finance(&source).unwrap();
    assert!(!totals_of(&app, "Vestuário").is_empty());
    source.set(with_installments(vec![]));
    app.sync_open_finance(&source).unwrap();
    assert!(totals_of(&app, "Vestuário").is_empty());
}

#[test]
fn an_installment_does_not_change_the_limit_and_moves_out_when_its_month_starts() {
    let limit = |installments| {
        let app = App::in_memory(ManualClock::at(TODAY));
        app.sync_open_finance(&FakeSource::new(with_installments(installments)))
            .unwrap();
        let limit = app.today_limit().unwrap().limit;
        (app, limit)
    };
    let (_, without) = limit(vec![]);
    let (app, with) = limit(vec![installment(
        date!(2027 - 01 - 10),
        dec!(-50),
        "TENIS 2/3",
        "Vestuário",
    )]);
    assert_eq!(with, without);
    // Em janeiro, ela só conta quando chega como transação (PP1).
    app.clock().move_to(date!(2027 - 01 - 11));
    assert!(totals_of(&app, "Vestuário").is_empty());
}

// ---------- investimento não é gasto (RV1) ----------

#[test]
fn buying_variable_income_is_in_the_statement_but_not_in_the_category() {
    let (app, _) = synced(vec![
        SourceTransaction {
            category: Some("Shopping".into()),
            ..src_tx("t1", "c", TODAY, dec!(-300), "Compra de Renda Variável")
        },
        SourceTransaction {
            category: Some("Shopping".into()),
            ..src_tx("t2", "c", TODAY, dec!(-40), "LOJA")
        },
    ]);
    let list = app.category_expenses("Shopping", "2026-12").unwrap();
    assert_eq!(descriptions(&list), [Some("LOJA")]);
    assert_eq!(app.today_limit().unwrap().spent, "40.00");
    assert_eq!(app.statement(None).unwrap().entries.len(), 2);
}

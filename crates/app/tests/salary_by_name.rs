//! Salário pelo nome da empresa: busca, prévia e cadastro das partes (SL1).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use std::sync::{Arc, Barrier};

use app::{App, AppError, SalaryPart};
use common::*;
use rust_decimal_macros::dec;
use time::macros::date;

/// Salário em duas partes: novembro inteiro e a primeira parte de dezembro.
fn synced() -> App<ManualClock> {
    let app = App::in_memory(ManualClock::at(TODAY));
    let source = FakeSource::new(snapshot(
        vec![src_account("c", dec!(6000))],
        vec![
            src_tx(
                "n1",
                "c",
                date!(2026 - 11 - 05),
                dec!(2000),
                "PIX RECEBIDO ACME LTDA",
            ),
            src_tx(
                "n2",
                "c",
                date!(2026 - 11 - 20),
                dec!(3000),
                "PIX RECEBIDO ACME LTDA",
            ),
            src_tx(
                "d1",
                "c",
                date!(2026 - 12 - 05),
                dec!(2100),
                "PIX RECEBIDO ACME LTDA",
            ),
            src_tx(
                "x",
                "c",
                date!(2026 - 11 - 12),
                dec!(80),
                "PIX RECEBIDO FULANO",
            ),
        ],
    ));
    app.sync_open_finance(&source).unwrap();
    app
}

fn parts() -> Vec<SalaryPart> {
    vec![
        SalaryPart {
            amount: dec!(2000),
            day: 5,
        },
        SalaryPart {
            amount: dec!(3000),
            day: 20,
        },
    ]
}

#[test]
fn a_busca_mostra_as_partes_do_mes_anterior() {
    let app = synced();
    let found = app.find_salary_deposits("acme").unwrap();
    let shown: Vec<(&str, &str, u8)> = found
        .iter()
        .map(|p| (p.date.as_str(), p.amount.as_str(), p.day))
        .collect();
    assert_eq!(
        shown,
        [("2026-11-05", "2000.00", 5), ("2026-11-20", "3000.00", 20)]
    );
}

#[test]
fn nome_sem_deposito_devolve_lista_vazia() {
    let app = synced();
    assert!(
        app.find_salary_deposits("OUTRA EMPRESA")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn nome_invalido_e_recusado() {
    let app = synced();
    for bad in ["", "   ", &"A".repeat(65), "AC\u{7}ME"] {
        assert_eq!(
            app.find_salary_deposits(bad).err(),
            Some(AppError::InvalidIncome),
            "{bad:?}"
        );
        assert_eq!(
            app.register_salary("s", bad, &parts()).unwrap_err(),
            AppError::InvalidIncome,
            "{bad:?}"
        );
    }
}

#[test]
fn confirmar_cria_uma_receita_por_parte_e_reconhece_a_que_ja_chegou() {
    let app = synced();
    app.register_salary("s", " acme ", &parts()).unwrap();
    let incomes = app.expected_incomes().unwrap();
    let shown: Vec<(&str, &str, &str, u8, bool)> = incomes
        .iter()
        .map(|i| {
            (
                i.id.as_str(),
                i.description.as_str(),
                i.amount.as_str(),
                i.day,
                i.received,
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("s-1", "Salário ACME (parte 1)", "2000.00", 5, true),
            ("s-2", "Salário ACME (parte 2)", "3000.00", 20, false),
        ]
    );
    assert!(
        incomes
            .iter()
            .all(|i| i.match_keyword.as_deref() == Some("ACME"))
    );
    // A segunda parte de dezembro e a primeira de janeiro, até o dia 19.
    assert_eq!(app.limit_breakdown().unwrap().pending_income, "5000.00");
}

#[test]
fn uma_parte_so_nao_leva_numero() {
    let app = synced();
    app.register_salary("s", "ACME", &parts()[1..]).unwrap();
    let incomes = app.expected_incomes().unwrap();
    assert_eq!(incomes.len(), 1);
    assert_eq!(incomes[0].description, "Salário ACME");
}

#[test]
fn sem_partes_ou_com_parte_invalida_nada_e_gravado() {
    let app = synced();
    assert_eq!(
        app.register_salary("s", "ACME", &[]).unwrap_err(),
        AppError::InvalidIncome
    );
    let mut bad = parts();
    bad[1].day = 0;
    assert_eq!(
        app.register_salary("s", "ACME", &bad).unwrap_err(),
        AppError::InvalidIncome
    );
    assert!(app.expected_incomes().unwrap().is_empty(), "nenhuma parte");
}

#[test]
fn partes_demais_sao_recusadas() {
    let app = synced();
    let many: Vec<SalaryPart> = (1..=5)
        .map(|day| SalaryPart {
            amount: dec!(100),
            day,
        })
        .collect();
    assert_eq!(
        app.register_salary("s", "ACME", &many).unwrap_err(),
        AppError::InvalidIncome
    );
}

#[test]
fn duas_confirmacoes_simultaneas_do_mesmo_formulario_nao_duplicam() {
    let app = Arc::new(synced());
    let barrier = Arc::new(Barrier::new(2));
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let app = app.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                app.register_salary("s", "ACME", &parts()).unwrap();
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(app.expected_incomes().unwrap().len(), 2);
    assert_eq!(app.limit_breakdown().unwrap().pending_income, "5000.00");
}

#[test]
fn o_limite_conta_so_a_parte_que_falta() {
    let app = synced();
    let before = app.today_limit().unwrap().limit;
    app.register_salary("s", "ACME", &parts()).unwrap();
    let view = app.today_limit().unwrap();
    // Saldo 6000 + 3000 e, em janeiro, 2000: até o dia 19, 34 dias.
    assert_eq!(before, "400.00");
    assert_eq!(view.limit, "323.52");
}

#[test]
fn receitas_antigas_com_o_mesmo_nome_sao_trocadas_pelas_novas() {
    let app = synced();
    // Cadastro à mão de antes: a primeira parte já usou o depósito de dezembro.
    app.register_expected_income("velha-1", "Adiantamento", dec!(2000), 5, Some("acme"))
        .unwrap();
    app.register_expected_income("velha-2", "Saldo", dec!(3000), 20, Some("ACME"))
        .unwrap();
    app.register_expected_income("outra", "Aluguel", dec!(900), 10, Some("INQUILINO"))
        .unwrap();
    app.register_salary("s", "Acme", &parts()).unwrap();
    let incomes = app.expected_incomes().unwrap();
    let ids: Vec<(&str, bool)> = incomes
        .iter()
        .map(|i| (i.id.as_str(), i.received))
        .collect();
    assert_eq!(ids, [("s-1", true), ("outra", false), ("s-2", false)]);
    assert_eq!(app.limit_breakdown().unwrap().pending_income, "5900.00");
}

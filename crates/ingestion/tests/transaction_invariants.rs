//! Invariantes do Aggregate Transaction (hash, transferência interna) e I3/I4.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{Classification, IngestionError, IngestionEvent, Transaction, TransactionHash};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

fn regular() -> Classification {
    Classification::default()
}

// ---------- Invariante: hash = data + valor + descrição ----------

#[test]
fn hash_e_formado_por_data_valor_e_descricao_normalizados_i4() {
    let hash = TransactionHash::of(TODAY, &brl(dec!(-50)), "  padaria   do  zé ");
    assert_eq!(hash.as_str(), "2026-12-17|-50.00|PADARIA DO ZÉ");
    let hash = TransactionHash::of(TODAY, &brl(dec!(6.5)), "Café");
    assert_eq!(hash.as_str(), "2026-12-17|6.50|CAFÉ");
}

#[test]
fn mesma_data_valor_e_descricao_dao_o_mesmo_hash() {
    let a = TransactionHash::of(TODAY, &brl(dec!(-50)), "Padaria do Zé");
    let b = TransactionHash::of(TODAY, &brl(dec!(-50.00)), "PADARIA  DO ZÉ ");
    assert_eq!(a, b);
}

#[test]
fn mudar_data_valor_ou_descricao_muda_o_hash() {
    let base = TransactionHash::of(TODAY, &brl(dec!(-50)), "Padaria");
    assert_ne!(
        base,
        TransactionHash::of(date!(2026 - 12 - 16), &brl(dec!(-50)), "Padaria")
    );
    assert_ne!(base, TransactionHash::of(TODAY, &brl(dec!(-51)), "Padaria"));
    assert_ne!(base, TransactionHash::of(TODAY, &brl(dec!(50)), "Padaria"));
    assert_ne!(base, TransactionHash::of(TODAY, &brl(dec!(-50)), "Mercado"));
}

#[test]
fn a_transacao_importada_guarda_o_hash() {
    let tx = Transaction::import(
        new_tx("t1", account("c"), TODAY, dec!(-50), "Padaria"),
        regular(),
        NOW,
    )
    .unwrap();
    assert_eq!(tx.hash().as_str(), "2026-12-17|-50.00|PADARIA");
}

// ---------- Invariante: transferência interna não é despesa ----------

#[test]
fn transferencia_interna_nao_entra_no_calculo_de_despesa() {
    let internal = Transaction::import(
        new_tx("t1", account("c"), TODAY, dec!(-500), "TED"),
        Classification {
            is_internal_transfer: true,
            is_cash_withdrawal: false,
        },
        NOW,
    )
    .unwrap();
    assert!(!internal.is_expense());

    let purchase = Transaction::import(
        new_tx("t2", account("c"), TODAY, dec!(-50), "Padaria"),
        regular(),
        NOW,
    )
    .unwrap();
    assert!(purchase.is_expense());

    let income = Transaction::import(
        new_tx("t3", account("c"), TODAY, dec!(100), "Pix"),
        regular(),
        NOW,
    )
    .unwrap();
    assert!(!income.is_expense(), "entrada não é despesa (I4b)");
}

// ---------- TransactionImported ----------

#[test]
fn importar_levanta_transaction_imported_com_a_marca_de_transferencia() {
    let mut tx = Transaction::import(
        new_tx("saque", account("c"), TODAY, dec!(-200), "SAQUE 24H"),
        Classification {
            is_internal_transfer: true,
            is_cash_withdrawal: true,
        },
        NOW,
    )
    .unwrap();
    let events = tx.take_events();
    assert!(matches!(
        events.as_slice(),
        [IngestionEvent::TransactionImported {
            transaction_id, date, amount, description, category,
            is_internal_transfer: true, is_cash_withdrawal: true, ..
        }] if transaction_id.as_str() == "saque" && *date == TODAY
            && amount.amount() == dec!(-200) && description == "SAQUE 24H" && category == "Mercado"
    ));
    assert_eq!(tx.version(), 0);
}

#[test]
fn saque_sem_marca_de_interna_e_recusado() {
    let err = Transaction::import(
        new_tx("x", account("c"), TODAY, dec!(-200), "SAQUE"),
        Classification {
            is_internal_transfer: false,
            is_cash_withdrawal: true,
        },
        NOW,
    )
    .unwrap_err();
    assert_eq!(err, IngestionError::InvalidClassification);
}

#[test]
fn categoria_vazia_vira_outros_i6() {
    let mut new = new_tx("t", account("c"), TODAY, dec!(-1), "X");
    new.category = "   ".into();
    let tx = Transaction::import(new, regular(), NOW).unwrap();
    assert_eq!(tx.category(), "Outros");
}

#[test]
fn descricao_com_controle_ou_longa_demais_e_recusada() {
    for bad in ["linha\nquebrada".to_string(), "x".repeat(501)] {
        let err = Transaction::import(
            new_tx("t", account("c"), TODAY, dec!(-1), &bad),
            regular(),
            NOW,
        )
        .unwrap_err();
        assert_eq!(err, IngestionError::InvalidText);
    }
}

#[test]
fn descricao_vazia_e_aceita() {
    assert!(
        Transaction::import(
            new_tx("t", account("c"), TODAY, dec!(-1), ""),
            regular(),
            NOW
        )
        .is_ok()
    );
}

// ---------- Correção à mão (I3) ----------

#[test]
fn corrigir_a_marcacao_levanta_transaction_reclassified() {
    let mut tx = Transaction::import(
        new_tx("t", account("c"), TODAY, dec!(-500), "TED JOAO"),
        regular(),
        NOW,
    )
    .unwrap();
    tx.take_events();
    tx.correct_internal_transfer(true, NOW).unwrap();
    assert!(!tx.is_expense());
    assert!(matches!(
        tx.take_events().as_slice(),
        [IngestionEvent::TransactionReclassified {
            date,
            amount,
            category,
            is_internal_transfer: true,
            is_cash_withdrawal: false,
            ..
        }] if *date == TODAY && amount.amount() == dec!(-500) && category == "Mercado"
    ));
}

#[test]
fn corrigir_para_o_mesmo_valor_nao_levanta_evento() {
    let mut tx = Transaction::import(
        new_tx("t", account("c"), TODAY, dec!(-5), "X"),
        regular(),
        NOW,
    )
    .unwrap();
    tx.take_events();
    tx.correct_internal_transfer(false, NOW).unwrap();
    assert!(tx.take_events().is_empty());
}

#[test]
fn desmarcar_um_saque_tambem_tira_a_marca_de_saque() {
    let mut tx = Transaction::import(
        new_tx("t", account("c"), TODAY, dec!(-200), "SAQUE"),
        Classification {
            is_internal_transfer: true,
            is_cash_withdrawal: true,
        },
        NOW,
    )
    .unwrap();
    tx.correct_internal_transfer(false, NOW).unwrap();
    assert!(!tx.is_cash_withdrawal());
    assert!(tx.is_expense());
}

// ---------- o nome da contraparte (CP1, CP2) ----------

fn with_name(name: &str) -> ingestion::NewTransaction {
    let mut new = new_tx("t1", account("a"), TODAY, dec!(5000), "TED RECEBIDA");
    new.counterparty_name = Some(name.into());
    new
}

#[test]
fn o_nome_nao_entra_no_hash_cp1() {
    let plain = Transaction::import(
        new_tx("t1", account("a"), TODAY, dec!(5000), "TED RECEBIDA"),
        regular(),
        NOW,
    )
    .unwrap();
    let named = Transaction::import(with_name("ACME LTDA"), regular(), NOW).unwrap();
    assert_eq!(plain.hash(), named.hash());
    assert_eq!(
        named.counterparty_name().map(|n| n.as_str()),
        Some("ACME LTDA")
    );
}

#[test]
fn o_nome_nao_aparece_no_debug_cp1() {
    let mut tx = Transaction::import(with_name("ACME LTDA"), regular(), NOW).unwrap();
    let events = tx.take_events();
    let text = format!("{tx:?} {:?} {events:?}", tx.snapshot());
    assert!(!text.contains("ACME"), "{text}");
}

#[test]
fn o_snapshot_guarda_o_nome_cp1() {
    let tx = Transaction::import(with_name("ACME LTDA"), regular(), NOW).unwrap();
    let back = Transaction::restore(tx.snapshot()).unwrap();
    assert_eq!(
        back.counterparty_name().map(|n| n.as_str()),
        Some("ACME LTDA")
    );
}

#[test]
fn identificar_a_contraparte_so_preenche_um_nome_vazio_cp2() {
    let mut tx = Transaction::import(
        new_tx("t1", account("a"), TODAY, dec!(5000), "TED RECEBIDA"),
        regular(),
        NOW,
    )
    .unwrap();
    tx.take_events();

    tx.identify_counterparty("\u{7}", NOW);
    assert!(tx.take_events().is_empty(), "nome inválido não muda nada");
    assert!(tx.counterparty_name().is_none());

    tx.identify_counterparty(" ACME LTDA ", NOW);
    let events = tx.take_events();
    assert!(
        matches!(events.as_slice(), [IngestionEvent::CounterpartyIdentified {
        transaction_id, counterparty_name, description, is_internal_transfer: false, ..
    }] if transaction_id.as_str() == "t1"
        && counterparty_name.as_str() == "ACME LTDA"
        && description == "TED RECEBIDA")
    );

    tx.identify_counterparty("OUTRO", NOW);
    assert!(
        tx.take_events().is_empty(),
        "um nome já gravado não é trocado"
    );
    assert_eq!(
        tx.counterparty_name().map(|n| n.as_str()),
        Some("ACME LTDA")
    );
}

#[test]
fn trocar_a_categoria_de_um_gasto_tc1() {
    let mut tx = Transaction::import(
        new_tx("t", account("c"), TODAY, dec!(-40), "LOJA"),
        regular(),
        NOW,
    )
    .unwrap();
    tx.take_events();
    let hash = tx.hash().clone();
    tx.change_category(" MERCADO ", NOW).unwrap();
    assert!(tx.take_events().is_empty(), "é a mesma categoria");
    assert_eq!(
        tx.change_category(" ", NOW),
        Err(IngestionError::InvalidText)
    );
    tx.change_category("Lazer", NOW).unwrap();
    assert_eq!(tx.category(), "Lazer");
    assert_eq!(tx.hash(), &hash, "a categoria não entra no hash");
    assert!(matches!(
        tx.take_events().as_slice(),
        [IngestionEvent::CategoryChanged { amount, previous_category, category, .. }]
            if amount.amount() == dec!(40) && previous_category == "Mercado" && category == "Lazer"
    ));
}

#[test]
fn so_um_gasto_troca_de_categoria_tc1() {
    let mut income = Transaction::import(
        new_tx("e", account("c"), TODAY, dec!(500), "DEPOSITO"),
        regular(),
        NOW,
    )
    .unwrap();
    let mut internal = Transaction::import(
        new_tx("i", account("c"), TODAY, dec!(-5), "TED JOAO"),
        regular(),
        NOW,
    )
    .unwrap();
    internal.correct_internal_transfer(true, NOW).unwrap();
    for tx in [&mut income, &mut internal] {
        assert_eq!(
            tx.change_category("Lazer", NOW),
            Err(IngestionError::NotAnExpense)
        );
        assert_eq!(tx.category(), "Mercado");
    }
}

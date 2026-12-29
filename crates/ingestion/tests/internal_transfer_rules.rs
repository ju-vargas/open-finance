//! Regras de transferência interna (I3).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use ingestion::{
    AccountId, Classification, ClassificationInput, PairCandidate, TransactionSource, classify,
    find_internal_pair,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use time::{Date, macros::date};

const TODAY: Date = date!(2026 - 12 - 17);

fn class(
    source: &TransactionSource,
    amount: Decimal,
    description: &str,
    category: &str,
) -> Classification {
    classify(&ClassificationInput {
        source,
        amount: brl(amount),
        description,
        category,
        counterparty_is_self: None,
    })
}

const INTERNAL: Classification = Classification {
    is_internal_transfer: true,
    is_cash_withdrawal: false,
};
const REGULAR: Classification = Classification {
    is_internal_transfer: false,
    is_cash_withdrawal: false,
};
const WITHDRAWAL: Classification = Classification {
    is_internal_transfer: true,
    is_cash_withdrawal: true,
};

#[test]
fn compra_comum_nao_e_interna() {
    assert_eq!(
        class(&account("c"), dec!(-50), "PADARIA DO ZE", "Mercado"),
        REGULAR
    );
}

#[test]
fn pagamento_de_fatura_pela_categoria_ou_pela_descricao() {
    let c = account("c");
    assert_eq!(
        class(&c, dec!(-900), "NUBANK", "Credit card payment"),
        INTERNAL
    );
    assert_eq!(
        class(&c, dec!(-900), "NUBANK", "Pagamento de fatura"),
        INTERNAL
    );
    assert_eq!(
        class(&c, dec!(-900), "PAGAMENTO FATURA NUBANK", "Outros"),
        INTERNAL
    );
    assert_eq!(
        class(&c, dec!(-900), "pgto  fatura cartao", "Outros"),
        INTERNAL
    );
    assert_eq!(
        class(&c, dec!(-900), "FATURA DA LUZ", "Outros"),
        REGULAR,
        "FATURA sozinha não basta"
    );
}

#[test]
fn entrada_no_cartao_e_interna_mas_compra_no_cartao_nao() {
    let k = card("k");
    assert_eq!(
        class(&k, dec!(900), "PAGAMENTO RECEBIDO", "Outros"),
        INTERNAL
    );
    assert_eq!(class(&k, dec!(30), "ESTORNO LOJA", "Outros"), INTERNAL);
    assert_eq!(class(&k, dec!(-30), "LOJA", "Compras"), REGULAR);
}

#[test]
fn saque_e_interno_e_vai_para_a_carteira() {
    let c = account("c");
    assert_eq!(
        class(&c, dec!(-200), "SAQUE 24H BANCO", "Outros"),
        WITHDRAWAL
    );
    assert_eq!(
        class(&c, dec!(-200), "BANCO 24 HORAS", "Cash withdrawal"),
        WITHDRAWAL
    );
    assert_eq!(class(&c, dec!(-200), "X", "Saque"), WITHDRAWAL);
}

#[test]
fn aplicacao_e_resgate_sao_internos_ignorando_acentos() {
    let c = account("c");
    assert_eq!(class(&c, dec!(-1000), "APLICAÇÃO CDB", "Outros"), INTERNAL);
    assert_eq!(class(&c, dec!(-1000), "aplicacao rdb", "Outros"), INTERNAL);
    assert_eq!(class(&c, dec!(1000), "RESGATE CDB", "Outros"), INTERNAL);
    assert_eq!(class(&c, dec!(-1000), "X", "Investimentos"), INTERNAL);
    assert_eq!(class(&c, dec!(-1000), "X", "Investments"), INTERNAL);
}

#[test]
fn compra_e_venda_de_renda_variavel_sao_internas_rv1() {
    let c = account("c");
    for (amount, description) in [
        (dec!(-300), "Compra de Renda Variável"),
        (dec!(300), "VENDA  RENDA VARIAVEL"),
    ] {
        assert_eq!(class(&c, amount, description, "Shopping"), INTERNAL);
    }
    for description in ["TAXA RENDA VARIAVEL", "COMPRA LOJA", "RENDA EXTRA VENDA"] {
        assert_eq!(
            class(&c, dec!(-3), description, "Shopping"),
            REGULAR,
            "{description}"
        );
    }
}

#[test]
fn as_subcategorias_de_investimento_da_pluggy_sao_internas_rv1() {
    let c = account("c");
    for category in [
        "Automatic investment",
        "Fixed income",
        "Mutual funds",
        "Variable income",
        "Margin",
        "Pension",
    ] {
        assert_eq!(class(&c, dec!(-300), "X", category), INTERNAL, "{category}");
    }
    for category in ["Proceeds interests and dividends", "Taxes on investments"] {
        assert_eq!(class(&c, dec!(-3), "X", category), REGULAR, "{category}");
    }
}

#[test]
fn contraparte_informada_pela_fonte_decide() {
    let c = account("c");
    let input = |who| ClassificationInput {
        source: &c,
        amount: brl(dec!(-500)),
        description: "PIX ENVIADO",
        category: "Transferências",
        counterparty_is_self: who,
    };
    assert_eq!(classify(&input(Some(true))), INTERNAL);
    assert_eq!(classify(&input(Some(false))), REGULAR);
    assert_eq!(classify(&input(None)), REGULAR);
}

// ---------- Par entre contas próprias ----------

fn cand(id: &str, acc: &str, date: Date, amount: Decimal) -> PairCandidate {
    PairCandidate {
        transaction_id: tx_id(id),
        account_id: AccountId::new(acc).unwrap(),
        date,
        amount: brl(amount),
    }
}

#[test]
fn saida_e_entrada_de_mesmo_valor_em_contas_diferentes_formam_par() {
    let out = cand("out", "a", TODAY, dec!(-500));
    let others = [cand("in", "b", TODAY, dec!(500))];
    assert_eq!(find_internal_pair(&out, &others), Some(tx_id("in")));
}

#[test]
fn par_aceita_ate_2_dias_de_diferenca() {
    let out = cand("out", "a", TODAY, dec!(-500));
    assert!(
        find_internal_pair(&out, &[cand("in", "b", date!(2026 - 12 - 19), dec!(500))]).is_some()
    );
    assert!(
        find_internal_pair(&out, &[cand("in", "b", date!(2026 - 12 - 15), dec!(500))]).is_some()
    );
    assert!(
        find_internal_pair(&out, &[cand("in", "b", date!(2026 - 12 - 20), dec!(500))]).is_none()
    );
}

#[test]
fn mesma_conta_ou_valor_diferente_nao_formam_par() {
    let out = cand("out", "a", TODAY, dec!(-500));
    assert!(find_internal_pair(&out, &[cand("in", "a", TODAY, dec!(500))]).is_none());
    assert!(find_internal_pair(&out, &[cand("in", "b", TODAY, dec!(499.99))]).is_none());
    assert!(find_internal_pair(&out, &[cand("in", "b", TODAY, dec!(-500))]).is_none());
}

#[test]
fn com_dois_candidatos_vence_a_data_mais_proxima_e_empate_nao_marca_nenhum() {
    let out = cand("out", "a", TODAY, dec!(-500));
    let near = cand("near", "b", date!(2026 - 12 - 18), dec!(500));
    let far = cand("far", "c", date!(2026 - 12 - 19), dec!(500));
    assert_eq!(
        find_internal_pair(&out, &[far.clone(), near]),
        Some(tx_id("near"))
    );

    let tie_a = cand("ta", "b", date!(2026 - 12 - 18), dec!(500));
    let tie_b = cand("tb", "c", date!(2026 - 12 - 16), dec!(500));
    assert_eq!(find_internal_pair(&out, &[tie_a, tie_b, far]), None);
}

#[test]
fn a_propria_transacao_nao_e_candidata() {
    let out = cand("out", "a", TODAY, dec!(-500));
    assert!(find_internal_pair(&out, std::slice::from_ref(&out)).is_none());
}

#[test]
fn entrada_com_saque_na_descricao_nao_e_saque() {
    // Estorno de saque devolve dinheiro à conta; não põe dinheiro na carteira.
    let c = account("c");
    assert!(!class(&c, dec!(200), "ESTORNO SAQUE", "Outros").is_cash_withdrawal);
}

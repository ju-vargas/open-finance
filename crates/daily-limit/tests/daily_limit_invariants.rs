//! Invariantes do Aggregate DailyLimit e decisões D1–D16 do DECISIONS.md.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod common;

use common::*;
use daily_limit::{
    AccountKind, CardId, CashExpenseId, DailyLimitError, DailyLimitEvent, ExpectedIncomeId,
    FixedBillId, SavingsBoxId, inbound::CashExpenseRecorded,
};
use rust_decimal_macros::dec;
use time::macros::date;

const TODAY: time::Date = date!(2026 - 12 - 17);

fn today_remaining(dl: &daily_limit::DailyLimit) -> rust_decimal::Decimal {
    dl.today_limit().remaining().amount()
}

fn following_limits(dl: &daily_limit::DailyLimit) -> Vec<rust_decimal::Decimal> {
    dl.days()
        .iter()
        .skip(1)
        .map(|d| d.limit().amount())
        .collect()
}

// ---------- Invariante: fórmula ----------

#[test]
fn limite_e_saldo_mais_receitas_menos_contas_menos_aportes_dividido_pelos_dias_restantes() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.register_expected_income(
        ExpectedIncomeId::new("salario").unwrap(),
        "Salário",
        brl(dec!(1500)),
        20,
        None,
        NOW,
    )
    .unwrap();
    dl.register_fixed_bill(
        FixedBillId::new("aluguel").unwrap(),
        brl(dec!(900)),
        31,
        NOW,
    )
    .unwrap();
    dl.set_goal_contribution(SavingsBoxId::new("viagem").unwrap(), brl(dec!(600)), NOW)
        .unwrap();

    // (3000 + 1500 − 900 − 600) / 34: até 19/01, a véspera do salário.
    assert_eq!(dl.remaining_days(), 15);
    assert_eq!(dl.days().len(), 15);
    assert!(dl.days().iter().all(|d| d.limit().amount() == dec!(88.23)));
    assert_eq!(dl.pending_income().amount(), dec!(1500));
    assert_eq!(dl.pending_fixed_bills().amount(), dec!(900));
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(600));
}

#[test]
fn hoje_conta_como_dia_restante_d3() {
    let dl = daily_limit_with_balance(date!(2026 - 12 - 31), dec!(300));
    assert_eq!(dl.remaining_days(), 1);
    assert_eq!(dl.today_limit().limit().amount(), dec!(300));
}

#[test]
fn recalculo_levanta_daily_limit_calculated() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(1500)), NOW)
        .unwrap();
    let events = dl.take_events();
    assert!(matches!(
        events.as_slice(),
        [DailyLimitEvent::DailyLimitCalculated {
            remaining_days: 15,
            ..
        }]
    ));
}

// ---------- Invariante: o que já ocorreu no mês não entra ----------

#[test]
fn conta_fixa_paga_receita_recebida_e_aporte_feito_saem_do_calculo() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    let income_id = ExpectedIncomeId::new("salario").unwrap();
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    dl.register_expected_income(income_id.clone(), "Salário", brl(dec!(1500)), 20, None, NOW)
        .unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap();

    dl.mark_fixed_bill_paid(bill, tx_id("pagto-aluguel"), december(), NOW)
        .unwrap();
    dl.mark_expected_income_received(income_id, NOW).unwrap();
    dl.record_goal_contribution(box_id, tx_id("aporte"), brl(dec!(600)), december(), NOW)
        .unwrap();

    assert_eq!(dl.pending_fixed_bills().amount(), dec!(0));
    assert_eq!(dl.pending_income().amount(), dec!(0));
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(0));
}

#[test]
fn aporte_parcial_reduz_so_o_que_falta() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id.clone(), tx_id("a1"), brl(dec!(250)), december(), NOW)
        .unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(350));
    dl.record_goal_contribution(box_id, tx_id("a2"), brl(dec!(500)), december(), NOW)
        .unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(0));
}

// ---------- Invariante: cada gasto reduz o limite do dia ----------

#[test]
fn cada_gasto_reduz_o_limite_do_dia_no_seu_valor() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000)); // 200/dia
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(50)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(150));
    dl.apply_transaction_imported(spend("t2", TODAY, dec!(30)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(120));
    assert!(following_limits(&dl).iter().all(|l| *l == dec!(200)));

    let events = dl.take_events();
    assert_eq!(events.len(), 2);
    assert!(matches!(
        &events[1],
        DailyLimitEvent::ExpenseDeducted { date, limit, spent, .. }
            if *date == TODAY && limit.amount() == dec!(200) && spent.amount() == dec!(80)
    ));
}

#[test]
fn entrada_de_dinheiro_nunca_reduz_o_limite_d4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(income("pix", TODAY, dec!(100), "PIX RECEBIDO"), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(200));
    assert!(dl.take_events().is_empty());
}

#[test]
fn transferencia_interna_nao_e_gasto() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let mut tx = spend("ted", TODAY, dec!(500));
    tx.is_internal_transfer = true;
    dl.apply_transaction_imported(tx, NOW).unwrap();
    assert_eq!(today_remaining(&dl), dec!(200));
}

// ---------- Invariante: excesso diluído ----------

#[test]
fn excesso_do_dia_e_diluido_igualmente_nos_dias_seguintes_d7() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000)); // 200/dia, 15 dias
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(340)), NOW)
        .unwrap();

    // excesso 140 / 14 dias seguintes = 10 a menos em cada
    assert_eq!(dl.today_limit().spent().amount(), dec!(340));
    assert_eq!(following_limits(&dl), vec![dec!(190); 14]);

    let events = dl.take_events();
    assert!(matches!(events[0], DailyLimitEvent::ExpenseDeducted { .. }));
    assert!(matches!(&events[1], DailyLimitEvent::ExcessDiluted { days, .. } if days.len() == 15));
}

#[test]
fn no_ultimo_dia_o_excesso_fica_no_dia_d7() {
    let last = date!(2026 - 12 - 31);
    let mut dl = daily_limit_with_balance(last, dec!(100));
    dl.apply_transaction_imported(spend("t1", last, dec!(150)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(-50));
    let events = dl.take_events();
    assert_eq!(
        events.len(),
        1,
        "sem dias para diluir, não há ExcessDiluted"
    );
}

// ---------- D2: recálculo sem contar duas vezes ----------

#[test]
fn saldo_atualizado_depois_do_gasto_nao_conta_o_gasto_de_novo_d2() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(50)), NOW)
        .unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2950)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(150));
    assert!(following_limits(&dl).iter().all(|l| *l == dec!(200)));
}

#[test]
fn compra_no_cartao_conta_uma_vez_com_a_fatura_em_aberto_d1_d11() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("cartao-1", TODAY, dec!(100)), NOW)
        .unwrap();
    dl.update_card_open_bill(CardId::new("cartao").unwrap(), brl(dec!(100)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(100));
    assert!(following_limits(&dl).iter().all(|l| *l == dec!(200)));
}

#[test]
fn contas_que_nao_sao_correntes_nao_entram_no_saldo_i2() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.update_account_balance(
        daily_limit::AccountId::new("caixinha-cdb").unwrap(),
        AccountKind::Investment,
        brl(dec!(10000)),
        NOW,
    )
    .unwrap();
    assert_eq!(dl.today_limit().limit().amount(), dec!(200));
}

// ---------- D5 e D15: conta fixa e aporte não são gasto ----------

#[test]
fn pagamento_de_conta_fixa_ja_abatido_e_desfeito_d5() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap(); // 2100/15 = 140

    dl.apply_transaction_imported(spend("pagto", TODAY, dec!(900)), NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(bill, tx_id("pagto"), december(), NOW)
        .unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2100)), NOW)
        .unwrap();

    assert_eq!(today_remaining(&dl), dec!(140));
    assert!(following_limits(&dl).iter().all(|l| *l == dec!(140)));
}

#[test]
fn aporte_ja_abatido_e_desfeito_d5() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap(); // 160/dia
    dl.apply_transaction_imported(spend("aporte", TODAY, dec!(600)), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id, tx_id("aporte"), brl(dec!(600)), december(), NOW)
        .unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2400)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(160));
}

#[test]
fn conta_paga_antes_da_transacao_chegar_nunca_e_abatida_d15() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(bill, tx_id("pagto"), december(), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("pagto", TODAY, dec!(900)), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

// ---------- Idempotência ----------

#[test]
fn mesma_transacao_recebida_duas_vezes_abate_uma_vez() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(50)), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(50)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(150));
    assert_eq!(dl.take_events().len(), 1);
}

#[test]
fn mesmo_gasto_em_dinheiro_recebido_duas_vezes_abate_uma_vez() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let cash = CashExpenseRecorded {
        cash_expense_id: CashExpenseId::new("c1").unwrap(),
        date: TODAY,
        amount: brl(dec!(30)),
        category: "Feira".into(),
    };
    dl.apply_cash_expense_recorded(cash.clone(), NOW).unwrap();
    dl.apply_cash_expense_recorded(cash, NOW).unwrap();
    assert_eq!(today_remaining(&dl), dec!(170));
    assert_eq!(dl.wallet().amount(), dec!(-30));
}

#[test]
fn mesmo_aporte_recebido_duas_vezes_conta_uma_vez() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id.clone(), tx_id("a1"), brl(dec!(200)), december(), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id, tx_id("a1"), brl(dec!(200)), december(), NOW)
        .unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(400));
}

// ---------- D13 e D8: arredondamento e limite negativo ----------

#[test]
fn limite_e_arredondado_para_baixo_em_centavos_d13() {
    let dl = daily_limit_with_balance(TODAY, dec!(100)); // 6.666...
    assert_eq!(dl.today_limit().limit().amount(), dec!(6.66));
}

#[test]
fn limite_negativo_e_guardado_e_arredondado_para_baixo_d8_d13() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(0));
    dl.register_fixed_bill(
        FixedBillId::new("aluguel").unwrap(),
        brl(dec!(100)),
        31,
        NOW,
    )
    .unwrap();
    assert_eq!(dl.today_limit().limit().amount(), dec!(-6.67));
}

// ---------- D14: data do gasto ----------

#[test]
fn gasto_de_dia_anterior_ou_futuro_nao_reduz_o_limite_de_hoje_d14() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("ontem", date!(2026 - 12 - 16), dec!(50)), NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("amanha", date!(2026 - 12 - 18), dec!(50)), NOW)
        .unwrap();
    assert_eq!(today_remaining(&dl), dec!(200));
    assert!(dl.take_events().is_empty());
}

// ---------- D16: carteira ----------

#[test]
fn saque_vai_para_a_carteira_e_gasto_em_dinheiro_sai_dela_d16() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let mut saque = spend("saque", TODAY, dec!(200));
    saque.is_internal_transfer = true;
    saque.is_cash_withdrawal = true;
    dl.apply_transaction_imported(saque, NOW).unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2800)), NOW)
        .unwrap();
    assert_eq!(dl.wallet().amount(), dec!(200));
    assert_eq!(today_remaining(&dl), dec!(200), "saque não é gasto");

    dl.apply_cash_expense_recorded(
        CashExpenseRecorded {
            cash_expense_id: CashExpenseId::new("feira").unwrap(),
            date: TODAY,
            amount: brl(dec!(30)),
            category: "Feira".into(),
        },
        NOW,
    )
    .unwrap();
    assert_eq!(dl.wallet().amount(), dec!(170));
    assert_eq!(today_remaining(&dl), dec!(170));
    assert!(following_limits(&dl).iter().all(|l| *l == dec!(200)));
}

#[test]
fn adjust_wallet_soma_o_dinheiro_que_ja_existia() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.adjust_wallet(brl(dec!(150)), NOW).unwrap();
    assert_eq!(dl.today_limit().limit().amount(), dec!(210));
}

// ---------- D6: receita esperada reconhecida ----------

#[test]
fn entrada_parecida_perto_do_dia_previsto_marca_a_receita_como_recebida_d6_g4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let salario = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(salario, "Salário", brl(dec!(1500)), 19, None, NOW)
        .unwrap();
    // 1470 está a 2% de 1500; dia 17 está a 2 dias do 19.
    dl.apply_transaction_imported(income("sal", TODAY, dec!(1470), "TED EMPRESA X"), NOW)
        .unwrap();
    assert_eq!(dl.pending_income().amount(), dec!(0));
}

#[test]
fn entrada_com_palavra_chave_marca_a_receita_mesmo_com_valor_diferente_g4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let freela = ExpectedIncomeId::new("freela").unwrap();
    dl.register_expected_income(freela, "Freela", brl(dec!(800)), 28, Some("acme"), NOW)
        .unwrap();
    dl.apply_transaction_imported(income("f", TODAY, dec!(650), "PIX ACME LTDA"), NOW)
        .unwrap();
    assert_eq!(dl.pending_income().amount(), dec!(0));
}

#[test]
fn entrada_que_casa_com_duas_receitas_nao_marca_nenhuma_g4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.register_expected_income(
        ExpectedIncomeId::new("a").unwrap(),
        "A",
        brl(dec!(1000)),
        16,
        None,
        NOW,
    )
    .unwrap();
    // Dias 16 e 18: os dois a 1 dia do depósito, sem desempate (IR1).
    dl.register_expected_income(
        ExpectedIncomeId::new("b").unwrap(),
        "B",
        brl(dec!(1000)),
        18,
        None,
        NOW,
    )
    .unwrap();
    dl.apply_transaction_imported(income("x", TODAY, dec!(1000), "PIX"), NOW)
        .unwrap();
    assert!(dl.expected_incomes().all(|(_, i)| !i.received()));
}

// ---------- Virada do dia ----------

#[test]
fn virada_do_dia_zera_o_gasto_e_recalcula_com_o_saldo_novo() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    dl.apply_transaction_imported(spend("t1", TODAY, dec!(340)), NOW)
        .unwrap();
    dl.update_account_balance(account(), AccountKind::Checking, brl(dec!(2660)), NOW)
        .unwrap();
    dl.advance_day(date!(2026 - 12 - 18), NOW).unwrap();
    assert_eq!(dl.remaining_days(), 14);
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
    assert_eq!(dl.today_limit().limit().amount(), dec!(190));
}

// ---------- Erros e segurança de entrada ----------

#[test]
fn moeda_diferente_e_recusada() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let usd = daily_limit::Money::new(dec!(10), "USD").unwrap();
    let err = dl
        .update_account_balance(account(), AccountKind::Checking, usd, NOW)
        .unwrap_err();
    assert_eq!(err, DailyLimitError::CurrencyMismatch);
}

#[test]
fn virada_para_tras_ou_fora_do_mes_e_recusada() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    assert_eq!(
        dl.advance_day(date!(2026 - 12 - 16), NOW).unwrap_err(),
        DailyLimitError::DayNotAfterToday
    );
    assert_eq!(
        dl.advance_day(date!(2027 - 01 - 01), NOW).unwrap_err(),
        DailyLimitError::DateOutsideMonth
    );
}

#[test]
fn identificadores_vazios_ou_enormes_sao_recusados() {
    assert!(daily_limit::TransactionId::new("").is_err());
    assert!(daily_limit::TransactionId::new(&"x".repeat(1000)).is_err());
}

#[test]
fn moeda_invalida_e_recusada() {
    assert!(daily_limit::Money::new(dec!(1), "real").is_err());
    assert!(daily_limit::Money::new(dec!(1), "BR").is_err());
}

#[test]
fn gasto_em_dinheiro_com_valor_nao_positivo_e_recusado() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let err = dl
        .apply_cash_expense_recorded(
            CashExpenseRecorded {
                cash_expense_id: CashExpenseId::new("c").unwrap(),
                date: TODAY,
                amount: brl(dec!(0)),
                category: "x".into(),
            },
            NOW,
        )
        .unwrap_err();
    assert_eq!(err, DailyLimitError::NonPositiveAmount);
}

#[test]
fn novo_daily_limit_comeca_na_versao_zero() {
    let dl = daily_limit_with_balance(TODAY, dec!(3000));
    assert_eq!(dl.version(), 0);
}

#[test]
fn receita_esperada_guarda_descricao_valor_dia_e_palavra_chave_d6() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let id = ExpectedIncomeId::new("salario").unwrap();
    dl.register_expected_income(
        id.clone(),
        "  Salário  ",
        brl(dec!(1500)),
        5,
        Some("empresa x"),
        NOW,
    )
    .unwrap();
    let income = dl.expected_income(&id).unwrap();
    assert_eq!(income.description(), "Salário");
    assert_eq!(income.amount().amount(), dec!(1500));
    assert_eq!(income.day(), 5);
    assert_eq!(income.match_keyword(), Some("EMPRESA X"));
    assert!(!income.received());
}

#[test]
fn receita_esperada_com_descricao_vazia_ou_com_controle_e_recusada() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let id = ExpectedIncomeId::new("x").unwrap();
    for bad in ["   ", "linha\nquebrada"] {
        assert_eq!(
            dl.register_expected_income(id.clone(), bad, brl(dec!(1)), 5, None, NOW)
                .unwrap_err(),
            DailyLimitError::InvalidText
        );
    }
}

// ---------- G16 e GW4: mês do aporte e do pagamento ----------

fn november() -> daily_limit::YearMonth {
    daily_limit::YearMonth::new(2026, time::Month::November)
}

#[test]
fn aporte_de_outro_mes_nao_diminui_o_aporte_a_fazer_mas_nao_e_gasto_g16() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id, tx_id("velho"), brl(dec!(600)), november(), NOW)
        .unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(600));
    dl.apply_transaction_imported(spend("velho", TODAY, dec!(600)), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

#[test]
fn pagamento_de_outro_mes_nao_marca_a_conta_do_mes_mas_nao_e_gasto_g16() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    dl.apply_transaction_imported(spend("velho", TODAY, dec!(900)), NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(bill, tx_id("velho"), november(), NOW)
        .unwrap();
    assert_eq!(dl.pending_fixed_bills().amount(), dec!(900));
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

#[test]
fn conta_removida_sai_do_limite_e_remover_de_novo_nao_muda_nada_gw4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let bill = FixedBillId::new("aluguel").unwrap();
    dl.register_fixed_bill(bill.clone(), brl(dec!(900)), 31, NOW)
        .unwrap();
    dl.mark_fixed_bill_paid(bill.clone(), tx_id("pagto"), december(), NOW)
        .unwrap();
    dl.register_fixed_bill(FixedBillId::new("luz").unwrap(), brl(dec!(150)), 31, NOW)
        .unwrap();
    dl.remove_fixed_bill(FixedBillId::new("luz").unwrap(), NOW)
        .unwrap();
    assert_eq!(dl.pending_fixed_bills().amount(), dec!(0));
    assert_eq!(today_remaining(&dl), dec!(200));
    dl.remove_fixed_bill(bill.clone(), NOW).unwrap();
    let before = dl.snapshot();
    dl.remove_fixed_bill(bill, NOW).unwrap();
    assert_eq!(dl.snapshot(), before);
    assert!(dl.snapshot().fixed_bills.is_empty());
    // O pagamento já reconhecido continua fora dos gastos.
    dl.apply_transaction_imported(spend("pagto", TODAY, dec!(900)), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

#[test]
fn caixinha_encerrada_sai_do_limite_e_encerrar_de_novo_nao_muda_nada_gw4() {
    let mut dl = daily_limit_with_balance(TODAY, dec!(3000));
    let box_id = SavingsBoxId::new("viagem").unwrap();
    dl.set_goal_contribution(box_id.clone(), brl(dec!(600)), NOW)
        .unwrap();
    dl.record_goal_contribution(box_id.clone(), tx_id("a1"), brl(dec!(100)), december(), NOW)
        .unwrap();
    dl.remove_goal_contribution(box_id.clone(), NOW).unwrap();
    assert_eq!(dl.pending_goal_contributions().amount(), dec!(0));
    assert_eq!(today_remaining(&dl), dec!(200));
    let before = dl.snapshot();
    dl.remove_goal_contribution(box_id, NOW).unwrap();
    assert_eq!(dl.snapshot(), before);
    dl.apply_transaction_imported(spend("a1", TODAY, dec!(100)), NOW)
        .unwrap();
    assert_eq!(dl.today_limit().spent().amount(), dec!(0));
}

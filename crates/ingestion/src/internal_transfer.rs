//! Regras de **Internal Transfer** (I3, ver `DECISIONS.md`).

use time::Date;

use crate::text::for_matching;
use crate::transaction::{Classification, Transaction, TransactionSource};
use crate::{AccountId, Money, TransactionId};

/// Até quantos dias de diferença uma saída e uma entrada formam um par.
const PAIR_MAX_DAYS: u32 = 2;

const BILL_PAYMENT_CATEGORIES: [&str; 2] = ["CREDIT CARD PAYMENT", "PAGAMENTO DE FATURA"];
const WITHDRAWAL_CATEGORIES: [&str; 2] = ["CASH WITHDRAWAL", "SAQUE"];
/// "Investments" e as subcategorias dela na Pluggy, menos a de juros e
/// dividendos, que são dinheiro novo (RV1).
const INVESTMENT_CATEGORIES: [&str; 8] = [
    "INVESTMENTS",
    "INVESTIMENTOS",
    "AUTOMATIC INVESTMENT",
    "FIXED INCOME",
    "MUTUAL FUNDS",
    "VARIABLE INCOME",
    "MARGIN",
    "PENSION",
];

const INTERNAL: Classification = Classification {
    is_internal_transfer: true,
    is_cash_withdrawal: false,
};
const WITHDRAWAL: Classification = Classification {
    is_internal_transfer: true,
    is_cash_withdrawal: true,
};

/// O que as regras olham numa transação.
#[derive(Debug, Clone, Copy)]
pub struct ClassificationInput<'a> {
    pub source: &'a TransactionSource,
    pub amount: Money,
    pub description: &'a str,
    pub category: &'a str,
    /// O que a fonte diz da contraparte: `Some(true)` é o próprio usuário.
    pub counterparty_is_self: Option<bool>,
}

/// Regras que dependem só da própria transação. O par entre contas fica em
/// [`find_internal_pair`], porque precisa olhar outras transações.
pub fn classify(input: &ClassificationInput<'_>) -> Classification {
    if input.counterparty_is_self == Some(true) {
        return INTERNAL;
    }
    if matches!(input.source, TransactionSource::Card(_)) && input.amount.is_positive() {
        return INTERNAL;
    }
    let description = for_matching(input.description);
    let category = for_matching(input.category);

    let looks_like_withdrawal =
        description.contains("SAQUE") || WITHDRAWAL_CATEGORIES.contains(&category.as_str());
    // Só uma saída leva dinheiro à carteira; um estorno de saque é entrada.
    if looks_like_withdrawal && input.amount.is_negative() {
        return WITHDRAWAL;
    }
    if is_bill_payment(&description, &category) || is_investment(&description, &category) {
        return INTERNAL;
    }
    Classification::default()
}

fn is_bill_payment(description: &str, category: &str) -> bool {
    let by_description = description.contains("FATURA")
        && (description.contains("PAG") || description.contains("PGTO"));
    by_description || BILL_PAYMENT_CATEGORIES.contains(&category)
}

fn is_investment(description: &str, category: &str) -> bool {
    // Sozinha, "RENDA VARIAVEL" pode ser uma taxa ou um imposto (RV1).
    let trades_variable_income = description.contains("RENDA VARIAVEL")
        && (description.contains("COMPRA") || description.contains("VENDA"));
    trades_variable_income
        || description.contains("APLICACAO")
        || description.contains("RESGATE")
        || INVESTMENT_CATEGORIES.contains(&category)
}

/// Por que o dinheiro entrou numa conta ou saiu dela (MD1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountMovement {
    Income,
    Spending,
    CardBillPayment,
    /// Aplicado, se sai da conta; resgatado, se entra.
    Investment,
    CashWithdrawal,
    /// Uma transferência interna que não é nenhuma das outras.
    OwnTransfer,
}

impl AccountMovement {
    /// `None` numa transação do cartão.
    pub fn of(t: &Transaction) -> Option<Self> {
        if matches!(t.source(), TransactionSource::Card(_)) {
            return None;
        }
        if t.is_cash_withdrawal() {
            return Some(Self::CashWithdrawal);
        }
        if !t.is_internal_transfer() {
            return Some(if t.is_expense() {
                Self::Spending
            } else {
                Self::Income
            });
        }
        let description = for_matching(t.description());
        let category = for_matching(t.category());
        Some(if is_bill_payment(&description, &category) {
            Self::CardBillPayment
        } else if is_investment(&description, &category) {
            Self::Investment
        } else {
            Self::OwnTransfer
        })
    }
}

/// Uma transação de conta que pode formar par.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairCandidate {
    pub transaction_id: TransactionId,
    pub account_id: AccountId,
    pub date: Date,
    pub amount: Money,
}

/// Procura a contrapartida de `tx`: valor oposto, outra conta, até 2 dias.
/// Vence a de data mais próxima; empate não marca nenhuma.
pub fn find_internal_pair(
    tx: &PairCandidate,
    candidates: &[PairCandidate],
) -> Option<TransactionId> {
    let opposite = tx.amount.negated();
    let mut matches: Vec<(u32, &PairCandidate)> = candidates
        .iter()
        .filter(|c| c.transaction_id != tx.transaction_id)
        .filter(|c| c.account_id != tx.account_id)
        .filter(|c| c.amount == opposite)
        .map(|c| (tx.date.to_julian_day().abs_diff(c.date.to_julian_day()), c))
        .filter(|(days, _)| *days <= PAIR_MAX_DAYS)
        .collect();
    matches.sort_by_key(|(days, _)| *days);
    match matches.as_slice() {
        [(_, only)] => Some(only.transaction_id.clone()),
        [(best, first), (second, _), ..] if best < second => Some(first.transaction_id.clone()),
        _ => None,
    }
}

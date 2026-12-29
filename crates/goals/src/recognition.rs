//! Reconhecimento de pagamentos, aportes e resgates nas transações de
//! Ingestion (G4, G12, G13). Serviço de domínio: só lê os Aggregates; quem
//! liga a transação é o comando do item escolhido.

use rust_decimal::Decimal;
use time::Date;

use crate::{
    FixedBill, FixedBillId, MatchKind, Money, SavingsBox, SavingsBoxId, TransactionId, YearMonth,
};

/// ±5% do valor esperado (G4).
const AMOUNT_TOLERANCE: Decimal = Decimal::from_parts(5, 0, 0, false, 2);
/// Até 5 dias do dia previsto (G4).
const DAY_TOLERANCE: u8 = 5;

/// A transação como o Goals a lê de Ingestion (conformista). Saída de
/// dinheiro tem valor negativo.
#[derive(Debug, Clone, Copy)]
pub struct TransactionToMatch<'a> {
    pub transaction_id: &'a TransactionId,
    pub date: Date,
    pub amount: Money,
    pub description: &'a str,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Candidate {
    FixedBill(FixedBillId),
    Contribution(SavingsBoxId),
    Withdrawal(SavingsBoxId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recognition {
    Nothing,
    One {
        candidate: Candidate,
        how: MatchKind,
    },
    /// Dois ou mais candidatos: nada é ligado, e o usuário escolhe (G4). A
    /// escolha liga do mesmo jeito que o empate foi achado (GW5).
    Tie {
        candidates: Vec<Candidate>,
        how: MatchKind,
    },
    /// A transação já está ligada a este item (entrega repetida).
    Already(Candidate),
}

pub fn recognize(
    tx: &TransactionToMatch<'_>,
    bills: &[FixedBill],
    boxes: &[SavingsBox],
    default_contribution_day: u8,
) -> Recognition {
    if let Some(already) = already_linked(tx.transaction_id, bills, boxes) {
        return Recognition::Already(already);
    }
    let month = YearMonth::of(tx.date);
    let description = tx.description.to_uppercase();
    let has_keyword = |k: Option<&str>| k.is_some_and(|k| description.contains(k));
    let outflow = tx.amount.is_negative();
    let inflow = tx.amount.is_positive();

    let bills_open: Vec<&FixedBill> = bills
        .iter()
        .filter(|b| outflow && !b.is_removed() && !b.is_paid_in(month))
        .collect();
    let boxes_open: Vec<&SavingsBox> = boxes
        .iter()
        .filter(|b| !b.is_closed() && b.existed_on(tx.date) && b.group().is_none())
        .collect();

    let mut by_keyword: Vec<Candidate> = bills_open
        .iter()
        .filter(|b| has_keyword(b.match_keyword()))
        .map(|b| Candidate::FixedBill(b.id().clone()))
        .collect();
    by_keyword.extend(boxes_open.iter().filter_map(|b| {
        if !has_keyword(b.match_keyword()) {
            None
        } else if outflow {
            Some(Candidate::Contribution(b.id().clone()))
        } else if inflow {
            Some(Candidate::Withdrawal(b.id().clone()))
        } else {
            None
        }
    }));
    if !by_keyword.is_empty() {
        return decide(by_keyword, MatchKind::Keyword);
    }
    if !outflow {
        return Recognition::Nothing;
    }

    let amount = tx.amount.abs();
    let mut by_amount: Vec<Candidate> = bills_open
        .iter()
        .filter(|b| close(amount, b.amount(), tx.date, b.due_day()))
        .map(|b| Candidate::FixedBill(b.id().clone()))
        .collect();
    by_amount.extend(
        boxes_open
            .iter()
            .filter(|b| {
                let expected = b.monthly_contribution();
                let day = b.contribution_day().unwrap_or(default_contribution_day);
                // Com aporte zero, a tolerância é zero e nenhuma saída bate.
                !b.linked_by_amount_in(month) && close(amount, expected, tx.date, day)
            })
            .map(|b| Candidate::Contribution(b.id().clone())),
    );
    decide(by_amount, MatchKind::AmountAndDate)
}

fn decide(mut candidates: Vec<Candidate>, how: MatchKind) -> Recognition {
    candidates.sort();
    match candidates.len() {
        0 => Recognition::Nothing,
        1 => match candidates.pop() {
            Some(candidate) => Recognition::One { candidate, how },
            None => Recognition::Nothing,
        },
        _ => Recognition::Tie { candidates, how },
    }
}

fn already_linked(
    transaction_id: &TransactionId,
    bills: &[FixedBill],
    boxes: &[SavingsBox],
) -> Option<Candidate> {
    if let Some(b) = bills.iter().find(|b| b.holds(transaction_id)) {
        return Some(Candidate::FixedBill(b.id().clone()));
    }
    boxes.iter().find_map(|b| {
        if b.holds_contribution(transaction_id) {
            Some(Candidate::Contribution(b.id().clone()))
        } else if b.holds_withdrawal(transaction_id) {
            Some(Candidate::Withdrawal(b.id().clone()))
        } else {
            None
        }
    })
}

/// A transação é desta conta ativa: já ligada a ela, com a palavra-chave
/// dela ou com valor e dia perto dos dela (G4). Não olha se a conta já está
/// paga no mês (SG7).
pub(crate) fn belongs_to_bill(tx: &TransactionToMatch<'_>, bill: &FixedBill) -> bool {
    if bill.is_removed() {
        return false;
    }
    let keyword = bill
        .match_keyword()
        .is_some_and(|k| tx.description.to_uppercase().contains(k));
    bill.holds(tx.transaction_id)
        || keyword
        || (tx.amount.is_negative()
            && close(tx.amount.abs(), bill.amount(), tx.date, bill.due_day()))
}

/// Valor a ±5% do esperado e data a até 5 dias do dia previsto no mês da
/// transação; um dia maior que o mês vira o último dia (G13).
fn close(amount: Money, expected: Money, date: Date, expected_day: u8) -> bool {
    let tolerance = expected.amount().checked_mul(AMOUNT_TOLERANCE);
    let diff = amount
        .amount()
        .checked_sub(expected.amount())
        .map(|d| d.abs());
    let amount_ok = matches!((diff, tolerance), (Some(d), Some(t)) if d <= t);
    let last_day = YearMonth::of(date).last_day();
    let day_ok = date.day().abs_diff(expected_day.min(last_day)) <= DAY_TOLERANCE;
    amount_ok && day_ok
}

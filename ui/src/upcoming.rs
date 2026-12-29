//! "Até o fim do mês" e o resumo das receitas e das contas (VS5, VS6).

use app::{ExpectedIncomeView, FixedBillView, SavingsBoxStatusView, SavingsBoxView};
use rust_decimal::Decimal;

use crate::chart::{number, share, total};
use crate::today::brl;

fn reais(amount: Decimal) -> String {
    brl(&format!("{amount:.2}")).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingLine {
    pub day: u8,
    pub name: String,
    pub detail: &'static str,
    /// Com o sinal: "+ R$ 850,00" ou "− R$ 49,90".
    pub amount: String,
    pub late: bool,
}

/// Contas não pagas, receitas não recebidas e aportes não feitos, pelo dia.
/// Um dia que o mês não tem vale o último (VS5).
pub fn upcoming(
    bills: &[FixedBillView],
    incomes: &[ExpectedIncomeView],
    boxes: &[SavingsBoxView],
    default_day: u8,
    last_day: u8,
) -> Vec<UpcomingLine> {
    let bills = bills
        .iter()
        .filter(|b| !b.paid_this_month)
        .map(|b| UpcomingLine {
            day: b.due_day.min(last_day),
            name: b.description.clone(),
            detail: if b.overdue {
                "Conta fixa atrasada"
            } else {
                "Conta fixa a pagar"
            },
            amount: format!("− {}", reais(number(&b.amount))),
            late: b.overdue,
        });
    let incomes = incomes
        .iter()
        .filter(|i| !i.received)
        .map(|i| UpcomingLine {
            day: i.day.min(last_day),
            name: i.description.clone(),
            detail: if i.overdue {
                "Receita atrasada, fora do limite até cair"
            } else {
                "Receita a receber"
            },
            amount: format!("+ {}", reais(number(&i.amount))),
            late: i.overdue,
        });
    let boxes = boxes
        .iter()
        .filter(|b| b.status == SavingsBoxStatusView::InProgress)
        .filter_map(|b| {
            let left = number(&b.monthly_contribution)
                .checked_sub(number(&b.contributed_this_month))
                .filter(|v| *v > Decimal::ZERO)?;
            Some(UpcomingLine {
                day: b.contribution_day.unwrap_or(default_day).min(last_day),
                name: format!("Aporte em {}", b.name),
                detail: if b.contribution_missed {
                    "Aporte do mês perdido"
                } else {
                    "Aporte do mês"
                },
                amount: format!("− {}", reais(left)),
                late: b.contribution_missed,
            })
        });
    let mut lines: Vec<UpcomingLine> = bills.chain(incomes).chain(boxes).collect();
    lines.sort_by(|a, b| (a.day, &a.name).cmp(&(b.day, &b.name)));
    lines
}

/// Quanto falta e quanto já foi, das receitas ou das contas do mês.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthSummary {
    pub pending: String,
    pub done: String,
    pub total: String,
    /// A parte já feita, de 0 a 100.
    pub done_percent: Decimal,
}

fn summary(items: impl Iterator<Item = (bool, Decimal)>) -> MonthSummary {
    let (done, pending): (Vec<_>, Vec<_>) = items.partition(|(done, _)| *done);
    let done = total(done.into_iter().map(|(_, v)| v));
    let pending = total(pending.into_iter().map(|(_, v)| v));
    let all = total([done, pending]);
    MonthSummary {
        pending: reais(pending),
        done: reais(done),
        total: reais(all),
        done_percent: share(done, all),
    }
}

pub fn income_summary(list: &[ExpectedIncomeView]) -> MonthSummary {
    summary(list.iter().map(|i| (i.received, number(&i.amount))))
}

pub fn income_state(income: &ExpectedIncomeView) -> &'static str {
    match (income.received, income.overdue) {
        (true, _) => "recebida",
        (false, true) => "atrasada, fora do limite até cair",
        (false, false) => "a receber",
    }
}

pub fn bill_summary(list: &[FixedBillView]) -> MonthSummary {
    summary(list.iter().map(|b| (b.paid_this_month, number(&b.amount))))
}

/// A situação de uma conta no mês, da menos para a mais urgente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BillState {
    Paid,
    Due,
    Late,
}

impl BillState {
    pub fn of(bill: &FixedBillView) -> Self {
        match (bill.paid_this_month, bill.overdue) {
            (true, _) => Self::Paid,
            (false, true) => Self::Late,
            (false, false) => Self::Due,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Paid => "paga",
            Self::Due => "a pagar",
            Self::Late => "atrasada",
        }
    }

    pub fn class(self) -> &'static str {
        match self {
            Self::Paid => "has",
            Self::Due => "next",
            Self::Late => "late",
        }
    }
}

/// Atrasadas, a pagar e pagas; em cada grupo, pelo dia.
pub fn sorted_bills(mut list: Vec<FixedBillView>) -> Vec<FixedBillView> {
    list.sort_by(|a, b| {
        BillState::of(b)
            .cmp(&BillState::of(a))
            .then(a.due_day.cmp(&b.due_day))
    });
    list
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthDay {
    pub day: u8,
    /// A pior situação entre as contas do dia.
    pub state: Option<BillState>,
    /// "Internet: R$ 119,90 · atrasada", uma conta por linha.
    pub label: String,
}

pub fn month_days(list: &[FixedBillView], last_day: u8) -> Vec<MonthDay> {
    (1..=last_day)
        .map(|day| {
            let bills: Vec<&FixedBillView> = list
                .iter()
                .filter(|b| b.due_day.min(last_day) == day)
                .collect();
            MonthDay {
                day,
                state: bills.iter().map(|b| BillState::of(b)).max(),
                label: bills
                    .iter()
                    .map(|b| {
                        let amount = reais(number(&b.amount));
                        let state = BillState::of(b).label();
                        format!("{}: {amount} · {state}", b.description)
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            }
        })
        .collect()
}

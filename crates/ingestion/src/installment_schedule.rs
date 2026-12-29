//! As compras parceladas de um cartão, fatura a fatura, até a última parcela
//! (BC13). Só leitura.

use std::collections::{BTreeMap, BTreeSet};

use rust_decimal::Decimal;
use time::Date;

use crate::billing_cycle::{BillDates, BillingCycle};
use crate::card::Card;
use crate::card_bills::of_card_between;
use crate::category_rule::{installment_number, shown_name};
use crate::error::{IngestionError, RepositoryError};
use crate::repository::TransactionRepository;
use crate::{Money, text};

/// As faturas já fechadas que entram, para comparar.
const PAST_BILLS: usize = 3;
/// Mais que as 99 parcelas possíveis: uma data absurda do banco não alonga a
/// conta.
const MAX_BILLS: usize = 110;
/// Parcelas da mesma compra podem diferir em centavos.
const AMOUNT_TOLERANCE: Decimal = Decimal::ONE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledBill {
    pub dates: BillDates,
    pub installments: Money,
    /// As outras compras. Nas próximas faturas ainda não há nenhuma.
    pub other: Money,
    pub is_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledInstallment {
    pub amount: Money,
    /// O banco ainda não a informou: vem do número da última informada.
    pub is_forecast: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallmentPurchase {
    pub name: String,
    /// Uma posição por fatura de `InstallmentSchedule::bills`.
    pub installments: Vec<Option<ScheduledInstallment>>,
    /// O que ainda não foi lançado.
    pub remaining: Money,
    /// O vencimento da fatura da última parcela.
    pub last_due: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallmentSchedule {
    /// Em ordem e sem falhas, até a da última parcela.
    pub bills: Vec<ScheduledBill>,
    /// As que ainda pesam na fatura aberta ou nas próximas; primeiro a que
    /// acaba antes.
    pub purchases: Vec<InstallmentPurchase>,
}

struct Part {
    closing: Date,
    name: String,
    number: Option<(u8, u8)>,
    amount: Money,
    charged: bool,
    is_forecast: bool,
}

impl Part {
    /// A mesma parcela não aparece duas vezes numa compra.
    fn is_same_slot(&self, other: &Self) -> bool {
        match (self.number, other.number) {
            (Some(a), Some(b)) => a == b,
            _ => self.closing == other.closing,
        }
    }

    fn belongs_to(&self, purchase: &[Self]) -> bool {
        let Some(last) = purchase.last() else {
            return false;
        };
        let close = self
            .amount
            .checked_sub(last.amount)
            .is_ok_and(|d| d.amount().abs() <= AMOUNT_TOLERANCE);
        close
            && text::for_matching(&self.name) == text::for_matching(&last.name)
            && self.number.map(|n| n.1) == last.number.map(|n| n.1)
            && !purchase.iter().any(|p| p.is_same_slot(self))
    }
}

/// O começo de cada fatura fechada mostrada, da mais recente para a mais
/// antiga, e o de uma a mais, que só diz se a mais antiga está completa.
fn past_starts(cycle: BillingCycle, today: Date) -> Result<Vec<Date>, IngestionError> {
    let mut start = cycle.last_closing(today)?;
    let mut starts = Vec::new();
    for _ in 0..=PAST_BILLS {
        let eve = start.previous_day().ok_or(IngestionError::Overflow)?;
        start = cycle.last_closing(eve)?;
        starts.push(start);
    }
    Ok(starts)
}

fn add_forecast(cycle: BillingCycle, purchase: &mut Vec<Part>) -> Result<(), IngestionError> {
    // Só a partir de uma parcela que o banco ainda espera: uma compra
    // antecipada ou cancelada some da lista dele.
    let Some(last) = purchase.last().filter(|p| !p.charged) else {
        return Ok(());
    };
    let Some((at, of)) = last.number else {
        return Ok(());
    };
    let (name, amount, mut closing) = (last.name.clone(), last.amount, last.closing);
    for n in at.saturating_add(1)..=of {
        closing = cycle.bill_of(closing)?.closing;
        purchase.push(Part {
            closing,
            name: name.clone(),
            number: Some((n, of)),
            amount,
            charged: false,
            is_forecast: true,
        });
    }
    Ok(())
}

/// `None` sem as datas do cartão ou sem nenhuma parcela a pesar.
pub fn installment_schedule<R: TransactionRepository + ?Sized>(
    store: &R,
    card: &Card,
    today: Date,
) -> Result<Option<InstallmentSchedule>, RepositoryError> {
    let Some(cycle) = card.billing_cycle() else {
        return Ok(None);
    };
    let starts = past_starts(cycle, today).map_err(|_| RepositoryError::Unavailable)?;
    let from = starts.last().copied().unwrap_or(today);
    let charged: Vec<(Date, Money, String)> = of_card_between(store, card, from, today)?
        .iter()
        .map(|t| (t.date(), t.amount(), t.description().to_owned()))
        .collect();
    schedule(cycle, card, &charged, &starts, today).map_err(|_| RepositoryError::Unavailable)
}

fn schedule(
    cycle: BillingCycle,
    card: &Card,
    charged: &[(Date, Money, String)],
    past_starts: &[Date],
    today: Date,
) -> Result<Option<InstallmentSchedule>, IngestionError> {
    let zero = Money::zero(card.open_bill().currency());
    let open = cycle.bill_of(today)?;
    let (mut parts, other) = charged_parts(cycle, charged, zero)?;
    parts.extend(expected_parts(cycle, card, open)?);
    parts.sort_by_cached_key(|p| (p.closing, p.number, p.amount.amount(), p.name.clone()));

    let mut purchases = group_by_purchase(parts);
    for purchase in &mut purchases {
        add_forecast(cycle, purchase)?;
    }
    let last = purchases.iter().flatten().map(|p| p.closing).max();
    let Some(last) = last.filter(|last| *last >= open.closing) else {
        return Ok(None);
    };

    let mut dates = match oldest_complete(past_starts, charged) {
        Some(start) => cycle.bill_of(start)?,
        None => open,
    };
    let mut bills = Vec::new();
    for _ in 0..MAX_BILLS {
        let installments = purchases
            .iter()
            .flatten()
            .filter(|p| p.closing == dates.closing)
            .try_fold(zero, |sum, p| sum.checked_add(p.amount))?;
        bills.push(ScheduledBill {
            dates,
            installments,
            other: other.get(&dates.closing).copied().unwrap_or(zero),
            is_open: dates.closing == open.closing,
        });
        if dates.closing >= last {
            break;
        }
        dates = cycle.bill_of(dates.closing)?;
    }

    let mut rows = purchases
        .iter()
        .filter(|p| p.iter().any(|part| part.closing >= open.closing))
        .map(|p| row(cycle, p, &bills, zero))
        .collect::<Result<Vec<_>, _>>()?;
    rows.sort_by_cached_key(|r| (r.last_due, r.name.to_lowercase()));
    Ok(Some(InstallmentSchedule {
        bills,
        purchases: rows,
    }))
}

/// As parcelas já lançadas e, por fechamento, a soma das outras compras.
fn charged_parts(
    cycle: BillingCycle,
    charged: &[(Date, Money, String)],
    zero: Money,
) -> Result<(Vec<Part>, BTreeMap<Date, Money>), IngestionError> {
    let mut parts = Vec::new();
    let mut other: BTreeMap<Date, Money> = BTreeMap::new();
    for (date, amount, description) in charged.iter().filter(|(_, a, _)| a.is_negative()) {
        let closing = cycle.bill_of(*date)?.closing;
        let number = installment_number(description);
        if number.is_some() {
            parts.push(Part {
                closing,
                name: shown_name(description),
                number,
                amount: amount.negated(),
                charged: true,
                is_forecast: false,
            });
        } else {
            let sum = other.entry(closing).or_insert(zero);
            *sum = sum.checked_sub(*amount)?;
        }
    }
    Ok((parts, other))
}

/// As parcelas que o banco ainda espera, da fatura aberta em diante.
fn expected_parts(
    cycle: BillingCycle,
    card: &Card,
    open: BillDates,
) -> Result<Vec<Part>, IngestionError> {
    card.future_installments()
        .iter()
        .filter(|i| i.amount.is_negative())
        .map(|i| {
            Ok(Part {
                closing: cycle.bill_of(i.date)?.closing.max(open.closing),
                name: shown_name(&i.description),
                number: installment_number(&i.description),
                amount: i.amount.negated(),
                charged: false,
                is_forecast: false,
            })
        })
        .collect()
}

fn group_by_purchase(parts: Vec<Part>) -> Vec<Vec<Part>> {
    let mut purchases: Vec<Vec<Part>> = Vec::new();
    for part in parts {
        match purchases.iter_mut().find(|p| part.belongs_to(p)) {
            Some(purchase) => purchase.push(part),
            None => purchases.push(vec![part]),
        }
    }
    purchases
}

/// Uma fatura fechada só entra se há compras de antes dela: sem isso, o app
/// pode ter só parte dela.
fn oldest_complete(past_starts: &[Date], charged: &[(Date, Money, String)]) -> Option<Date> {
    past_starts
        .iter()
        .take(PAST_BILLS)
        .filter(|start| charged.iter().any(|(date, _, _)| date < start))
        .min()
        .copied()
}

fn row(
    cycle: BillingCycle,
    parts: &[Part],
    bills: &[ScheduledBill],
    zero: Money,
) -> Result<InstallmentPurchase, IngestionError> {
    let mut installments = Vec::with_capacity(bills.len());
    for bill in bills {
        let mut cell: Option<ScheduledInstallment> = None;
        for part in parts.iter().filter(|p| p.closing == bill.dates.closing) {
            cell = Some(match cell {
                None => ScheduledInstallment {
                    amount: part.amount,
                    is_forecast: part.is_forecast,
                },
                Some(c) => ScheduledInstallment {
                    amount: c.amount.checked_add(part.amount)?,
                    is_forecast: c.is_forecast || part.is_forecast,
                },
            });
        }
        installments.push(cell);
    }
    let remaining = parts
        .iter()
        .filter(|p| !p.charged)
        .try_fold(zero, |sum, p| sum.checked_add(p.amount))?;
    let closings: BTreeSet<Date> = parts.iter().map(|p| p.closing).collect();
    let last = closings.last().copied().ok_or(IngestionError::Overflow)?;
    // O dia antes do fechamento é desta fatura; o do fechamento, da próxima.
    let eve = last.previous_day().ok_or(IngestionError::Overflow)?;
    Ok(InstallmentPurchase {
        name: parts.last().map(|p| p.name.clone()).unwrap_or_default(),
        installments,
        remaining,
        last_due: cycle.bill_of(eve)?.due,
    })
}

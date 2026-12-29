//! A fatura em aberto do cartão (CB2) separada pelas datas (BC5).

use std::collections::BTreeMap;

use time::{Date, Duration, OffsetDateTime};

use crate::Money;
use crate::billing_cycle::{BillDates, BillingCycle};
use crate::card::{Card, FutureInstallment};
use crate::category_rule::installment_number;
use crate::error::{IngestionError, RepositoryError};
use crate::repository::{CardRepository, TransactionRepository};
use crate::transaction::{Transaction, TransactionSource};

/// O banco empurra o vencimento em fins de semana e feriados. Passado esse
/// prazo, o que sobrou da fatura fechada vai para a aberta.
const DAYS_AFTER_DUE: Duration = Duration::days(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenBill {
    pub dates: BillDates,
    /// Tudo o que foi comprado desde o último fechamento.
    pub purchases: Money,
    /// Pago antes do fechamento, ou estornado.
    pub paid_ahead: Money,
    /// Devido que não vem das compras desta fatura.
    pub carried_over: Money,
    pub owed: Money,
    /// Parcelas com data futura que ainda entram nesta fatura.
    pub coming: Money,
    /// As parcelas de `coming` (BC12).
    pub coming_items: Vec<FutureInstallment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosedBill {
    pub dates: BillDates,
    pub owed: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaterBill {
    pub dates: BillDates,
    pub installments: Money,
    /// As parcelas somadas em `installments` (BC12).
    pub items: Vec<FutureInstallment>,
}

/// `open.owed` mais `closed.owed` é sempre a fatura em aberto do cartão.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardBills {
    pub open: OpenBill,
    /// Fechada e ainda não paga.
    pub closed: Option<ClosedBill>,
    /// Da mais próxima para a mais distante, só com parcelas já conhecidas.
    pub later: Vec<LaterBill>,
}

/// O que vence de um cartão numa data, como vai para o limite (BC8).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatedBill {
    pub due: Date,
    /// A parte da fatura em aberto do cartão que vence aqui.
    pub owed: Money,
    /// Parcelas com data futura, que ainda não estão na fatura em aberto.
    pub installments: Money,
    /// A fatura que recebe as compras de hoje.
    pub is_open: bool,
}

impl CardBills {
    /// Todas as faturas, pelo vencimento.
    pub fn dated(&self) -> Vec<DatedBill> {
        let zero = Money::zero(self.open.owed.currency());
        let closed = self.closed.iter().map(|c| DatedBill {
            due: c.dates.due,
            owed: c.owed,
            installments: zero,
            is_open: false,
        });
        let open = DatedBill {
            due: self.open.dates.due,
            owed: self.open.owed,
            installments: self.open.coming,
            is_open: true,
        };
        let later = self.later.iter().map(|l| DatedBill {
            due: l.dates.due,
            owed: zero,
            installments: l.installments,
            is_open: false,
        });
        closed.chain([open]).chain(later).collect()
    }
}

/// As transações do cartão desde o último fechamento. Vazio sem as datas.
fn since_last_closing<R: TransactionRepository + ?Sized>(
    store: &R,
    card: &Card,
    today: Date,
) -> Result<Vec<Transaction>, RepositoryError> {
    let Some(cycle) = card.billing_cycle() else {
        return Ok(Vec::new());
    };
    let from = cycle
        .last_closing(today)
        .map_err(|_| RepositoryError::Unavailable)?;
    of_card_between(store, card, from, today)
}

pub(crate) fn of_card_between<R: TransactionRepository + ?Sized>(
    store: &R,
    card: &Card,
    from: Date,
    to: Date,
) -> Result<Vec<Transaction>, RepositoryError> {
    let mut found = store.transactions_between(from, to)?;
    found.retain(|t| matches!(t.source(), TransactionSource::Card(id) if id == card.card_id()));
    Ok(found)
}

/// A data e o valor delas, como as faturas pedem.
pub fn card_transactions<R: TransactionRepository + ?Sized>(
    store: &R,
    card: &Card,
    today: Date,
) -> Result<Vec<(Date, Money)>, RepositoryError> {
    Ok(since_last_closing(store, card, today)?
        .iter()
        .map(|t| (t.date(), t.amount()))
        .collect())
}

/// As parcelas já lançadas na fatura aberta, pelo número na descrição (BC12).
pub fn charged_installments<R: TransactionRepository + ?Sized>(
    store: &R,
    card: &Card,
    today: Date,
) -> Result<Vec<Transaction>, RepositoryError> {
    let mut found = since_last_closing(store, card, today)?;
    found.retain(|t| t.amount().is_negative() && installment_number(t.description()).is_some());
    Ok(found)
}

/// Tentativas num conflito de versão.
const MAX_ATTEMPTS: usize = 5;

/// Depois de uma sincronização ou de mudar as datas: publica as faturas de
/// cada cartão que mudaram, uma gravação por cartão (BC8). `today` é a data
/// local.
pub fn update_card_bills<R>(
    store: &R,
    today: Date,
    now: OffsetDateTime,
) -> Result<(), RepositoryError>
where
    R: CardRepository + TransactionRepository + ?Sized,
{
    for listed in store.all_cards()? {
        let mut saved = Err(RepositoryError::Conflict);
        for _ in 0..MAX_ATTEMPTS {
            let Some(mut card) = store.card_by_id(listed.card_id())? else {
                saved = Ok(());
                break;
            };
            let before = card.snapshot();
            let transactions = card_transactions(store, &card, today)?;
            card.update_bills(&transactions, today, now)
                .map_err(|_| RepositoryError::Unavailable)?;
            saved = if card.snapshot() == before {
                Ok(())
            } else {
                CardRepository::save(store, &mut card)
            };
            if saved != Err(RepositoryError::Conflict) {
                break;
            }
        }
        saved?;
    }
    Ok(())
}

pub(crate) fn split(
    cycle: BillingCycle,
    total: Money,
    transactions: &[(Date, Money)],
    installments: &[FutureInstallment],
    today: Date,
) -> Result<CardBills, IngestionError> {
    let zero = Money::zero(total.currency());
    let last_closing = cycle.last_closing(today)?;
    let mut purchases = zero;
    for (date, amount) in transactions {
        if (last_closing..=today).contains(date) && amount.is_negative() {
            purchases = purchases.checked_sub(*amount)?;
        }
    }

    let eve = last_closing
        .previous_day()
        .ok_or(IngestionError::Overflow)?;
    let closed_dates = cycle.bill_of(eve)?;
    let limit = closed_dates
        .due
        .checked_add(DAYS_AFTER_DUE)
        .ok_or(IngestionError::Overflow)?;
    let beyond = total.checked_sub(purchases)?;
    let closed = (beyond.is_positive() && today <= limit).then_some(ClosedBill {
        dates: closed_dates,
        owed: beyond,
    });
    let owed = total.checked_sub(closed.map_or(zero, |c| c.owed))?;

    let dates = cycle.bill_of(today)?;
    let mut coming = zero;
    let mut coming_items = Vec::new();
    let mut later: BTreeMap<Date, LaterBill> = BTreeMap::new();
    for installment in installments {
        let bill = cycle.bill_of(installment.date)?;
        if bill.closing <= dates.closing {
            coming = coming.checked_sub(installment.amount)?;
            coming_items.push(installment.clone());
            continue;
        }
        let entry = later.entry(bill.closing).or_insert(LaterBill {
            dates: bill,
            installments: zero,
            items: Vec::new(),
        });
        entry.installments = entry.installments.checked_sub(installment.amount)?;
        entry.items.push(installment.clone());
    }
    Ok(CardBills {
        open: OpenBill {
            dates,
            purchases,
            paid_ahead: purchases.checked_sub(owed)?.max(zero)?,
            carried_over: owed.checked_sub(purchases)?.max(zero)?,
            owed,
            coming,
            coming_items,
        },
        closed,
        later: later.into_values().collect(),
    })
}

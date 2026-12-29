//! A aba Cartão: as datas e as faturas de cada cartão (BC5, BC6).

use ingestion::{
    BillingCycle, Card, CardBills, CardId, CardRepository, FutureInstallment, InstallmentSchedule,
    Money, RepositoryError, Transaction, card_transactions, charged_installments,
    installment_schedule, update_card_bills,
};
use time::Date;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::reactions::MAX_ATTEMPTS;

/// Um cartão. Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct CardView {
    pub id: String,
    pub name: String,
    /// Tudo o que falta pagar, sem as parcelas futuras (CB2).
    pub owed: String,
    /// Os dias de fechamento e de vencimento, se já informados.
    pub days: Option<(u8, u8)>,
    pub bills: Option<CardBillsView>,
    /// `None` sem as datas ou sem parcelas a pesar (BC13).
    pub schedule: Option<InstallmentScheduleView>,
}

/// O gráfico das parcelas, uma posição por fatura (BC13).
#[derive(Clone, PartialEq, Eq)]
pub struct InstallmentScheduleView {
    pub bills: Vec<ScheduledBillView>,
    pub purchases: Vec<InstallmentPurchaseView>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ScheduledBillView {
    pub due: Date,
    pub installments: String,
    pub other: String,
    pub total: String,
    pub is_open: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct InstallmentPurchaseView {
    pub name: String,
    /// O valor da parcela e se ela é só prevista.
    pub installments: Vec<Option<(String, bool)>>,
    pub remaining: String,
    pub last_due: Date,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CardBillsView {
    pub open: OpenBillView,
    pub closed: Option<ClosedBillView>,
    pub later: Vec<LaterBillView>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct OpenBillView {
    pub closing: Date,
    pub due: Date,
    pub purchases: String,
    pub paid_ahead: String,
    pub carried_over: String,
    pub owed: String,
    pub coming: String,
    /// As já lançadas e as que ainda entram, por data (BC12).
    pub installments: Vec<InstallmentView>,
}

/// Uma parcela de uma fatura. Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct InstallmentView {
    pub date: Date,
    pub description: String,
    pub amount: String,
    /// Já lançada pelo banco; se não, ainda vai entrar na fatura.
    pub charged: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ClosedBillView {
    pub due: Date,
    pub owed: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct LaterBillView {
    pub due: Date,
    pub installments: String,
    /// Por data (BC12).
    pub items: Vec<InstallmentView>,
}

fn text(money: Money) -> String {
    format!("{:.2}", money.amount())
}

fn schedule_view(s: InstallmentSchedule) -> Result<InstallmentScheduleView, AppError> {
    let bills = s
        .bills
        .iter()
        .map(|b| {
            let total = b
                .installments
                .checked_add(b.other)
                .map_err(|_| AppError::StorageUnavailable)?;
            Ok(ScheduledBillView {
                due: b.dates.due,
                installments: text(b.installments),
                other: text(b.other),
                total: text(total),
                is_open: b.is_open,
            })
        })
        .collect::<Result<_, AppError>>()?;
    let purchases = s
        .purchases
        .into_iter()
        .map(|p| InstallmentPurchaseView {
            name: p.name,
            installments: p
                .installments
                .iter()
                .map(|i| i.map(|i| (text(i.amount), i.is_forecast)))
                .collect(),
            remaining: text(p.remaining),
            last_due: p.last_due,
        })
        .collect();
    Ok(InstallmentScheduleView { bills, purchases })
}

fn upcoming(i: &FutureInstallment) -> InstallmentView {
    InstallmentView {
        date: i.date,
        description: i.description.clone(),
        amount: text(i.amount.negated()),
        charged: false,
    }
}

fn charged(t: &Transaction) -> InstallmentView {
    InstallmentView {
        date: t.date(),
        description: t.description().to_owned(),
        amount: text(t.amount().negated()),
        charged: true,
    }
}

fn by_date(mut items: Vec<InstallmentView>) -> Vec<InstallmentView> {
    items.sort_by_cached_key(|i| (i.date, i.description.to_lowercase()));
    items
}

fn bills_view(bills: &CardBills, already: &[Transaction]) -> CardBillsView {
    let open = &bills.open;
    let installments = already
        .iter()
        .map(charged)
        .chain(open.coming_items.iter().map(upcoming))
        .collect();
    CardBillsView {
        open: OpenBillView {
            closing: open.dates.closing,
            due: open.dates.due,
            purchases: text(open.purchases),
            paid_ahead: text(open.paid_ahead),
            carried_over: text(open.carried_over),
            owed: text(open.owed),
            coming: text(open.coming),
            installments: by_date(installments),
        },
        closed: bills.closed.map(|c| ClosedBillView {
            due: c.dates.due,
            owed: text(c.owed),
        }),
        later: bills
            .later
            .iter()
            .map(|l| LaterBillView {
                due: l.dates.due,
                installments: text(l.installments),
                items: by_date(l.items.iter().map(upcoming).collect()),
            })
            .collect(),
    }
}

impl<C: Clock> App<C> {
    /// Os cartões, por nome.
    pub fn cards(&self) -> Result<Vec<CardView>, AppError> {
        let mut cards = self
            .ingestion
            .all_cards()
            .map_err(|_| AppError::StorageUnavailable)?;
        cards.sort_by_cached_key(|c| (c.name().to_lowercase(), c.card_id().clone()));
        cards
            .iter()
            .map(|card| {
                Ok(CardView {
                    id: card.card_id().as_str().to_owned(),
                    name: card.name().to_owned(),
                    owed: text(card.open_bill()),
                    days: card.billing_cycle().map(|c| (c.closing_day(), c.due_day())),
                    bills: self.card_bills(card)?,
                    schedule: installment_schedule(&*self.ingestion, card, self.clock.today())
                        .map_err(|_| AppError::StorageUnavailable)?
                        .map(schedule_view)
                        .transpose()?,
                })
            })
            .collect()
    }

    /// As faturas do cartão agora. `None` sem as datas.
    pub(crate) fn split_bills(&self, card: &Card) -> Result<Option<CardBills>, AppError> {
        let today = self.clock.today();
        let transactions = card_transactions(&*self.ingestion, card, today)
            .map_err(|_| AppError::StorageUnavailable)?;
        card.bills(&transactions, today)
            .map_err(|_| AppError::StorageUnavailable)
    }

    fn card_bills(&self, card: &Card) -> Result<Option<CardBillsView>, AppError> {
        let already = charged_installments(&*self.ingestion, card, self.clock.today())
            .map_err(|_| AppError::StorageUnavailable)?;
        let bills = self.split_bills(card)?;
        Ok(bills.map(|b| bills_view(&b, &already)))
    }

    /// Publica as faturas que mudaram, para o limite (BC8).
    pub(crate) fn update_card_bills(&self) -> Result<(), AppError> {
        update_card_bills(&*self.ingestion, self.clock.today(), self.clock.now())
            .map_err(|_| AppError::StorageUnavailable)
    }

    /// SetBillingCycle: o dia em que a fatura fecha e o dia em que vence.
    pub fn set_billing_cycle(
        &self,
        card_id: &str,
        closing_day: u8,
        due_day: u8,
    ) -> Result<(), AppError> {
        let id = CardId::new(card_id).map_err(|_| AppError::UnknownCard)?;
        let cycle =
            BillingCycle::new(closing_day, due_day).map_err(|_| AppError::InvalidBillingCycle)?;
        for _ in 0..MAX_ATTEMPTS {
            let mut card = self
                .ingestion
                .card_by_id(&id)
                .map_err(|_| AppError::StorageUnavailable)?
                .ok_or(AppError::UnknownCard)?;
            card.set_billing_cycle(cycle);
            match CardRepository::save(&*self.ingestion, &mut card) {
                Ok(()) => return self.update_card_bills(),
                Err(RepositoryError::Conflict) => {}
                Err(_) => return Err(AppError::StorageUnavailable),
            }
        }
        Err(AppError::StorageUnavailable)
    }
}

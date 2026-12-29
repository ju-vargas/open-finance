//! O teto da fatura de cada cartão (BC15, BC16).

use daily_limit::{
    BillCeiling, BillCeilingError, CardId, CeilingStatus, Money, RepositoryError, YearMonth,
};
use ingestion::{Card, OpenBill};
use rust_decimal::Decimal;
use time::Date;

use crate::app::{App, AppError, unavailable};
use crate::clock::Clock;
use crate::months::CURRENCY;
use crate::reactions::MAX_ATTEMPTS;

/// Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct BillCeilingView {
    pub card_id: String,
    pub card_name: String,
    pub closing: Date,
    pub amount: String,
    /// O teto que o app calculou ao abrir: o máximo que o usuário pode pôr.
    pub automatic: String,
    pub purchases: String,
    /// Parcelas que ainda entram nesta fatura.
    pub coming: String,
    /// Compras e parcelas juntas.
    pub committed: String,
    /// Quanto ainda cabe; negativo se passou.
    pub left: String,
    pub left_per_day: String,
    pub days_left: u32,
    /// Quanto a fatura teria até hoje no ritmo do teto.
    pub expected: String,
    pub status: CeilingStatus,
}

fn text(money: Money) -> String {
    format!("{:.2}", money.amount())
}

fn money(value: &ingestion::Money) -> Result<Money, AppError> {
    Money::new(value.amount(), value.currency().as_str()).map_err(unavailable)
}

impl<C: Clock> App<C> {
    /// O teto da fatura aberta de cada cartão com datas, por nome do cartão.
    /// Abre o que falta e atualiza o que já foi comprado.
    pub fn bill_ceilings(&self) -> Result<Vec<BillCeilingView>, AppError> {
        self.dispatch();
        let today = self.clock.today();
        let mut cards = self.ingestion.all_cards().map_err(unavailable)?;
        cards.sort_by_cached_key(|c| (c.name().to_lowercase(), c.card_id().clone()));
        let mut views = Vec::new();
        for card in &cards {
            let Some(bill) = self.open_bill(card)? else {
                continue;
            };
            let ceiling = self.current_ceiling(card, &bill, None)?;
            views.push(BillCeilingView {
                card_id: card.card_id().as_str().to_owned(),
                card_name: card.name().to_owned(),
                closing: ceiling.closing(),
                amount: text(ceiling.amount()),
                automatic: text(ceiling.automatic()),
                purchases: text(money(&bill.purchases)?),
                coming: text(money(&bill.coming)?),
                committed: text(ceiling.committed()),
                left: text(ceiling.left().map_err(unavailable)?),
                left_per_day: text(ceiling.left_per_day(today).map_err(unavailable)?),
                days_left: ceiling.days_left(today),
                expected: text(ceiling.expected_by(today).map_err(unavailable)?),
                status: ceiling.status(today).map_err(unavailable)?,
            });
        }
        Ok(views)
    }

    /// SetBillCeiling: baixa o teto da fatura aberta, ou volta até o
    /// automático.
    pub fn set_bill_ceiling(&self, card_id: &str, amount: Decimal) -> Result<(), AppError> {
        self.dispatch();
        let id = ingestion::CardId::new(card_id).map_err(|_| AppError::UnknownCard)?;
        let card = self
            .ingestion
            .card_by_id(&id)
            .map_err(unavailable)?
            .ok_or(AppError::UnknownCard)?;
        let bill = self.open_bill(&card)?.ok_or(AppError::UnknownCard)?;
        let amount = Money::new(amount, CURRENCY).map_err(|_| AppError::InvalidBillCeiling)?;
        self.current_ceiling(&card, &bill, Some(amount)).map(|_| ())
    }

    /// O menor entre o que o limite deixa gastar e o que cabe no orçamento da
    /// fatura (OC4).
    fn within_budget(&self, spendable: Money, bill: &OpenBill) -> Result<Money, AppError> {
        let Some(budget) = self.budget_state()? else {
            return Ok(spendable);
        };
        let room = budget.room(YearMonth::of(bill.dates.due))?;
        if room.amount() >= spendable.amount() {
            return Ok(spendable);
        }
        room.max(Money::zero(room.currency())).map_err(unavailable)
    }

    fn open_bill(&self, card: &Card) -> Result<Option<OpenBill>, AppError> {
        Ok(self.split_bills(card)?.map(|b| b.open))
    }

    fn current_ceiling(
        &self,
        card: &Card,
        bill: &OpenBill,
        new_amount: Option<Money>,
    ) -> Result<BillCeiling, AppError> {
        let card_id = CardId::new(card.card_id().as_str()).map_err(unavailable)?;
        // Um estorno entre as parcelas pode deixar a soma negativa.
        let zero =
            Money::new(Decimal::ZERO, bill.purchases.currency().as_str()).map_err(unavailable)?;
        let committed = money(&bill.purchases)?
            .checked_add(money(&bill.coming)?)
            .and_then(|m| m.max(zero))
            .map_err(unavailable)?;
        let now = self.clock.now();
        for _ in 0..MAX_ATTEMPTS {
            let stored = self
                .bill_ceilings
                .by_bill(&card_id, bill.dates.closing)
                .map_err(unavailable)?;
            let is_new = stored.is_none();
            let mut ceiling = match stored {
                Some(c) => c,
                None => {
                    let spendable = self
                        .current()?
                        .spendable_before(bill.dates.closing, now)
                        .map_err(unavailable)?;
                    let spendable = self.within_budget(spendable, bill)?;
                    BillCeiling::open(
                        card_id.clone(),
                        bill.dates.closing,
                        self.clock.today(),
                        committed,
                        spendable,
                        now,
                    )
                    .map_err(unavailable)?
                }
            };
            let before = ceiling.snapshot();
            ceiling
                .update_committed(committed, now)
                .map_err(unavailable)?;
            if let Some(amount) = new_amount {
                ceiling.set_amount(amount, now).map_err(|e| match e {
                    BillCeilingError::AboveAutomatic => AppError::CeilingAboveAutomatic,
                    _ => AppError::InvalidBillCeiling,
                })?;
            }
            let written = if is_new {
                self.bill_ceilings.add(&mut ceiling)
            } else if ceiling.snapshot() == before {
                Ok(())
            } else {
                self.bill_ceilings.save(&mut ceiling)
            };
            match written {
                Ok(()) => return Ok(ceiling),
                Err(RepositoryError::Conflict | RepositoryError::AlreadyExists) => {}
                Err(e) => return Err(unavailable(e)),
            }
        }
        Err(AppError::StorageUnavailable)
    }
}

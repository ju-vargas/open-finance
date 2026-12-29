//! Aggregate **BillCeiling**: até quanto comprar numa fatura do cartão
//! (BC15). Só avisa: nunca muda o limite do dia nem recusa uma compra.

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use crate::CardId;
use crate::money::{Money, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillCeilingError {
    CurrencyMismatch,
    Overflow,
    NegativeAmount,
    /// O usuário pode baixar o teto, mas não passar do automático.
    AboveAutomatic,
    /// A fatura já fechou.
    BillClosed,
}

impl From<MoneyError> for BillCeilingError {
    fn from(e: MoneyError) -> Self {
        match e {
            MoneyError::Overflow => Self::Overflow,
            MoneyError::CurrencyMismatch | MoneyError::InvalidCurrency => Self::CurrencyMismatch,
        }
    }
}

type Result<T> = std::result::Result<T, BillCeilingError>;

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BillCeilingEvent {
    BillCeilingSet {
        card_id: CardId,
        closing: Date,
        occurred_on: OffsetDateTime,
        amount: Money,
    },
    BillCeilingExceeded {
        card_id: CardId,
        closing: Date,
        occurred_on: OffsetDateTime,
        amount: Money,
        committed: Money,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CeilingStatus {
    Within,
    /// Gastou mais do que o teto permitia até hoje, mas ainda não passou dele.
    AheadOfPace,
    Exceeded,
}

/// O estado de um BillCeiling, só dados (P1).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillCeilingSnapshot {
    pub card_id: CardId,
    pub closing: Date,
    pub opened_on: Date,
    pub automatic: Money,
    pub amount: Money,
    pub starting: Money,
    pub committed: Money,
}

/// Um por cartão e fechamento.
#[derive(Debug, Clone)]
pub struct BillCeiling {
    card_id: CardId,
    closing: Date,
    opened_on: Date,
    automatic: Money,
    amount: Money,
    /// As compras e as parcelas que já estavam na fatura ao abrir o teto.
    starting: Money,
    /// As compras da fatura e as parcelas que ainda entram nela.
    committed: Money,
    version: u64,
    events: Vec<BillCeilingEvent>,
}

fn not_negative(amount: Money) -> Result<Money> {
    if amount.is_negative() {
        return Err(BillCeilingError::NegativeAmount);
    }
    Ok(amount)
}

fn days_between(from: Date, to: Date) -> u32 {
    u32::try_from(to.to_julian_day().saturating_sub(from.to_julian_day())).unwrap_or(0)
}

impl BillCeiling {
    /// O teto automático: o que já está na fatura mais `spendable`, o menor
    /// entre o que o limite do dia deixa gastar até ela fechar e o que cabe no
    /// `CardBudget` (OC4).
    pub fn open(
        card_id: CardId,
        closing: Date,
        today: Date,
        committed: Money,
        spendable: Money,
        now: OffsetDateTime,
    ) -> Result<Self> {
        if today >= closing {
            return Err(BillCeilingError::BillClosed);
        }
        let automatic = not_negative(committed)?.checked_add(not_negative(spendable)?)?;
        let mut ceiling = Self {
            card_id,
            closing,
            opened_on: today,
            automatic,
            amount: automatic,
            starting: committed,
            committed,
            version: 0,
            events: Vec::new(),
        };
        ceiling.emit_set(now);
        Ok(ceiling)
    }

    pub fn snapshot(&self) -> BillCeilingSnapshot {
        BillCeilingSnapshot {
            card_id: self.card_id.clone(),
            closing: self.closing,
            opened_on: self.opened_on,
            automatic: self.automatic,
            amount: self.amount,
            starting: self.starting,
            committed: self.committed,
        }
    }

    pub fn restore(s: BillCeilingSnapshot) -> Result<Self> {
        if s.opened_on >= s.closing {
            return Err(BillCeilingError::BillClosed);
        }
        for amount in [s.amount, s.starting, s.committed] {
            not_negative(amount)?;
            // A mesma moeda em tudo.
            s.automatic.checked_sub(amount)?;
        }
        if s.amount.amount() > s.automatic.amount() {
            return Err(BillCeilingError::AboveAutomatic);
        }
        Ok(Self {
            card_id: s.card_id,
            closing: s.closing,
            opened_on: s.opened_on,
            automatic: s.automatic,
            amount: s.amount,
            starting: s.starting,
            committed: s.committed,
            version: 0,
            events: Vec::new(),
        })
    }

    pub fn card_id(&self) -> &CardId {
        &self.card_id
    }

    pub fn closing(&self) -> Date {
        self.closing
    }

    pub fn automatic(&self) -> Money {
        self.automatic
    }

    pub fn amount(&self) -> Money {
        self.amount
    }

    pub fn committed(&self) -> Money {
        self.committed
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<BillCeilingEvent> {
        std::mem::take(&mut self.events)
    }

    /// As compras da fatura mudaram. O teto não muda.
    pub fn update_committed(&mut self, committed: Money, now: OffsetDateTime) -> Result<()> {
        not_negative(committed)?.checked_sub(self.amount)?;
        let was_exceeded = self.is_exceeded();
        self.committed = committed;
        self.emit_if_exceeded(was_exceeded, now);
        Ok(())
    }

    /// SetBillCeiling: de zero até o automático.
    pub fn set_amount(&mut self, amount: Money, now: OffsetDateTime) -> Result<()> {
        not_negative(amount)?.checked_sub(self.automatic)?;
        if amount.amount() > self.automatic.amount() {
            return Err(BillCeilingError::AboveAutomatic);
        }
        if amount == self.amount {
            return Ok(());
        }
        let was_exceeded = self.is_exceeded();
        self.amount = amount;
        self.emit_set(now);
        self.emit_if_exceeded(was_exceeded, now);
        Ok(())
    }

    /// Quanto ainda cabe. Negativo se passou do teto.
    pub fn left(&self) -> Result<Money> {
        Ok(self.amount.checked_sub(self.committed)?)
    }

    /// Os dias de compra que faltam, com hoje: o do fechamento já é da
    /// fatura seguinte (BC3).
    pub fn days_left(&self, today: Date) -> u32 {
        days_between(today, self.closing)
    }

    /// O que ainda cabe, dividido pelos dias que faltam.
    pub fn left_per_day(&self, today: Date) -> Result<Money> {
        let left = self.left()?.max(Money::zero(self.amount.currency()))?;
        Ok(left.div_floor_cents(Decimal::from(self.days_left(today).max(1)))?)
    }

    /// Quanto a fatura teria hoje, gastando por igual em cada dia. O que já
    /// estava nela ao abrir o teto não conta contra o ritmo.
    pub fn expected_by(&self, today: Date) -> Result<Money> {
        let zero = Money::zero(self.amount.currency());
        let room = self.amount.checked_sub(self.starting)?.max(zero)?;
        let total = days_between(self.opened_on, self.closing).max(1);
        let elapsed = days_between(self.opened_on, today)
            .saturating_add(1)
            .min(total);
        let spent = room
            .checked_mul(Decimal::from(elapsed))?
            .div_floor_cents(Decimal::from(total))?;
        Ok(self.starting.checked_add(spent)?)
    }

    pub fn status(&self, today: Date) -> Result<CeilingStatus> {
        Ok(if self.is_exceeded() {
            CeilingStatus::Exceeded
        } else if self.committed.amount() > self.expected_by(today)?.amount() {
            CeilingStatus::AheadOfPace
        } else {
            CeilingStatus::Within
        })
    }

    fn is_exceeded(&self) -> bool {
        self.committed.amount() > self.amount.amount()
    }

    fn emit_set(&mut self, now: OffsetDateTime) {
        self.events.push(BillCeilingEvent::BillCeilingSet {
            card_id: self.card_id.clone(),
            closing: self.closing,
            occurred_on: now,
            amount: self.amount,
        });
    }

    fn emit_if_exceeded(&mut self, was_exceeded: bool, now: OffsetDateTime) {
        if !was_exceeded && self.is_exceeded() {
            self.events.push(BillCeilingEvent::BillCeilingExceeded {
                card_id: self.card_id.clone(),
                closing: self.closing,
                occurred_on: now,
                amount: self.amount,
                committed: self.committed,
            });
        }
    }
}

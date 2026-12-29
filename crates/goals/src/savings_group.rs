//! Aggregate SavingsGroup: o dinheiro que o banco informa sob um nome de
//! investimento e como ele se divide entre as caixinhas (CX7).

use std::collections::BTreeMap;

use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use sha2::{Digest, Sha256};
use time::{Date, OffsetDateTime};

use crate::{Currency, GoalsError, GoalsEvent, Money, SavingsBoxId, SavingsGroupId};

type Result<T> = std::result::Result<T, GoalsError>;

const CURRENCY: &str = "BRL";
const MAX_POSITION_ID_LEN: usize = 128;
/// Cabe no id do movimento, `grupo:<id>:<número>`, com os 128 de um id.
const MAX_GROUP_ID_LEN: usize = 100;
/// Nome longo: o começo, `~` e a impressão digital, nos 100 do id (LN1).
const LONG_NAME_START: usize = 83;
const DIGEST_HEX_LEN: usize = 16;

/// Uma aplicação como o banco a informa hoje (conformista com Ingestion).
#[derive(Debug, Clone, Copy)]
pub struct PositionReading<'a> {
    pub position_id: &'a str,
    pub asset_name: &'a str,
    pub value: Money,
    pub applied: Money,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holding {
    pub value: Money,
    pub applied: Money,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMovementKind {
    Application,
    Withdrawal,
}

/// Uma aplicação ou um resgate que o banco mostrou sem dizer a caixinha.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMovement {
    pub number: u64,
    pub kind: GroupMovementKind,
    /// Sempre positivo.
    pub amount: Money,
    /// O dia da sincronização: o Open Finance não informa o da aplicação.
    pub date: Date,
}

/// Quem fica com um movimento: uma caixinha ou o "fora das caixinhas".
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holder {
    Box(SavingsBoxId),
    Outside,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedMovement {
    pub movement: GroupMovement,
    pub holder: Holder,
}

/// A parte da caixinha depois da atribuição, no mesmo evento do movimento:
/// a caixinha liga, conta o movimento e fica com a parte de uma vez (CX8).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignedShare {
    pub version: u64,
    pub share: BoxShare,
}

/// A parte de uma caixinha no total do grupo.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxShare {
    pub savings_box_id: SavingsBoxId,
    pub amount: Money,
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavingsGroupSnapshot {
    pub id: SavingsGroupId,
    pub positions: BTreeMap<String, Holding>,
    pub shares: BTreeMap<SavingsBoxId, Money>,
    /// Pode ficar negativo só quando uma perda passa do que as caixinhas têm.
    pub outside: Money,
    pub pending: Vec<GroupMovement>,
    pub assigned: Vec<AssignedMovement>,
    pub next_number: u64,
    pub shares_version: u64,
    /// Desligado do banco (UG1); só gravado quando verdadeiro (UG4).
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub removed: bool,
}

#[cfg(feature = "serde")]
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone)]
pub struct SavingsGroup {
    id: SavingsGroupId,
    positions: BTreeMap<String, Holding>,
    shares: BTreeMap<SavingsBoxId, Money>,
    outside: Money,
    pending: Vec<GroupMovement>,
    assigned: Vec<AssignedMovement>,
    next_number: u64,
    shares_version: u64,
    removed: bool,
    version: u64,
    events: Vec<GoalsEvent>,
}

fn normalized(asset_name: &str) -> String {
    asset_name.trim().to_uppercase()
}

fn brl() -> Result<Currency> {
    Ok(Currency::parse(CURRENCY)?)
}

fn cents(amount: Decimal) -> Decimal {
    amount.round_dp_with_strategy(2, RoundingStrategy::ToZero)
}

impl SavingsGroup {
    /// O id do grupo de um nome de investimento: o nome normalizado, ou,
    /// se ele não cabe, o começo mais a impressão digital do nome (LN1).
    pub fn id_for(asset_name: &str) -> Result<SavingsGroupId> {
        let name = normalized(asset_name);
        let id = if name.chars().count() > MAX_GROUP_ID_LEN {
            let start: String = name.chars().take(LONG_NAME_START).collect();
            let digest: String = Sha256::digest(name.as_bytes())
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<String>()
                .chars()
                .take(DIGEST_HEX_LEN)
                .collect();
            format!("{start}~{digest}")
        } else {
            name
        };
        SavingsGroupId::new(&id).map_err(|_| GoalsError::InvalidText)
    }

    /// CreateSavingsGroup: as aplicações de hoje e quanto cada caixinha tem.
    /// O resto fica "fora das caixinhas".
    pub fn create(
        id: SavingsGroupId,
        positions: &[PositionReading<'_>],
        splits: &[(SavingsBoxId, Money)],
        now: OffsetDateTime,
    ) -> Result<Self> {
        let mut g = Self {
            id,
            positions: BTreeMap::new(),
            shares: BTreeMap::new(),
            outside: Money::zero(brl()?),
            pending: Vec::new(),
            assigned: Vec::new(),
            next_number: 1,
            shares_version: 0,
            removed: false,
            version: 0,
            events: Vec::new(),
        };
        g.fill(positions, splits, now)?;
        Ok(g)
    }

    /// Liga de novo um grupo desligado (UG3), como uma criação, mantendo o
    /// número do próximo movimento e a versão das partes.
    pub fn relink(
        &mut self,
        positions: &[PositionReading<'_>],
        splits: &[(SavingsBoxId, Money)],
        now: OffsetDateTime,
    ) -> Result<()> {
        if !self.removed {
            return Err(GoalsError::GroupNotRemoved);
        }
        let mut next = self.clone();
        next.removed = false;
        next.fill(positions, splits, now)?;
        *self = next;
        Ok(())
    }

    /// As aplicações de hoje e a divisão informada, num grupo vazio.
    fn fill(
        &mut self,
        positions: &[PositionReading<'_>],
        splits: &[(SavingsBoxId, Money)],
        now: OffsetDateTime,
    ) -> Result<()> {
        let zero = Money::zero(brl()?);
        for reading in positions {
            self.check_reading(reading)?;
            if self.belongs(reading) && reading.value.is_positive() {
                self.positions.insert(
                    reading.position_id.to_owned(),
                    Holding {
                        value: reading.value,
                        applied: reading.applied,
                    },
                );
            }
        }
        let total = self.total();
        let mut split_sum = zero;
        for (box_id, amount) in splits {
            self.ensure_currency(*amount)?;
            if amount.is_negative() {
                return Err(GoalsError::NegativeAmount);
            }
            if self.shares.insert(box_id.clone(), *amount).is_some() {
                return Err(GoalsError::RepeatedBox);
            }
            split_sum = split_sum.checked_add(*amount)?;
        }
        if split_sum.amount() > total.amount() {
            return Err(GoalsError::SharesAboveTotal);
        }
        self.outside = total.checked_sub(split_sum)?;
        self.events.push(GoalsEvent::SavingsGroupCreated {
            savings_group_id: self.id.clone(),
            occurred_on: now,
        });
        self.publish_shares(now)
    }

    /// RemoveSavingsGroup (UG1): o grupo fica vazio e desligado; as caixinhas
    /// que tinham parte se soltam pela reação (UG2). De novo, nada muda.
    pub fn remove(&mut self, now: OffsetDateTime) -> Result<()> {
        if self.removed {
            return Ok(());
        }
        let savings_box_ids = self.shares.keys().cloned().collect();
        self.positions.clear();
        self.shares.clear();
        self.outside = Money::zero(brl()?);
        self.pending.clear();
        self.assigned.clear();
        self.removed = true;
        self.events.push(GoalsEvent::SavingsGroupRemoved {
            savings_group_id: self.id.clone(),
            occurred_on: now,
            savings_box_ids,
        });
        Ok(())
    }

    pub fn is_removed(&self) -> bool {
        self.removed
    }

    /// Reação a InvestmentPositionUpdated (CX7). A mesma leitura duas vezes
    /// não muda nada; aplicação de outro nome é ignorada.
    pub fn observe(
        &mut self,
        reading: &PositionReading<'_>,
        today: Date,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_reading(reading)?;
        if self.removed || !self.belongs(reading) {
            return Ok(());
        }
        let zero = Money::zero(brl()?);
        let known = self.positions.get(reading.position_id).copied();
        let (old, new) = match (known, reading.value.is_positive()) {
            (None, false) => return Ok(()),
            (None, true) => (
                Holding {
                    value: zero,
                    applied: zero,
                },
                Some(Holding {
                    value: reading.value,
                    applied: reading.applied,
                }),
            ),
            // CX1 zera o saldo e mantém o aplicado: a aplicação acabou.
            (Some(old), false) => (old, None),
            (Some(old), true) => (
                old,
                Some(Holding {
                    value: reading.value,
                    applied: reading.applied,
                }),
            ),
        };
        if new == known {
            return Ok(());
        }
        // A aplicação que acaba leva o saldo inteiro, com o rendimento.
        let (applied_change, yield_amount) = match new {
            None => (old.value.negated(), zero),
            Some(h) => {
                let applied_change = h.applied.checked_sub(old.applied)?;
                let value_change = h.value.checked_sub(old.value)?;
                (applied_change, value_change.checked_sub(applied_change)?)
            }
        };

        let mut next = self.clone();
        match new {
            Some(h) => next.positions.insert(reading.position_id.to_owned(), h),
            None => next.positions.remove(reading.position_id),
        };
        if !applied_change.amount().is_zero() {
            let kind = if applied_change.is_positive() {
                GroupMovementKind::Application
            } else {
                GroupMovementKind::Withdrawal
            };
            let movement = GroupMovement {
                number: next.next_number,
                kind,
                amount: applied_change.abs(),
                date: today,
            };
            next.next_number = next
                .next_number
                .checked_add(1)
                .ok_or(GoalsError::Overflow)?;
            next.pending.push(movement.clone());
            next.events.push(GoalsEvent::GroupMovementDetected {
                savings_group_id: next.id.clone(),
                occurred_on: now,
                movement,
            });
        }
        let before = next.shares.clone();
        next.distribute(yield_amount)?;
        if next.shares != before {
            next.publish_shares(now)?;
        }
        *self = next;
        Ok(())
    }

    /// AssignGroupMovement: a caixinha ou o "fora" fica com o movimento.
    /// Atribuir de novo à mesma parte não faz nada.
    pub fn assign(&mut self, number: u64, holder: Holder, now: OffsetDateTime) -> Result<()> {
        if self.removed {
            return Err(GoalsError::GroupRemoved);
        }
        if let Some(done) = self.assigned.iter().find(|a| a.movement.number == number) {
            return if done.holder == holder {
                Ok(())
            } else {
                Err(GoalsError::AlreadyAssigned)
            };
        }
        let index = self
            .pending
            .iter()
            .position(|m| m.number == number)
            .ok_or(GoalsError::NotPending)?;
        let mut next = self.clone();
        let movement = next.pending.remove(index);
        let current = next.holding_of(&holder)?;
        let after = match movement.kind {
            GroupMovementKind::Application => current.checked_add(movement.amount)?,
            GroupMovementKind::Withdrawal => {
                if current.amount() < movement.amount.amount() {
                    return Err(GoalsError::ShareTooSmall);
                }
                current.checked_sub(movement.amount)?
            }
        };
        next.set_holding(&holder, after);
        next.assigned.push(AssignedMovement {
            movement: movement.clone(),
            holder: holder.clone(),
        });
        let assigned = match &holder {
            Holder::Box(id) => Some(AssignedShare {
                version: next.bump_shares_version()?,
                share: BoxShare {
                    savings_box_id: id.clone(),
                    amount: after,
                },
            }),
            Holder::Outside => None,
        };
        next.events.push(GoalsEvent::GroupMovementAssigned {
            savings_group_id: next.id.clone(),
            occurred_on: now,
            movement,
            holder,
            assigned,
        });
        *self = next;
        Ok(())
    }

    /// MoveGroupShare (MV1): o valor muda de dono entre o "fora" e uma
    /// caixinha, sem mudar o total. No máximo o que a origem tem.
    pub fn move_share(
        &mut self,
        from: &Holder,
        to: &Holder,
        amount: Money,
        now: OffsetDateTime,
    ) -> Result<()> {
        if self.removed {
            return Err(GoalsError::GroupRemoved);
        }
        let box_id = match (from, to) {
            (Holder::Outside, Holder::Box(id)) | (Holder::Box(id), Holder::Outside) => id.clone(),
            _ => return Err(GoalsError::InvalidMove),
        };
        self.ensure_currency(amount)?;
        if !amount.is_positive() {
            return Err(GoalsError::NonPositiveAmount);
        }
        let source = self.holding_of(from)?;
        if source.amount() < amount.amount() {
            return Err(GoalsError::ShareTooSmall);
        }
        let mut next = self.clone();
        next.set_holding(from, source.checked_sub(amount)?);
        let target = next.holding_of(to)?;
        next.set_holding(to, target.checked_add(amount)?);
        let share = next.holding_of(&Holder::Box(box_id.clone()))?;
        let version = next.bump_shares_version()?;
        next.events.push(GoalsEvent::GroupShareMoved {
            savings_group_id: next.id.clone(),
            occurred_on: now,
            from: from.clone(),
            to: to.clone(),
            amount,
            assigned: AssignedShare {
                version,
                share: BoxShare {
                    savings_box_id: box_id,
                    amount: share,
                },
            },
        });
        *self = next;
        Ok(())
    }

    /// SplitGroupMovement (CX11): o movimento sem caixinha vira partes sem
    /// caixinha, com números novos, o mesmo tipo e a mesma data. As partes
    /// somam o valor do movimento, são pelo menos duas e são positivas.
    pub fn split(
        &mut self,
        number: u64,
        amounts: &[Money],
        now: OffsetDateTime,
    ) -> Result<Vec<u64>> {
        if self.removed {
            return Err(GoalsError::GroupRemoved);
        }
        let index = self
            .pending
            .iter()
            .position(|m| m.number == number)
            .ok_or(GoalsError::NotPending)?;
        if amounts.len() < 2 {
            return Err(GoalsError::InvalidSplit);
        }
        let mut next = self.clone();
        let original = next.pending.remove(index);
        let mut sum = Money::zero(original.amount.currency());
        let mut parts = Vec::with_capacity(amounts.len());
        for amount in amounts {
            next.ensure_currency(*amount)?;
            if !amount.is_positive() {
                return Err(GoalsError::InvalidSplit);
            }
            sum = sum.checked_add(*amount)?;
            parts.push(GroupMovement {
                number: next.next_number,
                kind: original.kind,
                amount: *amount,
                date: original.date,
            });
            next.next_number = next
                .next_number
                .checked_add(1)
                .ok_or(GoalsError::Overflow)?;
        }
        if sum != original.amount {
            return Err(GoalsError::InvalidSplit);
        }
        let numbers = parts.iter().map(|m| m.number).collect();
        next.pending.extend(parts.iter().cloned());
        next.events.push(GoalsEvent::GroupMovementSplit {
            savings_group_id: next.id.clone(),
            occurred_on: now,
            number,
            parts,
        });
        *self = next;
        Ok(numbers)
    }

    /// Devolução: a caixinha recusou o movimento, que volta a ficar sem
    /// caixinha. Devolver de novo não faz nada. O que a parte não tiver mais
    /// para devolver sai do "fora".
    pub fn return_movement(&mut self, number: u64, now: OffsetDateTime) -> Result<()> {
        let Some(index) = self
            .assigned
            .iter()
            .position(|a| a.movement.number == number)
        else {
            return Ok(());
        };
        let mut next = self.clone();
        let AssignedMovement { movement, holder } = next.assigned.remove(index);
        // A caixinha que já saiu do grupo não volta: o valor fica com o "fora".
        let holder = match holder {
            Holder::Box(id) if !next.shares.contains_key(&id) => Holder::Outside,
            other => other,
        };
        let current = next.holding_of(&holder)?;
        match movement.kind {
            GroupMovementKind::Application => {
                let from_holder = if current.amount() < movement.amount.amount() {
                    current.max(Money::zero(brl()?))?
                } else {
                    movement.amount
                };
                next.set_holding(&holder, current.checked_sub(from_holder)?);
                let rest = movement.amount.checked_sub(from_holder)?;
                next.outside = next.outside.checked_sub(rest)?;
            }
            GroupMovementKind::Withdrawal => {
                next.set_holding(&holder, current.checked_add(movement.amount)?);
            }
        }
        next.pending.push(movement);
        next.pending.sort_by_key(|m| m.number);
        next.events.push(GoalsEvent::GroupMovementReturned {
            savings_group_id: next.id.clone(),
            occurred_on: now,
            number,
        });
        if matches!(holder, Holder::Box(_)) {
            next.publish_shares(now)?;
        }
        *self = next;
        Ok(())
    }

    /// Devolução: a caixinha foi encerrada ou recusou a parte; a parte dela
    /// vai para o "fora".
    pub fn release_box(
        &mut self,
        savings_box_id: &SavingsBoxId,
        now: OffsetDateTime,
    ) -> Result<()> {
        let Some(amount) = self.shares.get(savings_box_id).copied() else {
            return Ok(());
        };
        let mut next = self.clone();
        next.shares.remove(savings_box_id);
        next.outside = next.outside.checked_add(amount)?;
        next.publish_shares(now)?;
        *self = next;
        Ok(())
    }

    pub fn snapshot(&self) -> SavingsGroupSnapshot {
        SavingsGroupSnapshot {
            id: self.id.clone(),
            positions: self.positions.clone(),
            shares: self.shares.clone(),
            outside: self.outside,
            pending: self.pending.clone(),
            assigned: self.assigned.clone(),
            next_number: self.next_number,
            shares_version: self.shares_version,
            removed: self.removed,
        }
    }

    /// Reconstrói validando tudo de novo, sem levantar evento (P6).
    pub fn restore(s: SavingsGroupSnapshot) -> Result<Self> {
        let g = Self {
            id: s.id,
            positions: s.positions,
            shares: s.shares,
            outside: s.outside,
            pending: s.pending,
            assigned: s.assigned,
            next_number: s.next_number,
            shares_version: s.shares_version,
            removed: s.removed,
            version: 0,
            events: Vec::new(),
        };
        g.check_state().map_err(|_| GoalsError::InvalidSnapshot)?;
        Ok(g)
    }

    fn check_state(&self) -> Result<()> {
        if Self::id_for(self.id.as_str())? != self.id {
            return Err(GoalsError::InvalidSnapshot);
        }
        let empty = self.positions.is_empty()
            && self.shares.is_empty()
            && self.outside.amount().is_zero()
            && self.pending.is_empty()
            && self.assigned.is_empty();
        if self.removed && !empty {
            return Err(GoalsError::InvalidSnapshot);
        }
        for (id, h) in &self.positions {
            Self::check_position_id(id)?;
            self.ensure_currency(h.value)?;
            self.ensure_currency(h.applied)?;
            if !h.value.is_positive() || h.applied.is_negative() {
                return Err(GoalsError::InvalidSnapshot);
            }
        }
        for amount in self.shares.values() {
            self.ensure_currency(*amount)?;
            if amount.is_negative() {
                return Err(GoalsError::InvalidSnapshot);
            }
        }
        self.ensure_currency(self.outside)?;
        let mut numbers = std::collections::BTreeSet::new();
        let movements = self
            .pending
            .iter()
            .chain(self.assigned.iter().map(|a| &a.movement));
        for m in movements {
            self.ensure_currency(m.amount)?;
            let fresh = numbers.insert(m.number);
            if !fresh || !m.amount.is_positive() || m.number >= self.next_number {
                return Err(GoalsError::InvalidSnapshot);
            }
        }
        let parts = self
            .shares
            .values()
            .try_fold(self.outside, |acc, a| acc.checked_add(*a))?;
        let with_pending = self.pending.iter().try_fold(parts, |acc, m| match m.kind {
            GroupMovementKind::Application => acc.checked_add(m.amount),
            GroupMovementKind::Withdrawal => acc.checked_sub(m.amount),
        })?;
        if with_pending != self.total() {
            return Err(GoalsError::InvalidSnapshot);
        }
        Ok(())
    }

    pub fn id(&self) -> &SavingsGroupId {
        &self.id
    }

    /// O total que o banco informa: a soma dos saldos das aplicações.
    pub fn total(&self) -> Money {
        let zero = Money::zero(self.outside.currency());
        self.positions
            .values()
            .try_fold(zero, |acc, h| acc.checked_add(h.value))
            .unwrap_or(zero)
    }

    pub fn outside(&self) -> Money {
        self.outside
    }

    /// Em ordem de id da caixinha.
    pub fn shares(&self) -> Vec<BoxShare> {
        self.shares
            .iter()
            .map(|(id, amount)| BoxShare {
                savings_box_id: id.clone(),
                amount: *amount,
            })
            .collect()
    }

    pub fn pending(&self) -> &[GroupMovement] {
        &self.pending
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn take_events(&mut self) -> Vec<GoalsEvent> {
        std::mem::take(&mut self.events)
    }

    fn belongs(&self, reading: &PositionReading<'_>) -> bool {
        Self::id_for(reading.asset_name).is_ok_and(|id| id == self.id)
    }

    fn check_position_id(id: &str) -> Result<()> {
        let ok = !id.trim().is_empty()
            && id.chars().count() <= MAX_POSITION_ID_LEN
            && !id.chars().any(char::is_control);
        if ok {
            Ok(())
        } else {
            Err(GoalsError::InvalidText)
        }
    }

    fn check_reading(&self, reading: &PositionReading<'_>) -> Result<()> {
        Self::check_position_id(reading.position_id)?;
        self.ensure_currency(reading.value)?;
        self.ensure_currency(reading.applied)?;
        if reading.value.is_negative() || reading.applied.is_negative() {
            return Err(GoalsError::NegativeAmount);
        }
        Ok(())
    }

    fn ensure_currency(&self, amount: Money) -> Result<()> {
        if amount.currency().as_str() == CURRENCY {
            Ok(())
        } else {
            Err(GoalsError::CurrencyMismatch)
        }
    }

    fn holding_of(&self, holder: &Holder) -> Result<Money> {
        Ok(match holder {
            Holder::Box(id) => self.shares.get(id).copied().unwrap_or(Money::zero(brl()?)),
            Holder::Outside => self.outside,
        })
    }

    fn set_holding(&mut self, holder: &Holder, amount: Money) {
        match holder {
            Holder::Box(id) => {
                self.shares.insert(id.clone(), amount);
            }
            Holder::Outside => self.outside = amount,
        }
    }

    /// Rendimento ou perda na proporção do que cada parte tem, em centavos,
    /// pelo maior resto; empate pela ordem das partes (caixinhas por id, o
    /// "fora" por último). Sem partes com saldo, vai para o "fora", e também
    /// a fração de centavo que sobrar.
    fn distribute(&mut self, amount: Money) -> Result<()> {
        let y = amount.amount();
        if y.is_zero() {
            return Ok(());
        }
        let currency = amount.currency();
        let zero = Money::zero(currency);
        let mut holders: Vec<(Holder, Money)> = self
            .shares
            .iter()
            .map(|(id, a)| (Holder::Box(id.clone()), *a))
            .collect();
        holders.push((Holder::Outside, self.outside));
        let weight = holders
            .iter()
            .try_fold(Decimal::ZERO, |acc, (_, a)| {
                acc.checked_add(a.amount().max(Decimal::ZERO))
            })
            .ok_or(GoalsError::Overflow)?;
        if weight.is_zero() {
            self.outside = self.outside.checked_add(amount)?;
            return Ok(());
        }
        if y.is_sign_negative() && y.abs() >= weight {
            let mut rest = amount;
            for (holder, a) in &holders {
                if a.is_positive() {
                    rest = rest.checked_add(*a)?;
                    self.set_holding(holder, zero);
                }
            }
            self.outside = self.outside.checked_add(rest)?;
            return Ok(());
        }
        let cent = if y.is_sign_negative() {
            Decimal::new(-1, 2)
        } else {
            Decimal::new(1, 2)
        };
        let mut parts: Vec<(usize, Decimal, Decimal)> = Vec::with_capacity(holders.len());
        for (index, (_, a)) in holders.iter().enumerate() {
            let raw = y
                .checked_mul(a.amount().max(Decimal::ZERO))
                .and_then(|v| v.checked_div(weight))
                .ok_or(GoalsError::Overflow)?;
            let whole = cents(raw);
            let fraction = raw.checked_sub(whole).ok_or(GoalsError::Overflow)?.abs();
            parts.push((index, whole, fraction));
        }
        let given = parts
            .iter()
            .try_fold(Decimal::ZERO, |acc, p| acc.checked_add(p.1))
            .ok_or(GoalsError::Overflow)?;
        let left = y
            .checked_sub(given)
            .and_then(|v| v.checked_div(cent))
            .ok_or(GoalsError::Overflow)?
            .trunc()
            .to_usize()
            .unwrap_or(0);
        parts.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
        for part in parts.iter_mut().take(left) {
            part.1 = part.1.checked_add(cent).ok_or(GoalsError::Overflow)?;
        }
        parts.sort_by_key(|p| p.0);
        let mut spread = zero;
        for ((holder, a), (_, part, _)) in holders.iter().zip(parts) {
            let part = Money::of(part, currency);
            spread = spread.checked_add(part)?;
            self.set_holding(holder, a.checked_add(part)?);
        }
        self.outside = self.outside.checked_add(amount.checked_sub(spread)?)?;
        Ok(())
    }

    fn bump_shares_version(&mut self) -> Result<u64> {
        self.shares_version = self
            .shares_version
            .checked_add(1)
            .ok_or(GoalsError::Overflow)?;
        Ok(self.shares_version)
    }

    fn publish_shares(&mut self, now: OffsetDateTime) -> Result<()> {
        let version = self.bump_shares_version()?;
        self.events.push(GoalsEvent::SavingsGroupShared {
            savings_group_id: self.id.clone(),
            occurred_on: now,
            version,
            shares: self.shares(),
        });
        Ok(())
    }
}

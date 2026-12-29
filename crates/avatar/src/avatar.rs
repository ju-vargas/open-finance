//! Aggregate Avatar: o estado e a cor, e o cumprimento que os determina.

use std::collections::BTreeSet;

use time::Date;

use crate::{AvatarId, FixedBillId, SavingsBoxId, YearMonth};

/// Estado do avatar e sua cor (A3). Calculado do cumprimento, nunca gravado
/// (AV12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarState {
    Bem,
    Atencao,
    Mal,
}

impl AvatarState {
    pub fn value(&self) -> &'static str {
        match self {
            Self::Bem => "bem",
            Self::Atencao => "atenção",
            Self::Mal => "mal",
        }
    }

    /// O nome da cor; a tela escolhe o tom (AV12).
    pub fn color(&self) -> &'static str {
        match self {
            Self::Bem => "verde",
            Self::Atencao => "amarelo",
            Self::Mal => "vermelho",
        }
    }
}

/// O estado do avatar, só dados (AV5).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarSnapshot {
    pub id: AvatarId,
    pub day: Date,
    pub daily_limit_met: bool,
    pub overdue_fixed_bills: BTreeSet<FixedBillId>,
    pub missed_contributions: BTreeSet<SavingsBoxId>,
}

#[derive(Debug, Clone)]
pub struct Avatar {
    id: AvatarId,
    /// O dia a que `daily_limit_met` se refere; o mês dele é o das pendências.
    day: Date,
    daily_limit_met: bool,
    /// Pendências do mês (A2): contas atrasadas e caixinhas com aporte perdido.
    overdue_fixed_bills: BTreeSet<FixedBillId>,
    missed_contributions: BTreeSet<SavingsBoxId>,
    version: u64,
}

impl Avatar {
    /// O avatar nasce "bem", sem reprocessar o passado (AV6).
    pub fn start(id: AvatarId, today: Date) -> Self {
        Self {
            id,
            day: today,
            daily_limit_met: true,
            overdue_fixed_bills: BTreeSet::new(),
            missed_contributions: BTreeSet::new(),
            version: 0,
        }
    }

    pub fn restore(s: AvatarSnapshot) -> Self {
        Self {
            id: s.id,
            day: s.day,
            daily_limit_met: s.daily_limit_met,
            overdue_fixed_bills: s.overdue_fixed_bills,
            missed_contributions: s.missed_contributions,
            version: 0,
        }
    }

    pub fn snapshot(&self) -> AvatarSnapshot {
        AvatarSnapshot {
            id: self.id.clone(),
            day: self.day,
            daily_limit_met: self.daily_limit_met,
            overdue_fixed_bills: self.overdue_fixed_bills.clone(),
            missed_contributions: self.missed_contributions.clone(),
        }
    }

    pub fn id(&self) -> &AvatarId {
        &self.id
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    pub fn day(&self) -> Date {
        self.day
    }

    pub fn daily_limit_met(&self) -> bool {
        self.daily_limit_met
    }

    /// Sem pendência no mês (A2).
    pub fn goals_and_bills_met(&self) -> bool {
        self.overdue_fixed_bills.is_empty() && self.missed_contributions.is_empty()
    }

    pub fn overdue_fixed_bills(&self) -> &BTreeSet<FixedBillId> {
        &self.overdue_fixed_bills
    }

    pub fn missed_contributions(&self) -> &BTreeSet<SavingsBoxId> {
        &self.missed_contributions
    }

    /// Bem com os dois cumpridos, atenção com um falho, mal com os dois.
    pub fn state(&self) -> AvatarState {
        match (self.daily_limit_met, self.goals_and_bills_met()) {
            (true, true) => AvatarState::Bem,
            (false, false) => AvatarState::Mal,
            _ => AvatarState::Atencao,
        }
    }

    // ----- comandos: cada um faz a virada antes (AV13) -----

    /// Virada do dia e do mês (A1, A2, AV3). Um dia anterior ao guardado
    /// (relógio para trás) não vira nada.
    pub fn turn(&mut self, today: Date) {
        if today <= self.day {
            return;
        }
        if YearMonth::of(today) != YearMonth::of(self.day) {
            self.overdue_fixed_bills.clear();
            self.missed_contributions.clear();
        }
        self.day = today;
        self.daily_limit_met = true;
    }

    /// O resultado do limite de `date`, já interpretado pelo app (AV11).
    /// Só o de hoje conta.
    pub fn record_daily_limit(&mut self, date: Date, met: bool, today: Date) {
        self.turn(today);
        if date == self.day {
            self.daily_limit_met = met;
        }
    }

    pub fn fixed_bill_overdue(&mut self, id: FixedBillId, month: YearMonth, today: Date) {
        if self.in_current_month(month, today) {
            self.overdue_fixed_bills.insert(id);
        }
    }

    pub fn contribution_missed(&mut self, id: SavingsBoxId, month: YearMonth, today: Date) {
        if self.in_current_month(month, today) {
            self.missed_contributions.insert(id);
        }
    }

    pub fn fixed_bill_paid(&mut self, id: FixedBillId, month: YearMonth, today: Date) {
        if self.in_current_month(month, today) {
            self.overdue_fixed_bills.remove(&id);
        }
    }

    /// Um aporte parcial também tira a pendência (AV2).
    pub fn contribution_recorded(&mut self, id: SavingsBoxId, month: YearMonth, today: Date) {
        if self.in_current_month(month, today) {
            self.missed_contributions.remove(&id);
        }
    }

    /// A conta saiu: a pendência dela também (AV2).
    pub fn fixed_bill_removed(&mut self, id: FixedBillId, today: Date) {
        self.turn(today);
        self.overdue_fixed_bills.remove(&id);
    }

    /// A caixinha foi encerrada: a pendência dela também (AV2).
    pub fn savings_box_closed(&mut self, id: SavingsBoxId, today: Date) {
        self.turn(today);
        self.missed_contributions.remove(&id);
    }

    fn in_current_month(&mut self, month: YearMonth, today: Date) -> bool {
        self.turn(today);
        month == YearMonth::of(self.day)
    }
}

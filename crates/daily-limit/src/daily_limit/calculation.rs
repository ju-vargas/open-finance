//! A conta do limite: os prazos, o que cai em cada um e a divisão pelos dias.

use rust_decimal::Decimal;
use time::Date;

use super::{DailyLimit, DailyLimitError, DatedBill, DayLimit, ExpectedIncome, Expense, Result};
use crate::money::Money;
use crate::year_month::YearMonth;

/// Um dos prazos do limite: o fim deste mês, o do próximo (BC9) ou a véspera
/// de uma receita (PD1).
pub(super) struct Horizon {
    pub(super) end: Date,
    pub(super) until_next_month: bool,
    pub(super) before_income: Option<String>,
    pub(super) base: Money,
    pub(super) income: Money,
    pub(super) installments: Money,
    pub(super) fixed_bills: Money,
    pub(super) goal_contributions: Money,
    pub(super) days: u32,
    /// Os gastos de hoje que saem do dinheiro deste prazo.
    pub(super) spent: Money,
}

impl Horizon {
    fn total(&self) -> Result<Money> {
        Ok(self
            .base
            .checked_add(self.income)?
            .checked_sub(self.installments)?
            .checked_sub(self.fixed_bills)?
            .checked_sub(self.goal_contributions)?)
    }

    /// Quanto dá por dia, arredondado para baixo (D13).
    pub(super) fn per_day(&self) -> Result<Money> {
        Ok(self.total()?.div_floor_cents(Decimal::from(self.days))?)
    }
}

/// O dinheiro que tem de durar até `end`.
struct Reserve {
    end: Date,
    money: Money,
}

/// Os dias de `from` a `to`, contando os dois.
fn days_through(from: Date, to: Date) -> u32 {
    u32::try_from(to.to_julian_day().saturating_sub(from.to_julian_day()))
        .map_or(0, |d| d.saturating_add(1))
}

/// O dia do mês; um que ele não tem vale o último (PD1).
fn day_of(month: YearMonth, day: u8) -> Result<Date> {
    Date::from_calendar_date(month.year(), month.month(), day.min(month.last_day()))
        .map_err(|_| DailyLimitError::DateOutsideMonth)
}

fn smallest(values: impl IntoIterator<Item = Money>) -> Option<Money> {
    values.into_iter().min_by_key(Money::amount)
}

impl DailyLimit {
    pub(super) fn last_date(&self) -> Result<Date> {
        self.month
            .last_date()
            .ok_or(DailyLimitError::DateOutsideMonth)
    }

    /// Os gastos de hoje, sem as compras no cartão que só vencem depois de
    /// `last` (BC9).
    pub(super) fn spent_due_by(&self, last: Date) -> Result<Money> {
        let is_paid_later = |e: &Expense| {
            e.card_id
                .as_ref()
                .and_then(|id| self.card_bills.get(id))
                .and_then(|bills| bills.iter().find(|b| b.is_open))
                .is_some_and(|open| open.due > last)
        };
        Money::sum(
            self.currency,
            self.expenses_of_today()
                .filter(|e| !is_paid_later(e))
                .map(|e| &e.amount),
        )
        .map_err(Into::into)
    }

    pub(super) fn bills_due_by(&self, last: Date) -> impl Iterator<Item = &DatedBill> {
        self.card_bills
            .values()
            .flatten()
            .filter(move |b| b.due <= last)
    }

    /// O disponível no começo do dia se só saírem agora as faturas que vencem
    /// até `last`. Um cartão sem datas é devido por inteiro.
    pub(super) fn base_until(&self, last: Date) -> Result<Money> {
        let c = self.currency;
        let undated = Money::sum(
            c,
            self.open_bills
                .iter()
                .filter(|(id, _)| !self.card_bills.contains_key(id))
                .map(|(_, owed)| owed),
        )?;
        let due = Money::sum(c, self.bills_due_by(last).map(|b| &b.owed))?;
        Ok(self
            .cash()?
            .checked_sub(undated)?
            .checked_sub(due)?
            .checked_add(self.spent_due_by(last)?)?)
    }

    fn next_month(&self) -> Result<YearMonth> {
        self.month.next().ok_or(DailyLimitError::DateOutsideMonth)
    }

    fn month_after_next(&self) -> Result<YearMonth> {
        self.next_month()?
            .next()
            .ok_or(DailyLimitError::DateOutsideMonth)
    }

    /// As receitas que ainda vão cair neste mês e no próximo, com o dia de cada
    /// uma. A atrasada fica de fora até cair (PD2).
    fn coming_incomes(&self) -> Result<Vec<(Date, ExpectedIncome)>> {
        let next = self.next_month()?;
        let mut coming = Vec::new();
        for income in self.expected_incomes.values() {
            let date = day_of(self.month, income.day)?;
            if !income.received && !self.is_income_overdue(income) {
                coming.push((date, income.clone()));
            }
            // O mês que vem repete as receitas, as contas e os aportes (D9).
            let repeated = income.next_month();
            coming.push((day_of(next, repeated.day)?, repeated));
        }
        Ok(coming)
    }

    pub(super) fn income_until(&self, end: Date) -> Result<Money> {
        let coming = self.coming_incomes()?;
        let amounts = coming.iter().filter(|(d, _)| *d <= end);
        Ok(Money::sum(self.currency, amounts.map(|(_, i)| &i.amount))?)
    }

    /// A primeira receita depois do mês que vem, com o dia dela.
    fn first_income_after_next_month(&self) -> Result<Option<(Date, String)>> {
        let month = self.month_after_next()?;
        let mut first: Option<(Date, String)> = None;
        for income in self.expected_incomes.values() {
            let date = day_of(month, income.next_month().day)?;
            if first.as_ref().is_none_or(|(earliest, _)| date < *earliest) {
                first = Some((date, income.description.clone()));
            }
        }
        Ok(first)
    }

    /// As contas fixas que vencem até `end`: as deste mês a pagar, com as
    /// atrasadas, e as dos seguintes (PD3).
    pub(super) fn fixed_bills_until(&self, end: Date) -> Result<Money> {
        let later = [self.next_month()?, self.month_after_next()?];
        let mut total = Money::zero(self.currency);
        for bill in self.fixed_bills.values() {
            let due = |month| day_of(month, bill.due_day.unwrap_or(1));
            if !bill.paid && due(self.month)? <= end {
                total = total.checked_add(bill.amount)?;
            }
            for month in later {
                if due(month)? <= end {
                    total = total.checked_add(bill.amount)?;
                }
            }
        }
        Ok(total)
    }

    /// Os aportes só pesam no fim de cada mês: o dia deles não é conhecido
    /// aqui (PD1).
    pub(super) fn goal_contributions_until(&self, end: Date) -> Result<Money> {
        let zero = Money::zero(self.currency);
        let mut total = zero;
        if end >= self.last_date()? {
            total = self.pending_goal_contributions;
        }
        if Some(end) >= self.next_month()?.last_date() {
            let monthly = self.goal_contributions.values().map(|g| &g.monthly);
            total = total.checked_add(Money::sum(self.currency, monthly)?)?;
        }
        Ok(total)
    }

    fn horizon(&self, end: Date, base: Money, spent: Money) -> Result<Horizon> {
        let installments = self.bills_due_by(end).map(|b| &b.installments);
        Ok(Horizon {
            end,
            until_next_month: false,
            before_income: None,
            base,
            income: self.income_until(end)?,
            installments: Money::sum(self.currency, installments)?,
            fixed_bills: self.fixed_bills_until(end)?,
            goal_contributions: self.goal_contributions_until(end)?,
            days: days_through(self.today, end),
            spent,
        })
    }

    /// Os prazos do limite: o fim deste mês, a véspera de cada receita (PD1) e,
    /// se algum cartão tem datas, todo o mês que vem (BC9).
    pub(super) fn horizons(&self) -> Result<Vec<Horizon>> {
        let last = self.last_date()?;
        let mut horizons = vec![self.horizon(
            last,
            self.month_base.unwrap_or(self.day_base),
            self.spent_due_by(last)?,
        )?];
        if !self.card_bills.is_empty() {
            let next_last = self
                .next_month()?
                .last_date()
                .ok_or(DailyLimitError::DateOutsideMonth)?;
            // A última receita do mês que vem dura até a primeira do outro.
            let (end, before_income) = match self.first_income_after_next_month()? {
                Some((date, income)) => (date.previous_day().unwrap_or(next_last), Some(income)),
                None => (next_last, None),
            };
            horizons.push(Horizon {
                until_next_month: true,
                before_income,
                // Tudo o que já é devido, vença quando vencer: uma compra no
                // cartão sempre pesa em algum prazo.
                ..self.horizon(end, self.day_base, self.spent_today()?)?
            });
        }
        let incomes = self.coming_incomes()?;
        for (end, base) in &self.payday_bases {
            let payday = end.next_day();
            let income = incomes.iter().find(|(date, _)| Some(*date) == payday);
            horizons.push(Horizon {
                before_income: income.map(|(_, i)| i.description.clone()),
                ..self.horizon(*end, *base, self.spent_due_by(*end)?)?
            });
        }
        Ok(horizons)
    }

    /// Recalcula os valores-base, o saldo-base do dia (D2) e os limites.
    pub(super) fn refresh(&mut self) -> Result<()> {
        self.refresh_values()?;
        let spent = self.spent_today()?;
        self.day_base = self.balance.checked_add(spent)?;
        self.month_base = if self.card_bills.is_empty() {
            None
        } else {
            Some(self.base_until(self.last_date()?)?)
        };
        self.payday_bases = self
            .coming_incomes()?
            .into_iter()
            .filter_map(|(date, _)| date.previous_day())
            .filter(|eve| *eve >= self.today)
            .map(|eve| Ok((eve, self.base_until(eve)?)))
            .collect::<Result<_>>()?;
        self.distribute(spent)
    }

    /// Recalcula o disponível e os valores pendentes do mês.
    pub(super) fn refresh_values(&mut self) -> Result<()> {
        let c = self.currency;
        let checking = Money::sum(c, self.account_balances.values())?;
        let bills = Money::sum(c, self.open_bills.values())?;
        self.balance = checking.checked_sub(bills)?.checked_add(self.wallet)?;

        self.pending_income = self.income_until(self.last_date()?)?;
        self.pending_fixed_bills = Money::sum(
            c,
            self.fixed_bills
                .values()
                .filter(|b| !b.paid)
                .map(|b| &b.amount),
        )?;
        let missing: Vec<Money> = self
            .goal_contributions
            .values()
            .map(|g| g.monthly.checked_sub(g.contributed)?.max(Money::zero(c)))
            .collect::<std::result::Result<_, _>>()?;
        self.pending_goal_contributions = Money::sum(c, &missing)?;
        Ok(())
    }

    /// Divide o que pode ser gasto pelos dias de cada prazo e fica com o menor.
    /// O excesso de hoje é diluído nos dias seguintes (D3, D7, D13, BC9).
    pub(super) fn distribute(&mut self, spent_today: Money) -> Result<()> {
        let horizons = self.horizons()?;
        let per_day = horizons
            .iter()
            .map(Horizon::per_day)
            .collect::<Result<Vec<_>>>()?;
        let limit = smallest(per_day).ok_or(DailyLimitError::DateOutsideMonth)?;
        let mut days = vec![DayLimit::new(self.today, limit, spent_today)?];
        let reserves = horizons
            .iter()
            .map(|h| {
                Ok(Reserve {
                    end: h.end,
                    money: h.total()?.checked_sub(limit.max(h.spent)?)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        self.fill_following_days(&mut days, reserves)?;
        self.days = days;
        Ok(())
    }

    /// Os dias depois de hoje: o prazo mais apertado dá o limite até acabar, e
    /// o que ele usa sai dos outros (PD1).
    fn fill_following_days(
        &self,
        days: &mut Vec<DayLimit>,
        mut reserves: Vec<Reserve>,
    ) -> Result<()> {
        let zero = Money::zero(self.currency);
        let last = self.last_date()?;
        let mut date = self.today;
        while date < last {
            let from = date.next_day().ok_or(DailyLimitError::DateOutsideMonth)?;
            reserves.retain(|r| r.end >= from);
            let mut tightest: Option<(Money, Date)> = None;
            for r in &reserves {
                let days = Decimal::from(days_through(from, r.end));
                let limit = r.money.div_floor_cents(days)?;
                let is_tighter = tightest.is_none_or(|(least, end)| {
                    (limit.amount(), std::cmp::Reverse(r.end))
                        < (least.amount(), std::cmp::Reverse(end))
                });
                if is_tighter {
                    tightest = Some((limit, r.end));
                }
            }
            let (limit, end) = tightest.ok_or(DailyLimitError::DateOutsideMonth)?;
            let end = end.min(last);
            while date < end {
                date = date.next_day().ok_or(DailyLimitError::DateOutsideMonth)?;
                days.push(DayLimit::new(date, limit, zero)?);
            }
            let used = limit
                .max(zero)?
                .checked_mul(Decimal::from(days_through(from, end)))?;
            for r in &mut reserves {
                r.money = r.money.checked_sub(used)?;
            }
        }
        Ok(())
    }
}

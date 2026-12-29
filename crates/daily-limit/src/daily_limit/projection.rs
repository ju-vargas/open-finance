//! As leituras da conta: de onde sai o limite, o mês que vem e o que ainda
//! cabe. Nada aqui é gravado.

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use super::{
    DailyLimit, DailyLimitError, DailyLimitId, ForecastIncome, LimitBreakdown, NextMonthForecast,
    Result,
};
use crate::card_budget::CardBudget;
use crate::money::Money;

impl DailyLimit {
    /// De onde sai o limite, em cada prazo: este mês, o que vem, com as datas
    /// de algum cartão (BC9), e a véspera de cada receita (PD1). Vale o menor
    /// `per_day`.
    pub fn breakdown(&self) -> Result<Vec<LimitBreakdown>> {
        let on_cash = Money::sum(
            self.currency,
            self.expenses_of_today()
                .filter(|e| e.card_id.is_none())
                .map(|e| &e.amount),
        )?;
        let cash = self.cash()?.checked_add(on_cash)?;
        self.horizons()?
            .into_iter()
            .map(|h| {
                let (money, card_bills) = if self.card_bills.is_empty() {
                    (h.base, None)
                } else {
                    let owed = cash.checked_sub(h.base)?;
                    (cash, Some(owed.checked_add(h.installments)?))
                };
                Ok(LimitBreakdown {
                    until_next_month: h.until_next_month,
                    until: h.end,
                    per_day: h.per_day()?,
                    before_income: h.before_income,
                    money,
                    income: h.income,
                    card_bills,
                    fixed_bills: h.fixed_bills,
                    goal_contributions: h.goal_contributions,
                    days: h.days,
                })
            })
            .collect()
    }

    /// O limite do mês que vem, se até lá for gasto o limite de cada dia e o
    /// que está pendente neste mês acontecer (CL5).
    pub fn forecast_next_month(&self, now: OffsetDateTime) -> Result<NextMonthForecast> {
        let out = || DailyLimitError::DateOutsideMonth;
        let month = self.month.next().ok_or_else(out)?;
        let first = Date::from_calendar_date(month.year(), month.month(), 1).map_err(|_| out())?;
        let mut next = Self::start_next(DailyLimitId::for_month(month), month, first, self, now)?;

        let zero = Money::zero(self.currency);
        let mut settled = self
            .pending_income
            .checked_sub(self.pending_fixed_bills)?
            .checked_sub(self.pending_goal_contributions)?;
        for day in &self.days {
            settled = settled.checked_sub(day.remaining().max(zero)?)?;
        }
        // As faturas deste mês são pagas antes de ele acabar.
        let last = self.last_date()?;
        for (card_id, bills) in &mut next.card_bills {
            for bill in bills.iter_mut().filter(|b| b.due <= last) {
                settled = settled
                    .checked_sub(bill.owed)?
                    .checked_sub(bill.installments)?;
                if let Some(owed) = next.open_bills.get_mut(card_id) {
                    *owed = owed.checked_sub(bill.owed)?;
                }
                bill.owed = zero;
                bill.installments = zero;
            }
        }
        next.wallet = next.wallet.checked_add(settled)?;
        next.recalculate(now)?;

        let parts = next.breakdown()?;
        let part = parts.first().ok_or_else(out)?;
        let starting_cash = next.cash()?;
        let card_bills = match part.card_bills {
            Some(bills) => bills,
            None => starting_cash.checked_sub(part.money)?,
        };
        let available = starting_cash
            .checked_add(part.income)?
            .checked_sub(card_bills)?
            .checked_sub(part.fixed_bills)?
            .checked_sub(part.goal_contributions)?;
        let mut used = zero;
        for day in &next.days {
            // O arredondamento deixa até um centavo por dia (D13).
            let rounded = Money::of(Decimal::new(1, 2), self.currency);
            used = used
                .checked_add(day.limit.max(zero)?)?
                .checked_add(rounded)?;
        }
        Ok(NextMonthForecast {
            month,
            starting_cash,
            incomes: next
                .expected_incomes
                .values()
                .map(|i| ForecastIncome {
                    description: i.description.clone(),
                    day: i.day,
                    amount: i.amount,
                })
                .collect(),
            income: part.income,
            card_bills,
            fixed_bills: part.fixed_bills,
            goal_contributions: part.goal_contributions,
            available,
            days: next.days.clone(),
            is_held_back: used.amount() < available.amount(),
        })
    }

    /// Quanto cabe em cada fatura do cartão, com o que se repete no mês que vem
    /// (OC1). `None` sem receitas esperadas.
    pub fn card_budget(&self, off_card: Money) -> Result<Option<CardBudget>> {
        self.check_currency(off_card)?;
        if self.expected_incomes.is_empty() {
            return Ok(None);
        }
        let c = self.currency;
        let incomes: Vec<Money> = self
            .expected_incomes
            .values()
            .map(|i| i.next_month().amount)
            .collect();
        Ok(Some(CardBudget {
            income: Money::sum(c, &incomes)?,
            fixed_bills: Money::sum(c, self.fixed_bills.values().map(|b| &b.amount))?,
            goal_contributions: Money::sum(
                c,
                self.goal_contributions.values().map(|g| &g.monthly),
            )?,
            off_card,
        }))
    }

    /// O dinheiro das contas e da carteira que sobra neste mês, com as receitas
    /// que ainda caem nele e sem o que vence nele (MD3). Negativo se falta.
    pub fn cash_left_this_month(&self) -> Result<Money> {
        let last = self.last_date()?;
        let installments = self.bills_due_by(last).map(|b| &b.installments);
        Ok(self
            .base_until(last)?
            .checked_sub(self.spent_due_by(last)?)?
            .checked_add(self.income_until(last)?)?
            .checked_sub(Money::sum(self.currency, installments)?)?
            .checked_sub(self.fixed_bills_until(last)?)?
            .checked_sub(self.goal_contributions_until(last)?)?)
    }

    /// O que o limite ainda deixa gastar antes de `end`, com o previsto para
    /// o mês que vem (BC15). Vai no máximo até o fim dele.
    pub fn spendable_before(&self, end: Date, now: OffsetDateTime) -> Result<Money> {
        let zero = Money::zero(self.currency);
        let mut total = zero;
        for day in self.days.iter().filter(|d| d.date() < end) {
            total = total.checked_add(day.remaining().max(zero)?)?;
        }
        if end <= self.last_date()? {
            return Ok(total);
        }
        let next = self.forecast_next_month(now)?;
        for day in next.days.iter().filter(|d| d.date() < end) {
            total = total.checked_add(day.limit().max(zero)?)?;
        }
        Ok(total)
    }
}

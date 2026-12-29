//! O que você informa à mão: gasto em dinheiro, carteira e receitas
//! esperadas, e a composição do limite (AP1-AP6).

use daily_limit::inbound::TransactionImported;
use daily_limit::{
    DailyLimit, DailyLimitError, ExpectedIncomeId, LimitBreakdown, Money, RepositoryError,
};
use ingestion::{CashExpenseId, NewCashExpense, RecordCashExpenseError, RecordOutcome};
use rust_decimal::Decimal;
use serde::Serialize;
use time::Date;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::months::{CURRENCY, current_daily_limit};
use crate::reactions::MAX_ATTEMPTS;
use crate::translate::imported_transaction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CashExpenseOutcome {
    Recorded,
    /// O mesmo envio já tinha sido registrado: nada mudou.
    AlreadyRecorded,
}

/// Uma receita esperada como a interface a vê. Sem `Debug`: dados pessoais.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedIncomeView {
    pub id: String,
    pub description: String,
    /// Em reais, com 2 casas.
    pub amount: String,
    pub day: u8,
    pub match_keyword: Option<String>,
    pub received: bool,
    /// O dia passou e ela não caiu: está fora do limite até cair (PD2).
    pub overdue: bool,
}

/// Com as datas do cartão, a conta olha também todo o mês que vem (BC9).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct TwoMonthsView {
    /// O prazo que vale, o dos outros campos, passa por todo o mês que vem.
    pub until_next_month: bool,
    /// Quanto daria por dia no outro prazo.
    pub other_limit: String,
    pub next_month_income: String,
    /// As faturas que vencem no mês que vem ou depois.
    pub next_month_bills: String,
}

/// O prazo que vale acaba na véspera de uma receita (PD1).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct BeforeIncomeView {
    /// AAAA-MM-DD.
    pub until: String,
    pub income: String,
}

/// De onde vem o limite de hoje, só para mostrar (AP3). Valores com 2 casas.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct LimitBreakdownView {
    /// Disponível (D1): contas − faturas em aberto + carteira. Com as datas do
    /// cartão, sem tirar as faturas, que vêm em `card_bills`.
    pub balance: String,
    /// Já incluída em `balance`.
    pub wallet: String,
    pub pending_income: String,
    /// As faturas do prazo; sem as datas do cartão, já saem do saldo.
    pub card_bills: Option<String>,
    pub pending_fixed_bills: String,
    pub pending_goal_contributions: String,
    /// Contando hoje (D3).
    pub remaining_days: u32,
    /// Saldo-base do dia (D2): o disponível com os gastos de hoje somados de
    /// volta. É dele, e não de `balance`, que sai o limite de hoje.
    pub day_base: String,
    pub today_limit: String,
    pub two_months: Option<TwoMonthsView>,
    pub before_income: Option<BeforeIncomeView>,
}

fn text(money: Money) -> String {
    format!("{:.2}", money.amount())
}

pub(crate) fn income_error(e: DailyLimitError) -> AppError {
    match e {
        DailyLimitError::NonPositiveAmount
        | DailyLimitError::NegativeAmount
        | DailyLimitError::InvalidDueDay
        | DailyLimitError::InvalidText
        | DailyLimitError::InvalidCurrency => AppError::InvalidIncome,
        DailyLimitError::UnknownExpectedIncome => AppError::UnknownIncome,
        _ => AppError::StorageUnavailable,
    }
}

fn wallet_error(e: DailyLimitError) -> AppError {
    match e {
        DailyLimitError::Overflow | DailyLimitError::InvalidCurrency => {
            AppError::InvalidWalletAmount
        }
        _ => AppError::StorageUnavailable,
    }
}

fn income_id(id: &str) -> Result<ExpectedIncomeId, AppError> {
    ExpectedIncomeId::new(id).map_err(|_| AppError::InvalidIncome)
}

impl<C: Clock> App<C> {
    pub(crate) fn current(&self) -> Result<DailyLimit, AppError> {
        current_daily_limit(&*self.daily_limits, self.clock.today(), self.clock.now())
            .map_err(|_| AppError::StorageUnavailable)
    }

    /// Lê, aplica e grava o DailyLimit do mês; num conflito de versão, relê
    /// e refaz (AP4).
    pub(crate) fn change_daily_limit(
        &self,
        command: impl Fn(&mut DailyLimit) -> Result<(), AppError>,
    ) -> Result<(), AppError> {
        for _ in 0..MAX_ATTEMPTS {
            let mut dl = self.current()?;
            command(&mut dl)?;
            match self.daily_limits.save(&mut dl) {
                Ok(()) => return Ok(()),
                Err(RepositoryError::Conflict) => {}
                Err(_) => return Err(AppError::StorageUnavailable),
            }
        }
        Err(AppError::StorageUnavailable)
    }

    /// RecordCashExpense (I9). `id` vem da tela, um por envio do formulário.
    pub fn record_cash_expense(
        &self,
        id: &str,
        date: Date,
        amount: Decimal,
        description: &str,
        category: &str,
    ) -> Result<CashExpenseOutcome, AppError> {
        let new = NewCashExpense {
            cash_expense_id: CashExpenseId::new(id).map_err(|_| AppError::InvalidExpense)?,
            date,
            amount: ingestion::Money::new(amount, CURRENCY)
                .map_err(|_| AppError::InvalidExpense)?,
            description: description.to_owned(),
            category: category.to_owned(),
        };
        let outcome = ingestion::record_cash_expense(
            &*self.ingestion,
            new,
            self.clock.today(),
            self.clock.now(),
        )
        .map_err(|e| match e {
            RecordCashExpenseError::Invalid(_) => AppError::InvalidExpense,
            RecordCashExpenseError::Repository(_) => AppError::StorageUnavailable,
        })?;
        // A entrega ao Daily Limit acontece na próxima leitura (`today_limit`,
        // `wallet`, `limit_breakdown`), que entrega antes os eventos pendentes.
        Ok(match outcome {
            RecordOutcome::Recorded => CashExpenseOutcome::Recorded,
            RecordOutcome::AlreadyRecorded => CashExpenseOutcome::AlreadyRecorded,
        })
    }

    /// Quanto há na carteira agora (D16), com 2 casas.
    pub fn wallet(&self) -> Result<String, AppError> {
        self.dispatch();
        Ok(text(self.current()?.wallet()))
    }

    /// "Tenho agora R$ X" (AP2): ajusta a carteira pela diferença.
    pub fn set_wallet(&self, amount: Decimal) -> Result<(), AppError> {
        if amount.is_sign_negative() && !amount.is_zero() {
            return Err(AppError::InvalidWalletAmount);
        }
        let now = self.clock.now();
        self.change_daily_limit(|dl| {
            let delta = amount
                .checked_sub(dl.wallet().amount())
                .ok_or(AppError::InvalidWalletAmount)?;
            let delta = Money::new(delta, CURRENCY).map_err(|_| AppError::InvalidWalletAmount)?;
            dl.adjust_wallet(delta, now).map_err(wallet_error)
        })
    }

    /// As receitas esperadas, pelo dia previsto (D6).
    pub fn expected_incomes(&self) -> Result<Vec<ExpectedIncomeView>, AppError> {
        let dl = self.current()?;
        let mut list: Vec<ExpectedIncomeView> = dl
            .expected_incomes()
            .map(|(id, income)| ExpectedIncomeView {
                id: id.as_str().to_owned(),
                description: income.description().to_owned(),
                amount: text(income.amount()),
                day: income.day(),
                match_keyword: income.match_keyword().map(str::to_owned),
                received: income.received(),
                overdue: dl.is_income_overdue(income),
            })
            .collect();
        list.sort_by(|a, b| (a.day, &a.description, &a.id).cmp(&(b.day, &b.description, &b.id)));
        Ok(list)
    }

    /// RegisterExpectedIncome (D6). O mesmo id edita a receita. No mesmo
    /// comando, procura o depósito do mês que já foi importado (IR2).
    pub fn register_expected_income(
        &self,
        id: &str,
        description: &str,
        amount: Decimal,
        day: u8,
        match_keyword: Option<&str>,
    ) -> Result<(), AppError> {
        let id = income_id(id)?;
        let amount = Money::new(amount, CURRENCY).map_err(|_| AppError::InvalidIncome)?;
        let now = self.clock.now();
        let imported = self.imported_this_month()?;
        self.change_daily_limit(|dl| {
            dl.register_expected_income(id.clone(), description, amount, day, match_keyword, now)
                .map_err(income_error)?;
            dl.recognize_imported_income(&id, imported.clone(), now)
                .map_err(income_error)
        })
    }

    /// As transações do mês de hoje já importadas, na forma do Daily Limit.
    pub(crate) fn imported_this_month(&self) -> Result<Vec<TransactionImported>, AppError> {
        let today = self.clock.today();
        let first = today
            .replace_day(1)
            .map_err(|_| AppError::StorageUnavailable)?;
        let last = today
            .replace_day(today.month().length(today.year()))
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(self
            .ingestion
            .transactions_between(first, last)
            .map_err(|_| AppError::StorageUnavailable)?
            .iter()
            .filter_map(imported_transaction)
            .collect())
    }

    /// RemoveExpectedIncome (D6).
    pub fn remove_expected_income(&self, id: &str) -> Result<(), AppError> {
        let id = income_id(id)?;
        let now = self.clock.now();
        self.change_daily_limit(|dl| dl.remove_expected_income(&id, now).map_err(income_error))
    }

    /// Marca à mão como recebida (D6).
    pub fn mark_expected_income_received(&self, id: &str) -> Result<(), AppError> {
        let id = ExpectedIncomeId::new(id).map_err(|_| AppError::UnknownIncome)?;
        let now = self.clock.now();
        self.change_daily_limit(|dl| {
            dl.mark_expected_income_received(id.clone(), now)
                .map_err(income_error)
        })
    }

    /// A composição do limite de hoje (AP3).
    pub fn limit_breakdown(&self) -> Result<LimitBreakdownView, AppError> {
        self.dispatch();
        let dl = self.current()?;
        let parts = dl.breakdown().map_err(|_| AppError::StorageUnavailable)?;
        let valid = parts
            .iter()
            .min_by_key(|p| p.per_day.amount())
            .ok_or(AppError::StorageUnavailable)?;
        let balance = if valid.card_bills.is_some() {
            dl.cash().map_err(|_| AppError::StorageUnavailable)?
        } else {
            dl.balance()
        };
        let two_months = match (parts.first(), parts.iter().find(|p| p.until_next_month)) {
            (Some(this), Some(both)) => Some(two_months(valid, this, both)?),
            _ => None,
        };
        Ok(LimitBreakdownView {
            balance: text(balance),
            wallet: text(dl.wallet()),
            pending_income: text(valid.income),
            card_bills: valid.card_bills.map(text),
            pending_fixed_bills: text(valid.fixed_bills),
            pending_goal_contributions: text(valid.goal_contributions),
            remaining_days: valid.days,
            day_base: text(valid.money),
            today_limit: text(valid.per_day),
            two_months,
            before_income: valid.before_income.clone().map(|income| BeforeIncomeView {
                until: valid.until.to_string(),
                income,
            }),
        })
    }
}

fn two_months(
    valid: &LimitBreakdown,
    this: &LimitBreakdown,
    both: &LimitBreakdown,
) -> Result<TwoMonthsView, AppError> {
    let beyond = |both: Money, this: Money| {
        both.checked_sub(this)
            .map_err(|_| AppError::StorageUnavailable)
    };
    let zero = Money::zero(both.income.currency());
    let other = if valid.until_next_month { this } else { both };
    Ok(TwoMonthsView {
        until_next_month: valid.until_next_month,
        other_limit: text(other.per_day),
        next_month_income: text(beyond(both.income, this.income)?),
        next_month_bills: text(beyond(
            both.card_bills.unwrap_or(zero),
            this.card_bills.unwrap_or(zero),
        )?),
    })
}

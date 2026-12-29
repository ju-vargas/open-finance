//! Aggregate **DailyLimit**: o limite de hoje e o dos dias restantes do mês.
//!
//! Regras (ver `docs/kit/contexts/daily-limit/aggregates.md` e `DECISIONS.md`):
//! - limite = (Saldo + Receitas a receber − Contas Fixas a pagar − Aportes a fazer)
//!   / Dias Restantes, com hoje contando como dia restante (D3);
//! - "Saldo" é o disponível: contas correntes − faturas em aberto + carteira (D1);
//! - o saldo-base do dia é o disponível mais os gastos de hoje já abatidos (D2);
//! - cada gasto reduz o limite do dia; o excesso é diluído nos dias seguintes (D7);
//! - arredondamento para baixo em centavos (D13).

use std::collections::{BTreeMap, BTreeSet};

use time::{Date, OffsetDateTime};

use crate::inbound::ExpenseRef;
use crate::money::{Currency, Money, MoneyError};
use crate::year_month::YearMonth;
use crate::{AccountId, CardId, ExpectedIncomeId, FixedBillId, SavingsBoxId, TransactionId};

mod calculation;
mod commitments;
mod incomes;
mod projection;
mod snapshot;
mod transactions;

pub use snapshot::*;

const MAX_TEXT_LEN: usize = 200;
const MAX_KEYWORD_LEN: usize = 64;

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DailyLimitError {
    InvalidCurrency,
    CurrencyMismatch,
    Overflow,
    DateOutsideMonth,
    DayNotAfterToday,
    NonPositiveAmount,
    NegativeAmount,
    InvalidDueDay,
    InvalidText,
    UnknownExpectedIncome,
    /// Snapshot incoerente (por exemplo, id que não é o do mês).
    InvalidSnapshot,
}

impl From<MoneyError> for DailyLimitError {
    fn from(e: MoneyError) -> Self {
        match e {
            MoneyError::InvalidCurrency => Self::InvalidCurrency,
            MoneyError::CurrencyMismatch => Self::CurrencyMismatch,
            MoneyError::Overflow => Self::Overflow,
        }
    }
}

type Result<T> = std::result::Result<T, DailyLimitError>;

/// Identidade do DailyLimit: há um por mês (D9).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DailyLimitId(String);

impl DailyLimitId {
    pub fn for_month(month: YearMonth) -> Self {
        Self(format!(
            "daily-limit-{:04}-{:02}",
            month.year(),
            month.month() as u8
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Tipo de conta (I2). Só a conta corrente entra no disponível.
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountKind {
    Checking,
    Savings,
    Investment,
    Other,
}

/// O que vence de um cartão numa data (Value Object, BC8).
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

/// De onde sai o limite de um dos prazos (BC9, PD1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitBreakdown {
    /// Passa por todo o mês que vem, e não só por este.
    pub until_next_month: bool,
    pub until: Date,
    /// O prazo acaba na véspera desta receita.
    pub before_income: Option<String>,
    /// Contas e carteira no começo do dia. Sem as datas do cartão, já sem as
    /// faturas em aberto.
    pub money: Money,
    pub income: Money,
    /// As faturas do prazo, sem as compras de hoje. `None` sem as datas.
    pub card_bills: Option<Money>,
    pub fixed_bills: Money,
    pub goal_contributions: Money,
    pub days: u32,
    pub per_day: Money,
}

/// Uma receita prevista para o mês que vem (CL5).
#[derive(Clone, PartialEq, Eq)]
pub struct ForecastIncome {
    pub description: String,
    pub day: u8,
    pub amount: Money,
}

/// O limite do mês que vem, visto de hoje (CL5). Nunca é gravado.
#[derive(Clone, PartialEq, Eq)]
pub struct NextMonthForecast {
    pub month: YearMonth,
    /// O que sobra deste mês.
    pub starting_cash: Money,
    pub incomes: Vec<ForecastIncome>,
    pub income: Money,
    /// O que vence do cartão no mês. Sem as datas, tudo o que é devido.
    pub card_bills: Money,
    pub fixed_bills: Money,
    pub goal_contributions: Money,
    /// O que sobra para gastar no mês.
    pub available: Money,
    pub days: Vec<DayLimit>,
    /// Os limites não usam todo o `available`: guardam para o mês seguinte.
    pub is_held_back: bool,
}

/// Limite de um dia e o gasto nele (Value Object).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayLimit {
    date: Date,
    limit: Money,
    spent: Money,
    remaining: Money,
}

impl DayLimit {
    fn new(date: Date, limit: Money, spent: Money) -> Result<Self> {
        let remaining = limit.checked_sub(spent)?;
        Ok(Self {
            date,
            limit,
            spent,
            remaining,
        })
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn limit(&self) -> Money {
        self.limit
    }

    pub fn spent(&self) -> Money {
        self.spent
    }

    /// Quanto ainda pode ser gasto no dia (limite − gasto). Pode ser negativo (D8).
    pub fn remaining(&self) -> Money {
        self.remaining
    }
}

#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DailyLimitEvent {
    DailyLimitCalculated {
        daily_limit_id: DailyLimitId,
        occurred_on: OffsetDateTime,
        days: Vec<DayLimit>,
        remaining_days: u32,
    },
    ExpenseDeducted {
        daily_limit_id: DailyLimitId,
        occurred_on: OffsetDateTime,
        date: Date,
        limit: Money,
        spent: Money,
    },
    ExcessDiluted {
        daily_limit_id: DailyLimitId,
        occurred_on: OffsetDateTime,
        days: Vec<DayLimit>,
    },
}

/// Fixed Bill, aqui: a conta fixa do mês a deduzir e o dia em que vence (PD3).
#[derive(Debug, Clone)]
struct FixedBill {
    amount: Money,
    /// Sem ele, a conta pesa desde já.
    due_day: Option<u8>,
    paid: bool,
}

/// Goal Contribution, aqui: só o aporte mensal da caixinha a deduzir.
#[derive(Debug, Clone)]
struct GoalContribution {
    monthly: Money,
    contributed: Money,
    transactions: BTreeSet<TransactionId>,
}

/// Receita esperada do mês (D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedIncome {
    description: String,
    amount: Money,
    day: u8,
    keyword: Option<String>,
    received: bool,
    /// A transação que a marcou como recebida; à mão, nenhuma (IR3).
    received_by: Option<TransactionId>,
    /// Valor e dia do depósito deste mês, para o mês seguinte (SL3).
    received_amount: Option<Money>,
    received_day: Option<u8>,
    /// O depósito do mês anterior (SL3).
    previous_received: Option<Money>,
}

impl ExpectedIncome {
    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn amount(&self) -> Money {
        self.amount
    }

    /// Dia previsto do mês (1 a 31).
    pub fn day(&self) -> u8 {
        self.day
    }

    /// Palavra-chave de reconhecimento, em maiúsculas (G4).
    pub fn match_keyword(&self) -> Option<&str> {
        self.keyword.as_deref()
    }

    pub fn received(&self) -> bool {
        self.received
    }

    /// A receita do mês seguinte, "a receber". Se um depósito a marcou, o
    /// valor passa a ser o menor dos dois últimos depósitos e o dia, o do
    /// último (SL3): um bônus não vira dinheiro esperado.
    fn next_month(&self) -> Self {
        let mut next = self.clone();
        next.received = false;
        next.received_by = None;
        next.received_amount = None;
        next.received_day = None;
        if let Some(deposit) = self.received_amount {
            let reference = self.previous_received.unwrap_or(self.amount);
            if deposit.amount() < reference.amount() {
                next.amount = deposit;
            } else {
                next.amount = reference;
            }
            next.previous_received = Some(deposit);
        }
        if let Some(day) = self.received_day {
            next.day = day;
        }
        next
    }
}

/// Como uma transação está marcada agora: importada ou reclassificada (D17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Marking {
    internal: bool,
    withdrawal: bool,
}

#[derive(Debug, Clone)]
struct Expense {
    date: Date,
    amount: Money,
    card_id: Option<CardId>,
}

#[derive(Debug, Clone)]
pub struct DailyLimit {
    id: DailyLimitId,
    month: YearMonth,
    currency: Currency,
    version: u64,
    today: Date,

    account_balances: BTreeMap<AccountId, Money>,
    open_bills: BTreeMap<CardId, Money>,
    /// Só dos cartões com datas; nunca com uma lista vazia (BC8).
    card_bills: BTreeMap<CardId, Vec<DatedBill>>,
    wallet: Money,
    expected_incomes: BTreeMap<ExpectedIncomeId, ExpectedIncome>,
    fixed_bills: BTreeMap<FixedBillId, FixedBill>,
    goal_contributions: BTreeMap<SavingsBoxId, GoalContribution>,

    expenses: BTreeMap<ExpenseRef, Expense>,
    not_expenses: BTreeSet<TransactionId>,
    processed: BTreeSet<ExpenseRef>,
    markings: BTreeMap<TransactionId, Marking>,
    closed_days: BTreeMap<Date, Money>,

    // Calculados a cada recálculo.
    balance: Money,
    pending_income: Money,
    pending_fixed_bills: Money,
    pending_goal_contributions: Money,
    day_base: Money,
    month_base: Option<Money>,
    payday_bases: BTreeMap<Date, Money>,
    days: Vec<DayLimit>,

    events: Vec<DailyLimitEvent>,
}

impl DailyLimit {
    /// Cria o DailyLimit do mês (D9).
    pub fn start(
        id: DailyLimitId,
        month: YearMonth,
        today: Date,
        currency: &str,
        now: OffsetDateTime,
    ) -> Result<Self> {
        if !month.contains(today) {
            return Err(DailyLimitError::DateOutsideMonth);
        }
        let currency = Currency::parse(currency)?;
        let zero = Money::zero(currency);
        let mut dl = Self {
            id,
            month,
            currency,
            version: 0,
            today,
            account_balances: BTreeMap::new(),
            open_bills: BTreeMap::new(),
            card_bills: BTreeMap::new(),
            wallet: zero,
            expected_incomes: BTreeMap::new(),
            fixed_bills: BTreeMap::new(),
            goal_contributions: BTreeMap::new(),
            expenses: BTreeMap::new(),
            not_expenses: BTreeSet::new(),
            processed: BTreeSet::new(),
            markings: BTreeMap::new(),
            closed_days: BTreeMap::new(),
            balance: zero,
            pending_income: zero,
            pending_fixed_bills: zero,
            pending_goal_contributions: zero,
            day_base: zero,
            month_base: None,
            payday_bases: BTreeMap::new(),
            days: Vec::new(),
            events: Vec::new(),
        };
        dl.refresh()?;
        dl.emit_calculated(now);
        Ok(dl)
    }

    /// Cria o DailyLimit de um mês novo a partir do mais recente anterior (D9):
    /// herda os últimos saldos, as faturas em aberto e a carteira; as receitas
    /// esperadas voltam a ser "a receber", as contas fixas "a pagar" e os
    /// aportes "a fazer". Gastos não passam de um mês ao outro. As marcas dos
    /// saques passam, para que um saque desmarcado depois saia da carteira (D17).
    pub fn start_next(
        id: DailyLimitId,
        month: YearMonth,
        today: Date,
        previous: &DailyLimit,
        now: OffsetDateTime,
    ) -> Result<Self> {
        if previous.month >= month {
            return Err(DailyLimitError::DateOutsideMonth);
        }
        let mut dl = Self::start(id, month, today, previous.currency.as_str(), now)?;
        dl.events.clear();
        dl.account_balances = previous.account_balances.clone();
        dl.open_bills = previous.open_bills.clone();
        dl.card_bills = previous.card_bills.clone();
        dl.wallet = previous.wallet;
        dl.expected_incomes = previous
            .expected_incomes
            .iter()
            .map(|(id, income)| (id.clone(), income.next_month()))
            .collect();
        dl.fixed_bills = previous
            .fixed_bills
            .iter()
            .map(|(id, bill)| {
                let mut bill = bill.clone();
                bill.paid = false;
                (id.clone(), bill)
            })
            .collect();
        let zero = Money::zero(dl.currency);
        dl.goal_contributions = previous
            .goal_contributions
            .iter()
            .map(|(id, goal)| {
                let goal = GoalContribution {
                    monthly: goal.monthly,
                    contributed: zero,
                    transactions: BTreeSet::new(),
                };
                (id.clone(), goal)
            })
            .collect();
        for (id, marking) in previous.markings.iter().filter(|(_, m)| m.withdrawal) {
            dl.markings.insert(id.clone(), *marking);
            dl.processed.insert(ExpenseRef::Transaction(id.clone()));
        }
        dl.recalculate(now)?;
        Ok(dl)
    }

    // ----- leitura -----

    pub fn id(&self) -> &DailyLimitId {
        &self.id
    }

    pub fn month(&self) -> YearMonth {
        self.month
    }

    pub fn today(&self) -> Date {
        self.today
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Só os repositórios chamam, depois de gravar (concorrência otimista).
    pub fn set_version(&mut self, version: u64) {
        self.version = version;
    }

    /// Disponível (D1): contas correntes − faturas em aberto + carteira.
    pub fn balance(&self) -> Money {
        self.balance
    }

    /// Contas correntes e carteira, sem tirar as faturas.
    pub fn cash(&self) -> Result<Money> {
        Ok(Money::sum(self.currency, self.account_balances.values())?.checked_add(self.wallet)?)
    }

    pub fn wallet(&self) -> Money {
        self.wallet
    }

    pub fn pending_income(&self) -> Money {
        self.pending_income
    }

    pub fn pending_fixed_bills(&self) -> Money {
        self.pending_fixed_bills
    }

    pub fn pending_goal_contributions(&self) -> Money {
        self.pending_goal_contributions
    }

    pub fn remaining_days(&self) -> u32 {
        u32::try_from(self.days.len()).unwrap_or(u32::MAX)
    }

    /// As faturas com vencimento de cada cartão com datas (BC8).
    pub fn card_bills(&self) -> impl Iterator<Item = (&CardId, &DatedBill)> + '_ {
        self.card_bills
            .iter()
            .flat_map(|(id, bills)| bills.iter().map(move |b| (id, b)))
    }

    /// Hoje e os dias restantes do mês, em ordem.
    pub fn days(&self) -> Vec<DayLimit> {
        self.days.clone()
    }

    /// O limite de hoje. `days` nunca fica vazio: hoje está sempre no mês.
    pub fn today_limit(&self) -> DayLimit {
        self.days.first().cloned().unwrap_or_else(|| DayLimit {
            date: self.today,
            limit: Money::zero(self.currency),
            spent: Money::zero(self.currency),
            remaining: Money::zero(self.currency),
        })
    }

    /// O último limite de cada dia do mês que já passou (CL1). Falta o dia em
    /// que o app não foi aberto.
    pub fn closed_days(&self) -> &BTreeMap<Date, Money> {
        &self.closed_days
    }

    /// Os pagamentos de conta fixa e os aportes reconhecidos por este
    /// DailyLimit, que não são gasto (D4). Podem ser de um mês anterior (G16).
    pub fn not_expenses(&self) -> &BTreeSet<TransactionId> {
        &self.not_expenses
    }

    pub fn take_events(&mut self) -> Vec<DailyLimitEvent> {
        std::mem::take(&mut self.events)
    }

    // ----- comandos -----

    pub fn advance_day(&mut self, today: Date, now: OffsetDateTime) -> Result<()> {
        if !self.month.contains(today) {
            return Err(DailyLimitError::DateOutsideMonth);
        }
        if today <= self.today {
            return Err(DailyLimitError::DayNotAfterToday);
        }
        self.transact(|dl| {
            dl.closed_days.insert(dl.today, dl.today_limit().limit);
            dl.today = today;
            dl.refresh()?;
            dl.emit_calculated(now);
            Ok(())
        })
    }

    /// Reação a AccountBalanceUpdated.
    pub fn update_account_balance(
        &mut self,
        account_id: AccountId,
        kind: AccountKind,
        balance: Money,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(balance)?;
        self.transact(|dl| {
            if kind == AccountKind::Checking {
                dl.account_balances.insert(account_id, balance);
            } else {
                dl.account_balances.remove(&account_id);
            }
            dl.recalculate(now)
        })
    }

    /// Reação a CardFetched (D11).
    pub fn update_card_open_bill(
        &mut self,
        card_id: CardId,
        open_bill: Money,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(open_bill)?;
        self.transact(|dl| {
            dl.open_bills.insert(card_id, open_bill);
            dl.recalculate(now)
        })
    }

    /// Reação a CardBillsUpdated (BC8). Uma lista vazia volta à regra sem datas.
    pub fn update_card_bills(
        &mut self,
        card_id: CardId,
        bills: Vec<DatedBill>,
        now: OffsetDateTime,
    ) -> Result<()> {
        for bill in &bills {
            self.check_currency(bill.owed)?;
            self.check_currency(bill.installments)?;
        }
        self.transact(|dl| {
            if bills.is_empty() {
                dl.card_bills.remove(&card_id);
            } else {
                dl.card_bills.insert(card_id, bills);
            }
            dl.recalculate(now)
        })
    }

    /// AdjustWallet (D16): soma (ou subtrai, se negativo) dinheiro à carteira.
    pub fn adjust_wallet(&mut self, delta: Money, now: OffsetDateTime) -> Result<()> {
        self.check_currency(delta)?;
        self.transact(|dl| {
            dl.wallet = dl.wallet.checked_add(delta)?;
            dl.recalculate(now)
        })
    }

    // ----- internos -----

    /// Aplica a mudança numa cópia e só a adota se tudo der certo: o Aggregate
    /// nunca fica pela metade.
    fn transact(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let mut next = self.clone();
        f(&mut next)?;
        *self = next;
        Ok(())
    }

    fn check_currency(&self, money: Money) -> Result<()> {
        if money.currency() == self.currency {
            Ok(())
        } else {
            Err(DailyLimitError::CurrencyMismatch)
        }
    }

    fn recalculate(&mut self, now: OffsetDateTime) -> Result<()> {
        self.refresh()?;
        self.emit_calculated(now);
        Ok(())
    }

    fn expenses_of_today(&self) -> impl Iterator<Item = &Expense> {
        self.expenses.values().filter(|e| e.date == self.today)
    }

    fn spent_today(&self) -> Result<Money> {
        Money::sum(self.currency, self.expenses_of_today().map(|e| &e.amount)).map_err(Into::into)
    }

    fn emit_calculated(&mut self, now: OffsetDateTime) {
        self.events.push(DailyLimitEvent::DailyLimitCalculated {
            daily_limit_id: self.id.clone(),
            occurred_on: now,
            days: self.days.clone(),
            remaining_days: self.remaining_days(),
        });
    }
}

fn validate_text(text: &str, max: usize) -> Result<()> {
    let ok = !text.trim().is_empty()
        && text.chars().count() <= max
        && !text.chars().any(char::is_control);
    if ok {
        Ok(())
    } else {
        Err(DailyLimitError::InvalidText)
    }
}

fn same_currency(currency: Currency, money: &Money) -> Result<()> {
    if money.currency() == currency {
        Ok(())
    } else {
        Err(DailyLimitError::CurrencyMismatch)
    }
}

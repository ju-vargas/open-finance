//! A aba Calendário: o gasto e o limite de cada dia, um mês por vez (CL1–CL6).

use std::collections::{BTreeMap, BTreeSet};

use daily_limit::inbound::ExpenseRef;
use daily_limit::{DailyLimit, DayLimit, NextMonthForecast, TransactionId, YearMonth};
use ingestion::{
    AccountId, AccountKind, AccountMovement, BillingCycle, IngestionError, Transaction,
    TransactionSource,
};
use rust_decimal::Decimal;
use time::{Date, Duration};

use crate::app::{App, AppError, two_places};
use crate::clock::Clock;
use crate::months::{chosen_month, recent_months};
use crate::statement::{first_day, last_day};

/// Até onde procurar uma transação anterior ao mês (CL6).
const LOOKBACK: Duration = Duration::days(366);

/// Sem `Debug`: dados pessoais (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct CalendarView {
    /// AAAA-MM, do mais antigo para o próximo (EX2, CL5).
    pub months: Vec<String>,
    pub month: String,
    pub days: Vec<CalendarDayView>,
    /// Só no mês que vem.
    pub forecast: Option<MonthForecastView>,
    /// No mês atual e nos que passaram.
    pub summary: Option<MonthSummaryView>,
}

/// O que aconteceu no mês; no atual, até hoje (CL6, MD1–MD3). Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq)]
pub struct MonthSummaryView {
    pub per_day: PerDayView,
    /// A transação mais antiga do app, se é do meio deste mês. A média começa nela.
    pub since: Option<Date>,
    pub account: AccountFlowView,
    /// As compras do mês, por fatura.
    pub card: Vec<CardPurchasesView>,
    /// Os gastos em dinheiro.
    pub wallet: String,
    /// Só no mês atual.
    pub spendable: Option<SpendableView>,
}

/// A média por dia dos gastos do dia a dia, separada pelo meio de pagamento.
#[derive(Clone, PartialEq, Eq)]
pub struct PerDayView {
    pub account: String,
    pub card: String,
    pub wallet: String,
}

/// O que passou pelas contas correntes no mês. `end` é `start` mais as
/// entradas e menos as saídas (MD1).
#[derive(Clone, PartialEq, Eq)]
pub struct AccountFlowView {
    pub start: String,
    pub income: String,
    /// Débito e Pix.
    pub everyday: String,
    /// As contas fixas e os aportes que são um gasto na conta.
    pub committed: String,
    pub card_bills: String,
    pub invested: String,
    pub redeemed: String,
    pub withdrawn: String,
    /// Entre as contas do usuário: positivo se entrou mais do que saiu.
    pub own_transfers: String,
    pub end: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CardPurchasesView {
    pub card_name: String,
    /// `None` se o cartão não tem as datas.
    pub period: Option<PurchasePeriodView>,
    pub amount: String,
}

/// A parte de uma fatura que cai no mês mostrado (MD5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PurchasePeriodView {
    pub first: Date,
    /// `None` se ainda podem entrar compras.
    pub last: Option<Date>,
    pub due: Date,
}

/// Quanto ainda dá para gastar. A conta e o cartão não se somam (MD3).
#[derive(Clone, PartialEq, Eq)]
pub struct SpendableView {
    /// Até o fim do mês. Negativo se falta.
    pub account: String,
    pub cards: Vec<CardLeftView>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CardLeftView {
    pub card_name: String,
    pub closing: Date,
    /// O que resta do teto. Negativo se passou.
    pub left: String,
}

/// A conta do limite do mês que vem (CL5).
#[derive(Clone, PartialEq, Eq)]
pub struct MonthForecastView {
    pub starting_cash: String,
    pub income: String,
    pub card_bills: String,
    pub fixed_bills: String,
    pub goal_contributions: String,
    pub available: String,
    /// Os dias seguidos com o mesmo limite, na ordem (PD6). Nunca vazio.
    pub periods: Vec<LimitPeriodView>,
    /// O limite guarda parte do disponível para o mês seguinte.
    pub is_held_back: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct LimitPeriodView {
    pub first_day: u8,
    pub last_day: u8,
    pub limit: String,
}

/// O que se espera num dia do mês que vem.
#[derive(Clone, PartialEq, Eq)]
pub struct CalendarEventView {
    pub description: String,
    pub amount: String,
    pub kind: CalendarEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarEventKind {
    Income,
    CardBill,
    FixedBill,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CalendarDayView {
    pub date: Date,
    pub spent: String,
    /// Falta num dia passado sem limite registrado. Pode ser negativo (D8).
    pub limit: Option<String>,
    pub phase: DayPhase,
    /// Vazio fora do mês que vem.
    pub events: Vec<CalendarEventView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayPhase {
    Past,
    Today,
    /// O limite é só uma previsão.
    Next,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum FlowLine {
    Income,
    Everyday,
    Committed,
    CardBills,
    Invested,
    Redeemed,
    Withdrawn,
    OwnTransfers,
}

impl FlowLine {
    fn of(movement: AccountMovement, amount: Decimal, is_reserved: bool) -> Self {
        match movement {
            AccountMovement::Income => Self::Income,
            AccountMovement::Spending if is_reserved => Self::Committed,
            AccountMovement::Spending => Self::Everyday,
            AccountMovement::CardBillPayment => Self::CardBills,
            AccountMovement::Investment if amount < Decimal::ZERO => Self::Invested,
            AccountMovement::Investment => Self::Redeemed,
            AccountMovement::CashWithdrawal => Self::Withdrawn,
            AccountMovement::OwnTransfer => Self::OwnTransfers,
        }
    }
}

pub(crate) struct DatedExpense {
    pub(crate) date: Date,
    pub(crate) amount: Decimal,
    pub(crate) transaction_id: Option<TransactionId>,
}

fn limit_periods(days: &[DayLimit]) -> Vec<LimitPeriodView> {
    days.chunk_by(|a, b| a.limit() == b.limit())
        .filter_map(|same| {
            Some(LimitPeriodView {
                first_day: same.first()?.date().day(),
                last_day: same.last()?.date().day(),
                limit: two_places(same.first()?.limit().amount()),
            })
        })
        .collect()
}

/// Os limites conhecidos de um mês. Num mês que já passou, os dias depois do
/// último em que o app foi usado eram só previsão e ficam de fora (CL1).
fn known_limits(dl: &DailyLimit, today: Date) -> BTreeMap<Date, Decimal> {
    let open_days = if dl.today() == today {
        dl.days()
    } else {
        vec![dl.today_limit()]
    };
    dl.closed_days()
        .iter()
        .map(|(date, limit)| (*date, limit.amount()))
        .chain(open_days.iter().map(|d| (d.date(), d.limit().amount())))
        .collect()
}

impl<C: Clock> App<C> {
    /// O calendário de `month` (AAAA-MM): um dos 4 últimos ou o próximo. Sem
    /// mês, ou com outro, é o do mês atual (EX2). Entrega antes o que estiver pendente.
    pub fn calendar(&self, month: Option<&str>) -> Result<CalendarView, AppError> {
        self.dispatch();
        let current = self.current()?;
        let today = current.today();
        let months = recent_months(current.month());
        let next = current.month().next();
        let offered: Vec<YearMonth> = months.iter().copied().chain(next).collect();
        let shown = chosen_month(month, &offered, current.month());
        if Some(shown) == next {
            return self.next_month_calendar(&current, offered);
        }

        let mut limits = BTreeMap::new();
        let mut not_expenses = BTreeSet::new();
        for m in months.iter().copied().filter(|m| *m >= shown) {
            let stored = if m == current.month() {
                Some(current.clone())
            } else {
                self.daily_limits
                    .by_month(m)
                    .map_err(|_| AppError::StorageUnavailable)?
            };
            let Some(dl) = stored else { continue };
            if m == shown {
                limits = known_limits(&dl, today);
            }
            not_expenses.extend(dl.not_expenses().iter().cloned());
        }
        // As contas fixas e os aportes não são gasto do dia (CL2).
        let (reserved, everyday): (Vec<_>, Vec<_>) =
            self.dated_expenses(shown)?.into_iter().partition(|e| {
                e.transaction_id
                    .as_ref()
                    .is_some_and(|id| not_expenses.contains(id))
            });
        let mut spent: BTreeMap<Date, Decimal> = BTreeMap::new();
        for e in &everyday {
            let total = spent.entry(e.date).or_default();
            *total = total.saturating_add(e.amount);
        }
        let summary = self.month_summary(&current, shown, &everyday, &reserved)?;

        let days = (1..=shown.last_day())
            .map(|day| {
                let date = Date::from_calendar_date(shown.year(), shown.month(), day)
                    .map_err(|_| AppError::StorageUnavailable)?;
                Ok(CalendarDayView {
                    date,
                    spent: two_places(spent.get(&date).copied().unwrap_or_default()),
                    limit: limits.get(&date).copied().map(two_places),
                    phase: match date.cmp(&today) {
                        std::cmp::Ordering::Less => DayPhase::Past,
                        std::cmp::Ordering::Equal => DayPhase::Today,
                        std::cmp::Ordering::Greater => DayPhase::Next,
                    },
                    events: Vec::new(),
                })
            })
            .collect::<Result<_, AppError>>()?;
        Ok(CalendarView {
            months: offered.into_iter().map(String::from).collect(),
            month: shown.into(),
            days,
            forecast: None,
            summary: Some(summary),
        })
    }

    fn next_month_calendar(
        &self,
        current: &DailyLimit,
        offered: Vec<YearMonth>,
    ) -> Result<CalendarView, AppError> {
        let unavailable = |_| AppError::StorageUnavailable;
        let forecast = current
            .forecast_next_month(self.clock.now())
            .map_err(unavailable)?;
        let month = forecast.month;
        let events = self.expected_events(current, &forecast)?;
        let days = forecast
            .days
            .iter()
            .map(|d| CalendarDayView {
                date: d.date(),
                spent: two_places(Decimal::ZERO),
                limit: Some(two_places(d.limit().amount())),
                phase: DayPhase::Next,
                events: events.get(&d.date().day()).cloned().unwrap_or_default(),
            })
            .collect();
        Ok(CalendarView {
            months: offered.into_iter().map(String::from).collect(),
            month: month.into(),
            days,
            forecast: Some(MonthForecastView {
                starting_cash: two_places(forecast.starting_cash.amount()),
                income: two_places(forecast.income.amount()),
                card_bills: two_places(forecast.card_bills.amount()),
                fixed_bills: two_places(forecast.fixed_bills.amount()),
                goal_contributions: two_places(forecast.goal_contributions.amount()),
                available: two_places(forecast.available.amount()),
                periods: limit_periods(&forecast.days),
                is_held_back: forecast.is_held_back,
            }),
            summary: None,
        })
    }

    /// As receitas, as faturas e as contas fixas do mês previsto, por dia. Um
    /// dia que o mês não tem vale o último.
    fn expected_events(
        &self,
        current: &DailyLimit,
        forecast: &NextMonthForecast,
    ) -> Result<BTreeMap<u8, Vec<CalendarEventView>>, AppError> {
        let last = forecast.month.last_day();
        let mut events: BTreeMap<u8, Vec<CalendarEventView>> = BTreeMap::new();
        let mut add = |day: u8, kind, description: String, amount: String| {
            events
                .entry(day.min(last))
                .or_default()
                .push(CalendarEventView {
                    description,
                    amount,
                    kind,
                });
        };
        for income in &forecast.incomes {
            add(
                income.day,
                CalendarEventKind::Income,
                income.description.clone(),
                two_places(income.amount.amount()),
            );
        }
        let cards = self
            .ingestion
            .all_cards()
            .map_err(|_| AppError::StorageUnavailable)?;
        for (card_id, bill) in current
            .card_bills()
            .filter(|(_, b)| forecast.month.contains(b.due))
        {
            let total = bill
                .owed
                .checked_add(bill.installments)
                .map_err(|_| AppError::StorageUnavailable)?;
            if !total.is_positive() {
                continue;
            }
            let name = cards
                .iter()
                .find(|c| c.card_id().as_str() == card_id.as_str())
                .map_or("cartão", |c| c.name());
            add(
                bill.due.day(),
                CalendarEventKind::CardBill,
                format!("Fatura {name}"),
                two_places(total.amount()),
            );
        }
        for bill in self.fixed_bills()? {
            add(
                bill.due_day,
                CalendarEventKind::FixedBill,
                bill.description,
                bill.amount,
            );
        }
        Ok(events)
    }

    /// O resumo de `month` (CL6). `reserved` são os gastos que o limite
    /// desconta à parte.
    fn month_summary(
        &self,
        current: &DailyLimit,
        month: YearMonth,
        everyday: &[DatedExpense],
        reserved: &[DatedExpense],
    ) -> Result<MonthSummaryView, AppError> {
        let storage = |_| AppError::StorageUnavailable;
        let first = first_day(month)?;
        let end = last_day(month)?.min(current.today());
        let imported = self
            .ingestion
            .transactions_between(first.saturating_sub(LOOKBACK), current.today())
            .map_err(storage)?;
        let since = imported
            .iter()
            .map(Transaction::date)
            .min()
            .filter(|oldest| *oldest > first && *oldest <= end);
        let days = end
            .to_julian_day()
            .saturating_sub(since.unwrap_or(first).to_julian_day())
            .saturating_add(1);
        let on_card: BTreeSet<&str> = imported
            .iter()
            .filter(|t| matches!(t.source(), TransactionSource::Card(_)))
            .map(|t| t.transaction_id().as_str())
            .collect();
        let (mut account, mut card, mut wallet) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
        for e in everyday.iter().filter(|e| e.date <= end) {
            let total = match &e.transaction_id {
                None => &mut wallet,
                Some(id) if on_card.contains(id.as_str()) => &mut card,
                Some(_) => &mut account,
            };
            *total = total.saturating_add(e.amount);
        }
        let per_day = |total: Decimal| {
            let average = total.checked_div(Decimal::from(days)).unwrap_or_default();
            two_places(average.round_dp(2))
        };
        let reserved: BTreeSet<&str> = reserved
            .iter()
            .filter_map(|e| e.transaction_id.as_ref())
            .map(TransactionId::as_str)
            .collect();
        let spendable = if month == current.month() {
            Some(self.spendable(current)?)
        } else {
            None
        };
        Ok(MonthSummaryView {
            per_day: PerDayView {
                account: per_day(account),
                card: per_day(card),
                wallet: per_day(wallet),
            },
            since,
            account: self.account_flow(current, &imported, first, end, &reserved)?,
            card: self.card_purchases(&imported, month, current.today())?,
            wallet: two_places(wallet),
            spendable,
        })
    }

    /// O que passou pelas contas correntes de `first` a `end` (MD1).
    /// `imported` vai até hoje: o saldo de `end` sai do atual.
    fn account_flow(
        &self,
        current: &DailyLimit,
        imported: &[Transaction],
        first: Date,
        end: Date,
        reserved: &BTreeSet<&str>,
    ) -> Result<AccountFlowView, AppError> {
        let checking = self.checking_accounts(imported)?;
        let mut later = Decimal::ZERO;
        let mut total = Decimal::ZERO;
        let mut by_line: BTreeMap<FlowLine, Decimal> = BTreeMap::new();
        for t in imported.iter().filter(|t| t.date() >= first) {
            let (TransactionSource::Account(id), Some(movement)) =
                (t.source(), AccountMovement::of(t))
            else {
                continue;
            };
            if !checking.contains(id) {
                continue;
            }
            let amount = t.amount().amount();
            if t.date() > end {
                later = later.saturating_add(amount);
                continue;
            }
            total = total.saturating_add(amount);
            let is_reserved = reserved.contains(t.transaction_id().as_str());
            let line = by_line
                .entry(FlowLine::of(movement, amount, is_reserved))
                .or_default();
            *line = line.saturating_add(amount);
        }
        let now = current
            .cash()
            .and_then(|cash| Ok(cash.checked_sub(current.wallet())?))
            .map_err(|_| AppError::StorageUnavailable)?;
        let closing = now.amount().saturating_sub(later);
        let signed = |line| by_line.get(&line).copied().unwrap_or_default();
        let size = |line| two_places(signed(line).abs());
        Ok(AccountFlowView {
            start: two_places(closing.saturating_sub(total)),
            income: size(FlowLine::Income),
            everyday: size(FlowLine::Everyday),
            committed: size(FlowLine::Committed),
            card_bills: size(FlowLine::CardBills),
            invested: size(FlowLine::Invested),
            redeemed: size(FlowLine::Redeemed),
            withdrawn: size(FlowLine::Withdrawn),
            own_transfers: two_places(signed(FlowLine::OwnTransfers)),
            end: two_places(closing),
        })
    }

    /// As contas correntes que aparecem em `imported`.
    fn checking_accounts<'a>(
        &self,
        imported: &'a [Transaction],
    ) -> Result<BTreeSet<&'a AccountId>, AppError> {
        let mut ids: BTreeSet<&AccountId> = BTreeSet::new();
        for t in imported {
            if let TransactionSource::Account(id) = t.source() {
                ids.insert(id);
            }
        }
        let mut checking = BTreeSet::new();
        for id in ids {
            let account = self
                .ingestion
                .account_by_id(id)
                .map_err(|_| AppError::StorageUnavailable)?;
            if account.is_some_and(|a| a.kind() == AccountKind::Checking) {
                checking.insert(id);
            }
        }
        Ok(checking)
    }

    /// As compras de cada fatura, por vencimento (MD2).
    fn card_purchases(
        &self,
        imported: &[Transaction],
        month: YearMonth,
        today: Date,
    ) -> Result<Vec<CardPurchasesView>, AppError> {
        let (first, last) = (first_day(month)?, last_day(month)?);
        let end = last.min(today);
        let mut found = Vec::new();
        for card in self
            .ingestion
            .all_cards()
            .map_err(|_| AppError::StorageUnavailable)?
        {
            let mut by_period: BTreeMap<Option<PurchasePeriodView>, Decimal> = BTreeMap::new();
            for t in imported.iter().filter(|t| {
                (first..=end).contains(&t.date())
                    && t.is_expense()
                    && matches!(t.source(), TransactionSource::Card(id) if id == card.card_id())
            }) {
                let period = card
                    .billing_cycle()
                    .map(|cycle| purchase_period(cycle, t.date(), (first, last), today))
                    .transpose()
                    .map_err(|_| AppError::StorageUnavailable)?;
                let total = by_period.entry(period).or_default();
                *total = total.saturating_add(t.amount().amount().abs());
            }
            found.extend(
                by_period
                    .into_iter()
                    .map(|(period, amount)| CardPurchasesView {
                        card_name: card.name().to_owned(),
                        period,
                        amount: two_places(amount),
                    }),
            );
        }
        found
            .sort_by_cached_key(|c| (c.period.as_ref().map(|p| p.due), c.card_name.to_lowercase()));
        Ok(found)
    }

    fn spendable(&self, current: &DailyLimit) -> Result<SpendableView, AppError> {
        let account = current
            .cash_left_this_month()
            .map_err(|_| AppError::StorageUnavailable)?;
        Ok(SpendableView {
            account: two_places(account.amount()),
            cards: self
                .bill_ceilings()?
                .into_iter()
                .map(|c| CardLeftView {
                    card_name: c.card_name,
                    closing: c.closing,
                    left: c.left,
                })
                .collect(),
        })
    }

    /// Os gastos do mês com o dia de cada um. Um gasto que o Ingestion não
    /// tem fica de fora: o dia dele é desconhecido (VS1).
    pub(crate) fn dated_expenses(&self, month: YearMonth) -> Result<Vec<DatedExpense>, AppError> {
        let mut dated = Vec::new();
        for category in self.all_categories()? {
            for expense in category.expenses_in(month) {
                if let Some(source) = self.expense_source(&expense)? {
                    dated.push(DatedExpense {
                        date: source.date,
                        amount: expense.amount.amount(),
                        transaction_id: match expense.source {
                            ExpenseRef::Transaction(id) => Some(id),
                            ExpenseRef::CashExpense(_) => None,
                        },
                    });
                }
            }
        }
        Ok(dated)
    }
}

/// O período da fatura de `purchase`, cortado pelo mês mostrado (MD5).
fn purchase_period(
    cycle: BillingCycle,
    purchase: Date,
    (month_start, month_end): (Date, Date),
    today: Date,
) -> Result<PurchasePeriodView, IngestionError> {
    let bill = cycle.bill_of(purchase)?;
    let eve = bill
        .closing
        .previous_day()
        .ok_or(IngestionError::Overflow)?;
    let last = eve.min(month_end);
    Ok(PurchasePeriodView {
        first: cycle.last_closing(purchase)?.max(month_start),
        last: (last < today).then_some(last),
        due: bill.due,
    })
}

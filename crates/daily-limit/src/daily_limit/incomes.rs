//! As receitas esperadas e o reconhecimento do depósito de cada uma (G4).

use rust_decimal::Decimal;
use time::{Date, OffsetDateTime};

use super::{
    DailyLimit, DailyLimitError, ExpectedIncome, MAX_KEYWORD_LEN, MAX_TEXT_LEN, Result,
    validate_text,
};
use crate::ExpectedIncomeId;
use crate::inbound::TransactionImported;
use crate::money::Money;

/// G4: tolerância de valor (5%) e de data (5 dias) ao reconhecer uma receita.
const MATCH_AMOUNT_TOLERANCE: Decimal = Decimal::from_parts(5, 0, 0, false, 2);

const MATCH_DAY_TOLERANCE: u8 = 5;

impl DailyLimit {
    /// Todas as receitas esperadas, com os ids, só para leitura (AP5).
    pub fn expected_incomes(
        &self,
    ) -> impl Iterator<Item = (&ExpectedIncomeId, &ExpectedIncome)> + '_ {
        self.expected_incomes.iter()
    }

    pub fn expected_income(&self, id: &ExpectedIncomeId) -> Option<&ExpectedIncome> {
        self.expected_incomes.get(id)
    }

    /// O dia dela passou, e ela não caiu: fica fora do limite até cair (PD2).
    pub fn is_income_overdue(&self, income: &ExpectedIncome) -> bool {
        !income.received && income.day < self.today.day()
    }

    /// RegisterExpectedIncome (D6).
    pub fn register_expected_income(
        &mut self,
        id: ExpectedIncomeId,
        description: &str,
        amount: Money,
        day: u8,
        match_keyword: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.check_currency(amount)?;
        if !amount.is_positive() {
            return Err(DailyLimitError::NonPositiveAmount);
        }
        if !(1..=31).contains(&day) {
            return Err(DailyLimitError::InvalidDueDay);
        }
        validate_text(description, MAX_TEXT_LEN)?;
        let keyword = match match_keyword.map(str::trim) {
            None | Some("") => None,
            Some(k) => {
                validate_text(k, MAX_KEYWORD_LEN)?;
                Some(k.to_uppercase())
            }
        };
        self.transact(|dl| {
            let current = dl.expected_incomes.get(&id);
            let (received, received_by) =
                current.map_or((false, None), |e| (e.received, e.received_by.clone()));
            let (received_amount, received_day) =
                current.map_or((None, None), |e| (e.received_amount, e.received_day));
            dl.expected_incomes.insert(
                id,
                ExpectedIncome {
                    description: description.trim().to_owned(),
                    amount,
                    day,
                    keyword,
                    received,
                    received_by,
                    received_amount,
                    received_day,
                    // O valor digitado vira a referência (SL3).
                    previous_received: None,
                },
            );
            dl.recalculate(now)
        })
    }

    /// RemoveExpectedIncome (D6).
    pub fn remove_expected_income(
        &mut self,
        id: &ExpectedIncomeId,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.transact(|dl| {
            dl.expected_incomes.remove(id);
            dl.recalculate(now)
        })
    }

    /// Marca à mão uma receita esperada como recebida (D6).
    pub fn mark_expected_income_received(
        &mut self,
        id: ExpectedIncomeId,
        now: OffsetDateTime,
    ) -> Result<()> {
        self.transact(|dl| {
            let income = dl
                .expected_incomes
                .get_mut(&id)
                .ok_or(DailyLimitError::UnknownExpectedIncome)?;
            income.received = true;
            dl.recalculate(now)
        })
    }

    /// Procura, entre as transações do mês já importadas, o depósito da
    /// receita (IR2). Só essa receita pode ser marcada; vence a primeira
    /// transação por data que casa com ela.
    pub fn recognize_imported_income(
        &mut self,
        id: &ExpectedIncomeId,
        mut imported: Vec<TransactionImported>,
        now: OffsetDateTime,
    ) -> Result<()> {
        let income = self
            .expected_incomes
            .get(id)
            .ok_or(DailyLimitError::UnknownExpectedIncome)?;
        if income.received {
            return Ok(());
        }
        imported.sort_by(|a, b| (a.date, &a.transaction_id).cmp(&(b.date, &b.transaction_id)));
        let found = imported.into_iter().find(|tx| {
            tx.amount.currency() == self.currency
                && tx.amount.is_positive()
                && !tx.is_internal_transfer
                && !tx.is_cash_withdrawal
                && self.matching_income(tx).as_ref() == Some(id)
        });
        let Some(tx) = found else {
            return Ok(());
        };
        self.transact(|dl| {
            dl.receive(id, &tx);
            dl.recalculate(now)
        })
    }

    pub(super) fn receive(&mut self, id: &ExpectedIncomeId, tx: &TransactionImported) {
        if let Some(income) = self.expected_incomes.get_mut(id) {
            income.received = true;
            income.received_by = Some(tx.transaction_id.clone());
            income.received_amount = Some(tx.amount);
            income.received_day = Some(tx.date.day());
        }
    }

    /// G4: palavra-chave na descrição ou no nome da contraparte (CP3) tem
    /// prioridade; senão, valor a ±5% e data a até 5 dias. Mais de uma
    /// candidata: nenhuma é marcada.
    pub(super) fn matching_income(&self, tx: &TransactionImported) -> Option<ExpectedIncomeId> {
        // Só depósitos do mês (IR4), e cada um marca uma receita só (IR3).
        if !self.month.contains(tx.date)
            || self
                .expected_incomes
                .values()
                .any(|i| i.received_by.as_ref() == Some(&tx.transaction_id))
        {
            return None;
        }
        let pending = || self.expected_incomes.iter().filter(|(_, i)| !i.received);

        let by_keyword: Vec<_> = pending()
            .filter(|(_, i)| i.keyword.as_deref().is_some_and(|k| tx.mentions(k)))
            .map(|(id, _)| id.clone())
            .collect();
        let candidates = if by_keyword.is_empty() {
            pending()
                .filter(|(_, i)| self.close_in_amount_and_day(i, tx))
                .map(|(id, _)| id.clone())
                .collect()
        } else {
            by_keyword
        };
        self.closest_day(candidates, tx.date)
    }

    /// Entre vários candidatos, o de dia previsto mais próximo da data, se só
    /// um for o mais próximo (IR1).
    fn closest_day(
        &self,
        candidates: Vec<ExpectedIncomeId>,
        date: Date,
    ) -> Option<ExpectedIncomeId> {
        let distance = |id: &ExpectedIncomeId| {
            let day = self
                .expected_incomes
                .get(id)?
                .day
                .min(self.month.last_day());
            Some(date.day().abs_diff(day))
        };
        let mut ranked: Vec<(u8, ExpectedIncomeId)> = candidates
            .into_iter()
            .filter_map(|id| Some((distance(&id)?, id)))
            .collect();
        ranked.sort();
        match ranked.as_slice() {
            [(_, only)] => Some(only.clone()),
            [(first, best), (second, _), ..] if first < second => Some(best.clone()),
            _ => None,
        }
    }

    fn close_in_amount_and_day(&self, income: &ExpectedIncome, tx: &TransactionImported) -> bool {
        let expected = income.amount.amount();
        let tolerance = expected.checked_mul(MATCH_AMOUNT_TOLERANCE);
        let diff = tx.amount.amount().checked_sub(expected).map(|d| d.abs());
        let amount_ok = matches!((diff, tolerance), (Some(d), Some(t)) if d <= t);

        let expected_day = income.day.min(self.month.last_day());
        let day_ok = self.month.contains(tx.date)
            && tx.date.day().abs_diff(expected_day) <= MATCH_DAY_TOLERANCE;
        amount_ok && day_ok
    }
}

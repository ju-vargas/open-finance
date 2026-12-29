//! Salário pelo nome da empresa: a busca nos depósitos já importados e o
//! cadastro das partes como receitas esperadas (SL1).

use daily_limit::{ExpectedIncomeId, Money, income_deposits};
use rust_decimal::Decimal;
use serde::Serialize;
use time::Duration;

use crate::app::{App, AppError};
use crate::clock::Clock;
use crate::entries::income_error;
use crate::months::CURRENCY;
use crate::translate::imported_transaction;

/// Até onde a busca olha, como a sincronização (SL2).
const SEARCH_WINDOW_DAYS: i64 = 90;
/// O tamanho da palavra-chave (G11).
const MAX_NAME_LEN: usize = 64;
/// Mais que isso não é um salário em partes.
const MAX_PARTS: usize = 4;

/// Um depósito achado pelo nome, como a prévia o mostra. Sem `Debug`: dados
/// pessoais.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct SalaryDepositView {
    /// `AAAA-MM-DD`.
    pub date: String,
    /// Em reais, com 2 casas.
    pub amount: String,
    pub day: u8,
}

/// Uma parte confirmada na prévia.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SalaryPart {
    pub amount: Decimal,
    pub day: u8,
}

fn valid_name(name: &str) -> Result<String, AppError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_LEN || name.chars().any(char::is_control)
    {
        return Err(AppError::InvalidIncome);
    }
    Ok(name.to_uppercase())
}

impl<C: Clock> App<C> {
    /// Os depósitos com o nome da empresa no mês de referência (SL1).
    pub fn find_salary_deposits(&self, name: &str) -> Result<Vec<SalaryDepositView>, AppError> {
        let name = valid_name(name)?;
        let today = self.clock.today();
        let from = today
            .checked_sub(Duration::days(SEARCH_WINDOW_DAYS))
            .ok_or(AppError::StorageUnavailable)?;
        let imported: Vec<_> = self
            .ingestion
            .transactions_between(from, today)
            .map_err(|_| AppError::StorageUnavailable)?
            .iter()
            .filter_map(imported_transaction)
            .collect();
        let currency = Money::new(Decimal::ZERO, CURRENCY)
            .map_err(|_| AppError::StorageUnavailable)?
            .currency();
        Ok(income_deposits(&name, &imported, today, currency)
            .into_iter()
            .map(|t| SalaryDepositView {
                date: format!(
                    "{:04}-{:02}-{:02}",
                    t.date.year(),
                    u8::from(t.date.month()),
                    t.date.day()
                ),
                amount: format!("{:.2}", t.amount.amount()),
                day: t.date.day(),
            })
            .collect())
    }

    /// Cada parte vira uma receita esperada com o nome como palavra-chave,
    /// numa gravação só, no lugar das que já tinham esse nome, e o depósito
    /// do mês já importado é procurado (IR2).
    /// Os ids são `id-1`, `id-2`...: repetir o mesmo formulário não duplica.
    pub fn register_salary(
        &self,
        id: &str,
        name: &str,
        parts: &[SalaryPart],
    ) -> Result<(), AppError> {
        let name = valid_name(name)?;
        if parts.is_empty() || parts.len() > MAX_PARTS {
            return Err(AppError::InvalidIncome);
        }
        let mut incomes = Vec::with_capacity(parts.len());
        for (n, part) in (1..).zip(parts) {
            let income_id =
                ExpectedIncomeId::new(&format!("{id}-{n}")).map_err(|_| AppError::InvalidIncome)?;
            let description = if parts.len() == 1 {
                format!("Salário {name}")
            } else {
                format!("Salário {name} (parte {n})")
            };
            let amount = Money::new(part.amount, CURRENCY).map_err(|_| AppError::InvalidIncome)?;
            incomes.push((income_id, description, amount, part.day));
        }
        let now = self.clock.now();
        let imported = self.imported_this_month()?;
        self.change_daily_limit(|dl| {
            // As receitas antigas com o mesmo nome prenderiam os depósitos
            // (IR3) e empatariam com as novas (IR1).
            let same_name: Vec<ExpectedIncomeId> = dl
                .expected_incomes()
                .filter(|(_, i)| i.match_keyword() == Some(name.as_str()))
                .map(|(id, _)| id.clone())
                .collect();
            for old in &same_name {
                dl.remove_expected_income(old, now).map_err(income_error)?;
            }
            for (income_id, description, amount, day) in &incomes {
                dl.register_expected_income(
                    income_id.clone(),
                    description,
                    *amount,
                    *day,
                    Some(&name),
                    now,
                )
                .map_err(income_error)?;
            }
            for (income_id, ..) in &incomes {
                dl.recognize_imported_income(income_id, imported.clone(), now)
                    .map_err(income_error)?;
            }
            Ok(())
        })
    }
}

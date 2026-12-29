//! Value Object **CardBudget**: quanto cabe em cada fatura do cartão sem pesar
//! nos meses seguintes (OC1).

use rust_decimal::Decimal;

use crate::money::{Money, MoneyError};

/// O que se repete todo mês, menos o que não passa pelo cartão.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CardBudget {
    pub income: Money,
    pub fixed_bills: Money,
    pub goal_contributions: Money,
    pub off_card: Money,
}

impl CardBudget {
    /// Negativo se as receitas não pagam nem o que fica fora do cartão.
    pub fn per_bill(&self) -> Result<Money, MoneyError> {
        self.income
            .checked_sub(self.fixed_bills)?
            .checked_sub(self.goal_contributions)?
            .checked_sub(self.off_card)
    }

    /// Quanto ainda cabe numa fatura que já tem `used`. Negativo se passou.
    pub fn room(&self, used: Money) -> Result<Money, MoneyError> {
        self.per_bill()?.checked_sub(used)
    }
}

/// As parcelas de uma compra sem juros: a primeira leva os centavos da divisão.
pub fn split_purchase(amount: Money, installments: u8) -> Result<Vec<Money>, MoneyError> {
    let count = installments.max(1);
    let each = amount.div_floor_cents(Decimal::from(count))?;
    let others = each.checked_mul(Decimal::from(count.saturating_sub(1)))?;
    let mut parts = vec![each; usize::from(count)];
    if let Some(first) = parts.first_mut() {
        *first = amount.checked_sub(others)?;
    }
    Ok(parts)
}

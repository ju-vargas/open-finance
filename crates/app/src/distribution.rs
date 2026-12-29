//! A distribuição do patrimônio (WD2–WD5): o Wealth e os grupos do banco
//! juntos, por classe (WT1–WT3), só para leitura. Nenhum Aggregate muda aqui.

use std::cmp::Ordering;

use goals::{SavingsBoxRepository, SavingsGroup};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;
use wealth::{AssetClass, Wealth, WealthId};

use crate::app::{App, AppError, two_places};
use crate::clock::Clock;
use crate::savings_group_services::SavingsGroupView;
use crate::wealth_link::AssetClassView;

/// A parte de uma caixinha num grupo do banco. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthShareView {
    pub name: String,
    pub amount: String,
    /// Do total do patrimônio, com uma casa: "12.5".
    pub percent: String,
}

/// Como um grupo do banco está dividido. Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthGroupPartView {
    pub id: String,
    pub shares: Vec<WealthShareView>,
    pub outside: String,
    pub outside_percent: String,
    /// Movimentos do banco que esperam a caixinha, no Início. Enquanto
    /// houver, as partes podem não somar o total (WD5).
    pub pending: usize,
}

/// Uma parte do patrimônio: um grupo do banco ou outro investimento.
/// Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthPartView {
    pub name: String,
    /// Vazio para renda fixa e para os grupos.
    pub ticker: String,
    pub value: String,
    pub percent: String,
    /// Presente quando a parte é um grupo do banco ligado.
    pub group: Option<WealthGroupPartView>,
}

/// Os investimentos de um tipo, do maior valor para o menor (WT1). Sem
/// `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthClassView {
    /// `None`: o banco ainda não informou o tipo (AC3).
    pub class: Option<AssetClassView>,
    pub total: String,
    pub percent: String,
    pub parts: Vec<WealthPartView>,
}

/// O total do patrimônio, as classes na ordem fixa da tela (WT1) e a soma
/// das caixinhas manuais, que fica fora do total (WD4). Sem `Debug` (C3).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct WealthDistributionView {
    pub total: String,
    pub classes: Vec<WealthClassView>,
    pub manual_boxes: String,
}

/// A fração do total em pontos percentuais, com uma casa (WD3).
fn percent(amount: Decimal, total: Decimal) -> String {
    let value = amount
        .checked_mul(Decimal::ONE_HUNDRED)
        .and_then(|v| v.checked_div(total))
        .unwrap_or(Decimal::ZERO)
        .round_dp_with_strategy(1, RoundingStrategy::MidpointAwayFromZero);
    format!("{value:.1}")
}

fn amount(text: &str) -> Decimal {
    text.parse().unwrap_or(Decimal::ZERO)
}

/// A ordem das classes na tela (WT1).
const CLASS_ORDER: [Option<AssetClass>; 5] = [
    Some(AssetClass::FixedIncome),
    Some(AssetClass::Stock),
    Some(AssetClass::RealEstateFund),
    Some(AssetClass::Other),
    None,
];

struct Part {
    class: Option<AssetClass>,
    name: String,
    ticker: String,
    value: Decimal,
    group: Option<SavingsGroupView>,
}

fn largest_first(a: &Part, b: &Part) -> Ordering {
    b.value
        .cmp(&a.value)
        .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .then_with(|| a.ticker.cmp(&b.ticker))
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_uppercase() == b.trim().to_uppercase()
}

/// Se a posição, pelo nome, é do grupo (WD2).
fn belongs(asset_name: &str, group_id: &str) -> bool {
    SavingsGroup::id_for(asset_name).is_ok_and(|id| id.as_str() == group_id)
}

/// A classe do grupo inteiro (WT2): a das posições dele, sem contar as que
/// não têm classe. Classes diferentes: outros.
fn class_of_group(w: &Wealth, group_id: &str) -> Option<AssetClass> {
    let positions = w.positions();
    let mut classes = positions
        .iter()
        .filter(|p| belongs(p.asset_name(), group_id))
        .filter_map(|p| p.asset_class());
    let first = classes.next()?;
    if classes.all(|c| c == first) {
        Some(first)
    } else {
        Some(AssetClass::Other)
    }
}

fn part_view(p: Part, total: Decimal) -> WealthPartView {
    WealthPartView {
        percent: percent(p.value, total),
        value: two_places(p.value),
        group: p.group.map(|g| WealthGroupPartView {
            id: g.id,
            shares: g
                .shares
                .into_iter()
                .map(|s| WealthShareView {
                    percent: percent(amount(&s.amount), total),
                    name: s.name,
                    amount: s.amount,
                })
                .collect(),
            pending: g.pending.len(),
            outside_percent: percent(amount(&g.outside), total),
            outside: g.outside,
        }),
        name: p.name,
        ticker: p.ticker,
    }
}

/// As partes, já em ordem, dentro das classes que têm alguma (WT1).
fn by_class(parts: Vec<Part>, total: Decimal) -> Result<Vec<WealthClassView>, AppError> {
    let mut classes = Vec::new();
    let mut left = parts;
    for class in CLASS_ORDER {
        let (inside, others): (Vec<Part>, Vec<Part>) =
            left.into_iter().partition(|p| p.class == class);
        left = others;
        if inside.is_empty() {
            continue;
        }
        let sum = inside
            .iter()
            .try_fold(Decimal::ZERO, |sum, p| sum.checked_add(p.value))
            .ok_or(AppError::StorageUnavailable)?;
        classes.push(WealthClassView {
            class: class.map(AssetClassView::of),
            total: two_places(sum),
            percent: percent(sum, total),
            parts: inside.into_iter().map(|p| part_view(p, total)).collect(),
        });
    }
    Ok(classes)
}

impl<C: Clock> App<C> {
    /// Como o patrimônio está distribuído (WD2). Entrega antes o que estiver
    /// pendente, pela leitura dos grupos.
    pub fn wealth_distribution(&self) -> Result<WealthDistributionView, AppError> {
        let groups = self.savings_groups()?;
        let w = self
            .wealth
            .by_id(&WealthId::single())
            .map_err(|_| AppError::StorageUnavailable)?
            .ok_or(AppError::StorageUnavailable)?;
        let total = w.total().amount();

        let mut parts: Vec<Part> = groups
            .into_iter()
            .filter(|g| amount(&g.total) > Decimal::ZERO)
            .map(|g| Part {
                class: class_of_group(&w, &g.id),
                name: g.name.clone(),
                ticker: String::new(),
                value: amount(&g.total),
                group: Some(g),
            })
            .collect();
        let linked: Vec<String> = parts
            .iter()
            .filter_map(|p| p.group.as_ref().map(|g| g.id.clone()))
            .collect();
        let mut others: Vec<Part> = Vec::new();
        for p in w.positions() {
            // O Wealth já tira as posições de valor zero.
            let value = p.value().amount();
            if linked.iter().any(|id| belongs(p.asset_name(), id)) {
                continue;
            }
            let ticker = p.ticker().trim();
            match others.iter_mut().find(|o| {
                same_name(&o.name, p.asset_name())
                    && o.ticker == ticker
                    && o.class == p.asset_class()
            }) {
                Some(o) => {
                    o.value = o
                        .value
                        .checked_add(value)
                        .ok_or(AppError::StorageUnavailable)?;
                }
                None => others.push(Part {
                    class: p.asset_class(),
                    name: p.asset_name().trim().to_owned(),
                    ticker: ticker.to_owned(),
                    value,
                    group: None,
                }),
            }
        }
        parts.append(&mut others);
        parts.sort_by(largest_first);

        let mut manual = Decimal::ZERO;
        for b in
            SavingsBoxRepository::all(&*self.goals).map_err(|_| AppError::StorageUnavailable)?
        {
            if !b.is_closed() && b.group().is_none() {
                manual = manual
                    .checked_add(b.saved_amount().amount())
                    .ok_or(AppError::StorageUnavailable)?;
            }
        }

        Ok(WealthDistributionView {
            total: two_places(total),
            classes: by_class(parts, total)?,
            manual_boxes: two_places(manual),
        })
    }
}

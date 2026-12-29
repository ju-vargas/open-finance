//! A geometria dos gráficos, em porcentagens do quadro (VS3, VS4, VS7). As
//! contas são em decimal, como o dinheiro, e o resultado vai para o CSS.

use std::str::FromStr;

use app::LimitBreakdownView;
use rust_decimal::Decimal;

const HUNDRED: Decimal = Decimal::ONE_HUNDRED;
/// A largura do mapa quando a altura é 100: perto da proporção na tela.
const MAP_WIDTH: Decimal = Decimal::from_parts(155, 0, 0, false, 0);
/// Folga acima da curva e da meta: 1,12.
const HEADROOM: Decimal = Decimal::from_parts(112, 0, 0, false, 2);
const PLACES: u32 = 3;

// Uma conta que estoura vira zero: só o desenho perde, nunca um valor.
fn add(a: Decimal, b: Decimal) -> Decimal {
    a.checked_add(b).unwrap_or(Decimal::ZERO)
}

fn sub(a: Decimal, b: Decimal) -> Decimal {
    a.checked_sub(b).unwrap_or(Decimal::ZERO)
}

fn mul(a: Decimal, b: Decimal) -> Decimal {
    a.checked_mul(b).unwrap_or(Decimal::ZERO)
}

fn div(a: Decimal, b: Decimal) -> Decimal {
    a.checked_div(b).unwrap_or(Decimal::ZERO)
}

fn sum(values: &[Decimal]) -> Decimal {
    values.iter().fold(Decimal::ZERO, |acc, v| add(acc, *v))
}

fn places(value: Decimal) -> Decimal {
    value.round_dp(PLACES).normalize()
}

/// Um valor de uma view; o que não é número vale zero no desenho.
pub fn number(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap_or(Decimal::ZERO)
}

/// Quanto `value` é de `total`, de 0 a 100.
pub fn share(value: Decimal, total: Decimal) -> Decimal {
    places(mul(div(value, total), HUNDRED).clamp(Decimal::ZERO, HUNDRED))
}

/// "36,8%", com uma casa.
pub fn percent_label(value: Decimal, total: Decimal) -> String {
    let percent = mul(div(value, total), HUNDRED).round_dp(1);
    format!("{percent:.1}%").replace('.', ",")
}

// ---------- o mapa de categorias (VS4) ----------

/// Um bloco do mapa. `index` é a posição do valor na entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub index: usize,
    pub left: Decimal,
    pub top: Decimal,
    pub width: Decimal,
    pub height: Decimal,
}

/// A pior proporção de uma fileira encostada num lado de tamanho `side`.
fn worst_ratio(row: &[(usize, Decimal)], side: Decimal) -> Decimal {
    let total = row.iter().fold(Decimal::ZERO, |acc, (_, v)| add(acc, *v));
    let depth = div(total, side);
    row.iter()
        .map(|(_, area)| {
            let length = div(*area, depth);
            div(length, depth).max(div(depth, length))
        })
        .max()
        .unwrap_or(Decimal::ZERO)
}

/// Treemap quadrado ("squarified"): blocos com área proporcional ao valor,
/// o mais perto possível de quadrados. Valores zerados ou negativos ficam
/// de fora.
pub fn treemap(values: &[Decimal]) -> Vec<Tile> {
    let positive: Vec<(usize, Decimal)> = values
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, v)| *v > Decimal::ZERO)
        .collect();
    let total = positive
        .iter()
        .fold(Decimal::ZERO, |acc, (_, v)| add(acc, *v));
    let canvas = mul(MAP_WIDTH, HUNDRED);
    let mut areas: Vec<(usize, Decimal)> = positive
        .into_iter()
        .map(|(i, v)| (i, mul(div(v, total), canvas)))
        .collect();
    areas.sort_by_key(|(_, area)| std::cmp::Reverse(*area));

    let mut tiles = Vec::with_capacity(areas.len());
    let (mut x, mut y, mut w, mut h) = (Decimal::ZERO, Decimal::ZERO, MAP_WIDTH, HUNDRED);
    let mut rest = areas.as_slice();
    while !rest.is_empty() {
        let side = w.min(h);
        let mut count = 1;
        let mut best = Decimal::MAX;
        for n in 1..=rest.len() {
            let ratio = worst_ratio(rest.get(..n).unwrap_or_default(), side);
            if ratio > best {
                break;
            }
            best = ratio;
            count = n;
        }
        let (row, next) = rest.split_at_checked(count).unwrap_or((rest, &[]));
        let depth = div(
            row.iter().fold(Decimal::ZERO, |acc, (_, v)| add(acc, *v)),
            side,
        );
        let mut offset = Decimal::ZERO;
        for (index, area) in row {
            let length = div(*area, depth);
            let (left, top, width, height) = if w >= h {
                (x, add(y, offset), depth, length)
            } else {
                (add(x, offset), y, length, depth)
            };
            tiles.push(Tile {
                index: *index,
                left: share(left, MAP_WIDTH),
                top: share(top, HUNDRED),
                width: share(width, MAP_WIDTH),
                height: share(height, HUNDRED),
            });
            offset = add(offset, length);
        }
        if w >= h {
            x = add(x, depth);
            w = sub(w, depth);
        } else {
            y = add(y, depth);
            h = sub(h, depth);
        }
        rest = next;
    }
    tiles
}

// ---------- a conta do limite (VS7) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub left: Decimal,
    pub width: Decimal,
}

/// As barras do "Como esse valor é calculado", na ordem das linhas: cada uma
/// começa onde a anterior terminou. Com valores negativos, o zero anda para
/// dentro da faixa.
pub fn fall_bars(view: &LimitBreakdownView) -> Vec<Bar> {
    let zero = Decimal::ZERO;
    let base = number(&view.day_base);
    let with_income = add(base, number(&view.pending_income));
    let after_cards = sub(with_income, view.card_bills.as_deref().map_or(zero, number));
    let after_bills = sub(after_cards, number(&view.pending_fixed_bills));
    let rest = sub(after_bills, number(&view.pending_goal_contributions));
    let limit = number(&view.today_limit);
    let stops = [
        zero,
        base,
        with_income,
        after_cards,
        after_bills,
        rest,
        limit,
    ];
    let low = stops.into_iter().min().unwrap_or(zero);
    let high = stops.into_iter().max().unwrap_or(zero);
    let range = sub(high, low);
    let bar = |a: Decimal, b: Decimal| Bar {
        left: share(sub(a.min(b), low), range),
        width: share(sub(a.max(b), a.min(b)), range),
    };
    let mut bars = vec![
        bar(zero, base),
        bar(base, with_income),
        bar(after_cards, with_income),
        bar(after_bills, after_cards),
        bar(rest, after_bills),
        bar(zero, rest),
        bar(zero, limit),
    ];
    if view.card_bills.is_none() {
        bars.remove(2);
    }
    bars
}

// ---------- a curva da aposentadoria (VS3) ----------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurvePoint {
    pub age: u8,
    pub left: Decimal,
    /// A partir do topo.
    pub top: Decimal,
    /// O saldo, como veio da view.
    pub balance: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    pub points: Vec<CurvePoint>,
    pub target_top: Decimal,
}

/// Os saldos ano a ano a partir de `first_age`, no mesmo quadro da meta.
/// `None` com menos de dois pontos: não há o que ligar.
pub fn curve(first_age: u8, balances: &[String], target: &str) -> Option<Curve> {
    let steps = balances.len().checked_sub(1).filter(|n| *n > 0)?;
    let steps = Decimal::from(steps);
    let target = number(target);
    let highest = balances
        .iter()
        .map(|b| number(b))
        .fold(target, Decimal::max);
    let scale = mul(highest, HEADROOM);
    let top = |value: Decimal| sub(HUNDRED, share(value, scale));
    let points = balances
        .iter()
        .enumerate()
        .map(|(i, balance)| CurvePoint {
            age: first_age.saturating_add(u8::try_from(i).unwrap_or(u8::MAX)),
            left: share(Decimal::from(i), steps),
            top: top(number(balance)),
            balance: balance.clone(),
        })
        .collect();
    Some(Curve {
        points,
        target_top: top(target),
    })
}

impl Curve {
    /// Os pontos de um `polyline`.
    pub fn line(&self) -> String {
        self.points
            .iter()
            .map(|p| format!("{},{}", p.left, p.top))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Os pontos do `polygon` embaixo da linha.
    pub fn area(&self) -> String {
        format!("0,100 {} 100,100", self.line())
    }

    /// As idades escritas embaixo: a primeira, a última e múltiplos de 5, 10
    /// ou 20 longe das duas pontas.
    pub fn labels(&self) -> Vec<&CurvePoint> {
        let last = self.points.len().saturating_sub(1);
        let step: u8 = match last {
            0..=35 => 5,
            36..=70 => 10,
            _ => 20,
        };
        let margin = usize::from(step).div_ceil(2);
        self.points
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                *i == 0
                    || *i == last
                    || (p.age.is_multiple_of(step)
                        && *i >= margin
                        && last.saturating_sub(*i) >= margin)
            })
            .map(|(_, p)| p)
            .collect()
    }
}

pub fn total(values: impl IntoIterator<Item = Decimal>) -> Decimal {
    sum(&values.into_iter().collect::<Vec<_>>())
}

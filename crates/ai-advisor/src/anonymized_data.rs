//! Anonymized Data: o texto de cada pedido, montado só com números já
//! agregados (AI1–AI4). Nenhum nome nem texto livre entra aqui; o único
//! texto aceito é o ticker no formato da B3.

use std::collections::BTreeMap;

use rust_decimal::{Decimal, RoundingStrategy};
use time::Date;

use crate::{AnalysisRequestError, AnalysisType, LegendEntry, LocalNames};

/// Uma caixinha, sem o nome (AI2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavingsBoxFigures {
    pub goal: Decimal,
    pub saved: Decimal,
    pub deadline: Date,
    pub monthly_contribution: Decimal,
}

/// Uma conta fixa, sem a descrição (AI2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedBillFigures {
    pub amount: Decimal,
    pub day: Option<u8>,
}

/// As respostas e o resultado do plano de aposentadoria. Percentuais em
/// pontos (4 = 4%).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetirementFigures {
    pub current_age: u8,
    pub retirement_age: u8,
    pub desired_monthly_income: Decimal,
    pub monthly_contribution: Decimal,
    pub annual_real_return: Decimal,
    pub withdrawal_rate: Decimal,
    pub target_amount: Decimal,
    pub projected_amount: Decimal,
    pub reaches_target: bool,
}

/// Uma posição, sem o nome do ativo. O ticker só aparece se tiver o formato
/// da B3; senão a posição conta como "outros ativos" (AI1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionFigures {
    pub ticker: Option<String>,
    pub value: Decimal,
}

/// O que cada tipo de pedido recebe (AI4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisData {
    LongTermPlans {
        reference_month: Date,
        wealth_total: Decimal,
        retirement: Option<RetirementFigures>,
        savings_boxes: Vec<SavingsBoxFigures>,
    },
    SavingsBoxBudget {
        reference_month: Date,
        savings_boxes: Vec<SavingsBoxFigures>,
        fixed_bills: Vec<FixedBillFigures>,
    },
    StockResearch {
        positions: Vec<PositionFigures>,
    },
}

impl AnalysisData {
    pub fn analysis_type(&self) -> AnalysisType {
        match self {
            Self::LongTermPlans { .. } => AnalysisType::LongTermPlans,
            Self::SavingsBoxBudget { .. } => AnalysisType::SavingsBoxBudget,
            Self::StockResearch { .. } => AnalysisType::StockResearch,
        }
    }

    /// Junta os rótulos aos nomes, na mesma ordem (AI9). Uma lista de nomes
    /// vazia não dá legenda; senão tem o tamanho da lista de números.
    pub(crate) fn legend(
        &self,
        names: &LocalNames,
    ) -> Result<Vec<LegendEntry>, AnalysisRequestError> {
        let (boxes, bills) = match self {
            Self::LongTermPlans { savings_boxes, .. } => (savings_boxes.len(), 0),
            Self::SavingsBoxBudget {
                savings_boxes,
                fixed_bills,
                ..
            } => (savings_boxes.len(), fixed_bills.len()),
            Self::StockResearch { .. } => (0, 0),
        };
        let mut legend = Vec::new();
        for (list, count, label) in [
            (&names.savings_boxes, boxes, box_label as fn(u32) -> String),
            (&names.fixed_bills, bills, bill_label),
        ] {
            if list.is_empty() {
                continue;
            }
            if list.len() != count {
                return Err(AnalysisRequestError::InvalidLegend);
            }
            for (n, name) in (1u32..).zip(list) {
                legend.push(
                    LegendEntry::new(&label(n), name)
                        .map_err(|_| AnalysisRequestError::InvalidLegend)?,
                );
            }
        }
        Ok(legend)
    }

    /// O texto do pedido, já conferido (AI1).
    pub(crate) fn render(&self) -> Result<String, AnalysisRequestError> {
        let text = match self {
            Self::LongTermPlans {
                reference_month,
                wealth_total,
                retirement,
                savings_boxes,
            } => long_term_plans(*reference_month, *wealth_total, *retirement, savings_boxes)?,
            Self::SavingsBoxBudget {
                reference_month,
                savings_boxes,
                fixed_bills,
            } => savings_box_budget(*reference_month, savings_boxes, fixed_bills)?,
            Self::StockResearch { positions } => stock_research(positions)?,
        };
        if contains_identifier(&text) {
            return Err(AnalysisRequestError::IdentifierInText);
        }
        Ok(text)
    }
}

pub(crate) const ROUNDED_NOTE: &str = "Os valores estão em reais, arredondados para reais inteiros, e os nomes foram trocados por rótulos.";
const IN_PORTUGUESE: &str = "Responda em português.";

pub(crate) fn box_label(n: u32) -> String {
    format!("Caixinha {n}")
}

pub(crate) fn bill_label(n: u32) -> String {
    format!("Conta fixa {n}")
}

fn group_thousands(digits: &str) -> String {
    let count = digits.chars().count();
    let mut out = String::with_capacity(count.saturating_add(count / 3));
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && count.saturating_sub(i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// "R$ 1.235", metade para cima (AI3).
pub(crate) fn reais(value: Decimal) -> String {
    let rounded = value.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    let sign = if rounded.is_sign_negative() && !rounded.is_zero() {
        "-"
    } else {
        ""
    };
    format!(
        "{sign}R$ {}",
        group_thousands(&rounded.abs().trunc().to_string())
    )
}

/// "3,25%" ou "-1,5%", sem zeros à direita.
fn rate(value: Decimal) -> String {
    format!("{}%", value.normalize().to_string().replace('.', ","))
}

/// "73,2%", com 1 casa (AI3).
fn share(value: Decimal) -> String {
    let mut rounded = value.round_dp_with_strategy(1, RoundingStrategy::MidpointAwayFromZero);
    rounded.rescale(1);
    format!("{}%", rounded.to_string().replace('.', ","))
}

pub(crate) fn month(date: Date) -> String {
    format!("{:02}/{}", u8::from(date.month()), date.year())
}

pub(crate) fn boxes_section(boxes: &[SavingsBoxFigures]) -> String {
    if boxes.is_empty() {
        return "Caixinhas: nenhuma.\n".to_owned();
    }
    let mut out = "Caixinhas:\n".to_owned();
    for (n, b) in (1u32..).zip(boxes) {
        out.push_str(&format!(
            "- {}: meta {}, já guardado {}, prazo {}, aporte mensal {}\n",
            box_label(n),
            reais(b.goal),
            reais(b.saved),
            month(b.deadline),
            reais(b.monthly_contribution)
        ));
    }
    out
}

pub(crate) fn retirement_section(retirement: Option<RetirementFigures>) -> String {
    match retirement {
        None => "Plano de aposentadoria: ainda não feito.\n".to_owned(),
        Some(r) => format!(
            "Plano de aposentadoria:
- Idade atual: {} anos
- Idade da aposentadoria: {} anos
- Renda mensal desejada, em reais de hoje: {}
- Aporte mensal planejado: {}
- Rentabilidade real anual esperada: {}
- Taxa de retirada: {}
- Meta: {}
- Valor projetado na aposentadoria: {}
- Atinge a meta: {}
",
            r.current_age,
            r.retirement_age,
            reais(r.desired_monthly_income),
            reais(r.monthly_contribution),
            rate(r.annual_real_return),
            rate(r.withdrawal_rate),
            reais(r.target_amount),
            reais(r.projected_amount),
            if r.reaches_target { "sim" } else { "não" }
        ),
    }
}

fn long_term_plans(
    reference_month: Date,
    wealth_total: Decimal,
    retirement: Option<RetirementFigures>,
    boxes: &[SavingsBoxFigures],
) -> Result<String, AnalysisRequestError> {
    if retirement.is_none() && boxes.is_empty() {
        return Err(AnalysisRequestError::NothingToAnalyze);
    }
    let plan = retirement_section(retirement);
    Ok(format!(
        "Quero uma análise dos meus planos financeiros de longo prazo. {ROUNDED_NOTE}

Mês de referência: {}
Patrimônio investido: {}

{plan}
{}
Analise se esses planos são realistas, aponte riscos e sugira ajustes. {IN_PORTUGUESE}",
        month(reference_month),
        reais(wealth_total),
        boxes_section(boxes)
    ))
}

pub(crate) fn bills_section(bills: &[FixedBillFigures]) -> String {
    if bills.is_empty() {
        "Contas fixas por mês: nenhuma.\n".to_owned()
    } else {
        let mut out = "Contas fixas por mês:\n".to_owned();
        for (n, b) in (1u32..).zip(bills) {
            out.push_str(&format!("- {}: {}", bill_label(n), reais(b.amount)));
            if let Some(day) = b.day {
                out.push_str(&format!(", por volta do dia {day}"));
            }
            out.push('\n');
        }
        out
    }
}

fn savings_box_budget(
    reference_month: Date,
    boxes: &[SavingsBoxFigures],
    bills: &[FixedBillFigures],
) -> Result<String, AnalysisRequestError> {
    if boxes.is_empty() {
        return Err(AnalysisRequestError::NothingToAnalyze);
    }
    let bills_section = bills_section(bills);
    Ok(format!(
        "Quero uma sugestão de orçamento para as minhas caixinhas. {ROUNDED_NOTE}

Mês de referência: {}

{}
{bills_section}
Sugira quanto aportar por mês em cada caixinha, considerando as contas fixas, e diga se algum prazo parece apertado. {IN_PORTUGUESE}",
        month(reference_month),
        boxes_section(boxes)
    ))
}

/// 4 letras e 1 ou 2 dígitos, como PETR4, BOVA11 ou AAPL34 (AI1).
fn b3_ticker(raw: &str) -> Option<&str> {
    let raw = raw.trim();
    let (letters, digits) = raw.split_at_checked(4)?;
    let ok = letters.chars().all(|c| c.is_ascii_uppercase())
        && (1..=2).contains(&digits.len())
        && digits.chars().all(|c| c.is_ascii_digit());
    ok.then_some(raw)
}

/// As linhas das ações e a parte dos outros ativos, em porcentagem (AI3).
/// `NothingToAnalyze` sem nenhuma ação com ticker válido.
pub(crate) fn portfolio(
    positions: &[PositionFigures],
) -> Result<(String, String), AnalysisRequestError> {
    let overflow = AnalysisRequestError::Overflow;
    let mut total = Decimal::ZERO;
    let mut by_ticker: BTreeMap<&str, Decimal> = BTreeMap::new();
    for p in positions {
        total = total.checked_add(p.value).ok_or(overflow)?;
        if let Some(ticker) = p.ticker.as_deref().and_then(b3_ticker) {
            let entry = by_ticker.entry(ticker).or_insert(Decimal::ZERO);
            *entry = entry.checked_add(p.value).ok_or(overflow)?;
        }
    }
    by_ticker.retain(|_, value| *value > Decimal::ZERO);
    if by_ticker.is_empty() || total <= Decimal::ZERO {
        return Err(AnalysisRequestError::NothingToAnalyze);
    }
    let percent = |value: Decimal| {
        value
            .checked_mul(Decimal::ONE_HUNDRED)
            .and_then(|v| v.checked_div(total))
            .ok_or(overflow)
    };
    let mut stocks: Vec<(&str, Decimal)> = by_ticker.into_iter().collect();
    // Maior primeiro; o BTreeMap já deixou os empates na ordem do ticker.
    stocks.sort_by_key(|s| std::cmp::Reverse(s.1));
    let mut in_stocks = Decimal::ZERO;
    let mut lines = String::new();
    for (ticker, value) in &stocks {
        in_stocks = in_stocks.checked_add(*value).ok_or(overflow)?;
        lines.push_str(&format!("- {ticker}: {}\n", share(percent(*value)?)));
    }
    let others = total.checked_sub(in_stocks).ok_or(overflow)?;
    Ok((lines, share(percent(others)?)))
}

fn stock_research(positions: &[PositionFigures]) -> Result<String, AnalysisRequestError> {
    let (lines, others) = portfolio(positions)?;
    Ok(format!(
        "Quero informações sobre as ações da minha carteira. A carteira está em porcentagem do patrimônio investido, sem valores.

Ações:
{lines}
Renda fixa e outros ativos: {others}

Pesquise informações recentes sobre cada ação listada (o que a empresa ou o fundo faz, resultados, notícias e riscos) e comente a concentração da carteira. {IN_PORTUGUESE}"
    ))
}

// ---------- a conferência do texto (AI1) ----------

/// `d` é um dígito, `h` um dígito hexadecimal; o resto é literal.
const IDENTIFIER_SHAPES: [&str; 3] = [
    "ddd.ddd.ddd-dd",
    "dd.ddd.ddd/dddd-dd",
    "hhhhhhhh-hhhh-hhhh-hhhh-hhhhhhhhhhhh",
];
const MAX_DIGIT_RUN: usize = 8;

fn matches_shape(text: &[char], shape: &str) -> bool {
    let mut chars = text.iter();
    shape.chars().all(|s| {
        chars.next().is_some_and(|c| match s {
            'd' => c.is_ascii_digit(),
            'h' => c.is_ascii_hexdigit(),
            literal => *c == literal,
        })
    })
}

/// O texto tem um CPF ou CNPJ formatado, um UUID ou 9 dígitos seguidos.
pub fn contains_identifier(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut run = 0usize;
    for (i, c) in chars.iter().enumerate() {
        run = if c.is_ascii_digit() {
            run.saturating_add(1)
        } else {
            0
        };
        if run > MAX_DIGIT_RUN {
            return true;
        }
        let rest = chars.get(i..).unwrap_or_default();
        if IDENTIFIER_SHAPES
            .iter()
            .any(|shape| matches_shape(rest, shape))
        {
            return true;
        }
    }
    false
}

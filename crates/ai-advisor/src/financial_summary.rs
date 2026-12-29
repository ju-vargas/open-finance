//! O resumo que abre uma conversa (CC3): os mesmos números arredondados e
//! rótulos dos pedidos (AI1–AI4), mais o limite do dia e as categorias.

use rust_decimal::Decimal;
use time::Date;

use crate::anonymized_data::{
    ROUNDED_NOTE, bill_label, bills_section, box_label, boxes_section, month, portfolio, reais,
    retirement_section,
};
use crate::known_categories::known_category;
use crate::{
    AnalysisRequestError, ConversationError, FixedBillFigures, LegendEntry, PositionFigures,
    RetirementFigures, SavingsBoxFigures, contains_identifier,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitFigures {
    pub limit: Decimal,
    pub spent: Decimal,
    pub remaining_days: u32,
}

/// Uma categoria. O nome só sai se for conhecido; senão vira rótulo (CC3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryFigures {
    pub name: String,
    /// Um total por mês do resumo, na mesma ordem.
    pub totals: Vec<Decimal>,
    pub average: Option<Decimal>,
    pub above_average: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinancialSummary {
    pub today: Date,
    pub limit: LimitFigures,
    /// Os meses dos totais, do mais antigo para o atual.
    pub months: Vec<Date>,
    pub categories: Vec<CategoryFigures>,
    pub savings_boxes: Vec<SavingsBoxFigures>,
    pub fixed_bills: Vec<FixedBillFigures>,
    pub wealth_total: Decimal,
    pub positions: Vec<PositionFigures>,
    pub retirement: Option<RetirementFigures>,
}

/// Os nomes, na mesma ordem dos números; vão só para a legenda.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SummaryNames {
    pub savings_boxes: Vec<String>,
    pub fixed_bills: Vec<String>,
}

fn entry(label: &str, name: &str) -> Result<LegendEntry, ConversationError> {
    LegendEntry::new(label, name).map_err(|_| ConversationError::InvalidSummary)
}

impl FinancialSummary {
    /// O texto, já conferido, e a legenda local.
    pub(crate) fn render(
        &self,
        names: &SummaryNames,
    ) -> Result<(String, Vec<LegendEntry>), ConversationError> {
        let invalid = ConversationError::InvalidSummary;
        if names.savings_boxes.len() != self.savings_boxes.len()
            || names.fixed_bills.len() != self.fixed_bills.len()
            || self
                .categories
                .iter()
                .any(|c| c.totals.len() != self.months.len())
        {
            return Err(invalid);
        }
        let mut legend = Vec::new();
        for (n, name) in (1u32..).zip(&names.savings_boxes) {
            legend.push(entry(&box_label(n), name)?);
        }
        for (n, name) in (1u32..).zip(&names.fixed_bills) {
            legend.push(entry(&bill_label(n), name)?);
        }
        let categories = self.categories_section(&mut legend)?;
        let stocks = match portfolio(&self.positions) {
            Ok((lines, others)) => format!(
                "Ações, em porcentagem do patrimônio investido:\n{lines}- renda fixa e outros ativos: {others}\n"
            ),
            Err(AnalysisRequestError::NothingToAnalyze) => "Ações: nenhuma.\n".to_owned(),
            Err(_) => return Err(invalid),
        };
        let text = format!(
            "Resumo das minhas finanças em {:02}/{}. {ROUNDED_NOTE}

Limite de gasto de hoje: {}
Já gasto hoje: {}
Dias até o fim do mês, contando hoje: {}

{categories}
{}
{}
Patrimônio investido: {}
{stocks}
{}",
            self.today.day(),
            month(self.today),
            reais(self.limit.limit),
            reais(self.limit.spent),
            self.limit.remaining_days,
            boxes_section(&self.savings_boxes),
            bills_section(&self.fixed_bills),
            reais(self.wealth_total),
            retirement_section(self.retirement),
        );
        if contains_identifier(&text) {
            return Err(invalid);
        }
        Ok((text, legend))
    }

    fn categories_section(
        &self,
        legend: &mut Vec<LegendEntry>,
    ) -> Result<String, ConversationError> {
        if self.categories.is_empty() {
            return Ok("Gastos por categoria: nenhum.\n".to_owned());
        }
        let mut out =
            "Gastos por categoria e mês (o mês atual ainda não acabou; a média é a dos meses anteriores):\n"
                .to_owned();
        let mut unknown = 0u32;
        for c in &self.categories {
            let label = match known_category(&c.name) {
                Some(known) => known.to_owned(),
                None => {
                    unknown = unknown.saturating_add(1);
                    let label = format!("Categoria {unknown}");
                    legend.push(entry(&label, &c.name)?);
                    label
                }
            };
            let totals: Vec<String> = self
                .months
                .iter()
                .zip(&c.totals)
                .map(|(m, total)| format!("{} {}", month(*m), reais(*total)))
                .collect();
            out.push_str(&format!("- {label}: {}", totals.join(", ")));
            match c.average {
                Some(average) => out.push_str(&format!("; média {}", reais(average))),
                None => out.push_str("; sem média ainda"),
            }
            if c.above_average {
                out.push_str("; acima do normal");
            }
            out.push('\n');
        }
        Ok(out)
    }
}

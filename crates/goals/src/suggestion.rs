//! Sugestão de contas fixas (G6, SG1–SG7). Serviço de domínio: só lê. A
//! conta só nasce quando o usuário a cadastra (`RegisterFixedBill`).

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use time::Date;

use crate::recognition::belongs_to_bill;
use crate::text::{MAX_KEYWORD_LEN, MAX_TEXT_LEN};
use crate::{FixedBill, Money, TransactionToMatch, YearMonth};

/// ±10% do valor da referência (G6).
const AMOUNT_TOLERANCE: Decimal = Decimal::from_parts(10, 0, 0, false, 2);
/// Até 5 dias do dia da referência (G6).
const DAY_TOLERANCE: u8 = 5;
const MIN_MONTHS: usize = 3;
/// O mês atual e os 5 anteriores (SG2).
const WINDOW_MONTHS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestedFixedBill {
    /// A descrição normalizada (SG4): identifica a sugestão no descarte.
    pub key: String,
    pub description: String,
    /// Sem sinal.
    pub amount: Money,
    pub day: u8,
    pub match_keyword: Option<String>,
    /// Quantos meses seguidos o padrão aparece.
    pub months: u8,
}

/// Dia 1 do mês de 5 meses atrás (SG2).
pub fn suggestion_window_start(today: Date) -> Option<Date> {
    let mut month = YearMonth::of(today);
    for _ in 1..WINDOW_MONTHS {
        month = month.previous()?;
    }
    Date::from_calendar_date(month.year(), month.month(), 1).ok()
}

pub fn suggest_fixed_bills(
    transactions: &[TransactionToMatch<'_>],
    bills: &[FixedBill],
    today: Date,
) -> Vec<SuggestedFixedBill> {
    let Some(start) = suggestion_window_start(today) else {
        return Vec::new();
    };
    let mut groups: BTreeMap<String, Vec<&TransactionToMatch<'_>>> = BTreeMap::new();
    for tx in transactions
        .iter()
        .filter(|t| t.amount.is_negative() && (start..=today).contains(&t.date))
    {
        if let Some(key) = key_of(tx.description) {
            groups.entry(key).or_default().push(tx);
        }
    }
    let current = YearMonth::of(today);
    let recent = |d: Date| {
        let m = YearMonth::of(d);
        m == current || Some(m) == current.previous()
    };

    let mut suggestions: Vec<SuggestedFixedBill> = groups
        .into_iter()
        .filter_map(|(key, mut group)| {
            group.sort_by(|a, b| (b.date, b.transaction_id).cmp(&(a.date, a.transaction_id)));
            let run = group
                .iter()
                .filter(|a| recent(a.date))
                .map(|a| run_from(a, &group))
                .find(|run| run.len() >= MIN_MONTHS)?;
            let covered = run
                .iter()
                .any(|t| bills.iter().any(|b| belongs_to_bill(t, b)));
            if covered {
                return None;
            }
            let anchor = run.first()?;
            Some(SuggestedFixedBill {
                description: cut(anchor.description.trim(), MAX_TEXT_LEN),
                amount: anchor.amount.abs(),
                day: anchor.date.day(),
                match_keyword: common_keyword(&run),
                months: u8::try_from(run.len()).ok()?,
                key,
            })
        })
        .collect();
    suggestions.sort_by(|a, b| (b.amount.amount(), &a.key).cmp(&(a.amount.amount(), &b.key)));
    suggestions
}

/// A referência e, para cada mês anterior seguido, uma saída parecida com
/// ela (SG5). O grupo já está dentro da janela.
fn run_from<'a, 'b>(
    anchor: &'b TransactionToMatch<'a>,
    group: &[&'b TransactionToMatch<'a>],
) -> Vec<&'b TransactionToMatch<'a>> {
    let mut run = vec![anchor];
    let mut month = YearMonth::of(anchor.date);
    while let Some(previous) = month.previous() {
        let Some(found) = group
            .iter()
            .find(|t| previous.contains(t.date) && similar(t, anchor))
        else {
            break;
        };
        run.push(found);
        month = previous;
    }
    run
}

fn similar(t: &TransactionToMatch<'_>, anchor: &TransactionToMatch<'_>) -> bool {
    let expected = anchor.amount.abs().amount();
    let diff = t
        .amount
        .abs()
        .amount()
        .checked_sub(expected)
        .map(|d| d.abs());
    let tolerance = expected.checked_mul(AMOUNT_TOLERANCE);
    let amount_ok = matches!((diff, tolerance), (Some(d), Some(t)) if d <= t);
    amount_ok && t.date.day().abs_diff(anchor.date.day()) <= DAY_TOLERANCE
}

/// Maiúsculas, sem acento; números e pontuação viram espaço; espaços
/// seguidos viram um; no máximo 200 caracteres (SG4).
fn key_of(description: &str) -> Option<String> {
    let mut key = String::new();
    for c in description
        .chars()
        .flat_map(char::to_uppercase)
        .map(unaccent)
    {
        if c.is_alphabetic() {
            key.push(c);
        } else if !key.is_empty() && !key.ends_with(' ') {
            key.push(' ');
        }
    }
    let key = cut(key.trim_end(), MAX_TEXT_LEN);
    (!key.is_empty()).then_some(key)
}

fn unaccent(c: char) -> char {
    match c {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ç' => 'C',
        'Ñ' => 'N',
        other => other,
    }
}

fn cut(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// As primeiras palavras comuns a todas as ocorrências, no texto original em
/// maiúsculas, até 64 caracteres. Sempre achada em cada ocorrência (SG6).
fn common_keyword(run: &[&TransactionToMatch<'_>]) -> Option<String> {
    let texts: Vec<String> = run.iter().map(|t| t.description.to_uppercase()).collect();
    let (first, rest) = texts.split_first()?;
    let mut words: Vec<&str> = first.split_whitespace().collect();
    for text in rest {
        let common = words
            .iter()
            .zip(text.split_whitespace())
            .take_while(|(a, b)| **a == *b)
            .count();
        words.truncate(common);
    }
    while !words.is_empty() {
        let keyword = words.join(" ");
        let fits = keyword.chars().count() <= MAX_KEYWORD_LEN
            && !keyword.chars().any(char::is_control)
            && texts.iter().all(|t| t.contains(&keyword));
        if fits {
            return Some(keyword);
        }
        words.pop();
    }
    None
}

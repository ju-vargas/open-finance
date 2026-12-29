//! A troca entre nomes e rótulos (CC3): nomes viram rótulos antes de sair, e
//! rótulos viram nomes só na tela.

use crate::LegendEntry;

/// Um nome menor que isso não identifica nada e trocaria palavras comuns.
const MIN_NAME_CHARS: usize = 3;

/// Minúscula e sem acento, um caractere para um, para manter as posições.
fn fold(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

fn folded(text: &str) -> Vec<char> {
    text.chars().map(fold).collect()
}

/// Troca cada `from` por `to`, só em palavras inteiras, o mais longo
/// primeiro. Com `hold_end`, um `from` no fim do texto fica de fora: o que
/// vem depois ainda pode mudá-lo.
fn replace_words(text: &str, pairs: &[(&str, &str)], hold_end: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let plain: Vec<char> = chars.iter().copied().map(fold).collect();
    let mut pairs: Vec<(Vec<char>, &str)> =
        pairs.iter().map(|(from, to)| (folded(from), *to)).collect();
    pairs.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    let mut after_word = false;
    while let Some(c) = chars.get(at) {
        let rest = plain.get(at..).unwrap_or_default();
        let found = pairs.iter().find(|(from, _)| {
            !after_word
                && rest.starts_with(from)
                && !rest.get(from.len()).is_some_and(|n| n.is_alphanumeric())
        });
        if let Some((from, to)) = found {
            if hold_end && rest.len() == from.len() {
                return out;
            }
            out.push_str(to);
            at = at.saturating_add(from.len().max(1));
            after_word = true;
        } else {
            out.push(*c);
            after_word = c.is_alphanumeric();
            at = at.saturating_add(1);
        }
    }
    out
}

pub(crate) fn names_to_labels(text: &str, legend: &[LegendEntry]) -> String {
    let pairs: Vec<(&str, &str)> = legend
        .iter()
        .map(|e| (e.name().trim(), e.label()))
        .filter(|(name, _)| name.chars().count() >= MIN_NAME_CHARS)
        .collect();
    replace_words(text, &pairs, false)
}

pub(crate) fn labels_to_names(text: &str, legend: &[LegendEntry], hold_end: bool) -> String {
    let pairs: Vec<(&str, &str)> = legend.iter().map(|e| (e.label(), e.name())).collect();
    replace_words(text, &pairs, hold_end)
}

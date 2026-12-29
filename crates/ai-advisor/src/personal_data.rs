//! Os dados pessoais que o usuário pode digitar numa pergunta (CC7): CPF,
//! CNPJ e cartão com separadores, telefone e e-mail. Só vale para a pergunta
//! nova: o que já foi enviado continua sendo lido.

use crate::contains_identifier;

/// O maior trecho entre dois grupos do mesmo número, como em "123 - 456".
const MAX_GAP_CHARS: usize = 3;

/// Dígitos seguidos, com o que há entre eles e o grupo anterior.
#[derive(Default)]
struct DigitGroup {
    gap: String,
    digits: String,
}

impl DigitGroup {
    fn len(&self) -> usize {
        self.digits.len()
    }

    fn follows_by(&self, separators: &str) -> bool {
        !self.gap.is_empty()
            && self.gap.chars().count() <= MAX_GAP_CHARS
            && self.gap.chars().all(|c| separators.contains(c))
    }

    fn is_year(&self) -> bool {
        self.len() == 4 && (self.digits.starts_with("19") || self.digits.starts_with("20"))
    }
}

fn digit_groups(text: &str) -> Vec<DigitGroup> {
    let mut groups = Vec::new();
    let mut current = DigitGroup::default();
    for c in text.chars() {
        if c.is_ascii_digit() {
            current.digits.push(c);
            continue;
        }
        if !current.digits.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
        current.gap.push(if c == '\u{a0}' { ' ' } else { c });
    }
    if !current.digits.is_empty() {
        groups.push(current);
    }
    groups
}

/// Os primeiros grupos têm estes tamanhos e só estes separadores entre eles.
fn has_shape(groups: &[DigitGroup], lengths: &[usize], separators: &str) -> bool {
    groups.len() >= lengths.len()
        && groups.iter().zip(lengths).all(|(g, len)| g.len() == *len)
        && groups
            .iter()
            .take(lengths.len())
            .skip(1)
            .all(|g| g.follows_by(separators))
}

fn starts_with_document(groups: &[DigitGroup]) -> bool {
    has_shape(groups, &[3, 3, 3, 2], " .-/") || has_shape(groups, &[2, 3, 3, 4, 2], " .-/")
}

/// Quatro anos seguidos têm o formato de um cartão, mas não são um.
fn starts_with_card(groups: &[DigitGroup]) -> bool {
    has_shape(groups, &[4, 6, 5], " .-")
        || (has_shape(groups, &[4, 4, 4, 4], " .-")
            && !groups.iter().take(4).all(DigitGroup::is_year))
}

/// Um celular começa com 9. Um fixo tem 8 dígitos, como dois valores ou dois
/// anos: só conta com o DDD antes e com parênteses ou hífen.
fn starts_with_phone(groups: &[DigitGroup]) -> bool {
    match groups {
        [prefix, number, ..]
            if has_shape(groups, &[5, 4], "-") && prefix.digits.starts_with('9')
                || has_shape(groups, &[2, 8], " ()-") && number.gap.contains(')') =>
        {
            true
        }
        [_, prefix, _, ..] if has_shape(groups, &[2, 5, 4], " ().-") => {
            prefix.digits.starts_with('9')
        }
        [first, prefix, number, ..]
            if has_shape(groups, &[1, 4, 4], " .-") || has_shape(groups, &[2, 4, 4], " ()-") =>
        {
            let is_area_code_or_nine = first.len() == 2 || first.digits == "9";
            let is_written_as_phone = prefix.gap.contains(')') || number.gap.contains('-');
            is_area_code_or_nine && is_written_as_phone && !(prefix.is_year() && number.is_year())
        }
        _ => false,
    }
}

/// "nome@dominio.com". "@/caminho" não é um e-mail.
fn contains_email(text: &str) -> bool {
    let is_domain_char = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    text.match_indices(['@', '＠']).any(|(at, sign)| {
        let before = text.get(..at).unwrap_or_default();
        let after = text
            .get(at.saturating_add(sign.len())..)
            .unwrap_or_default();
        let end = after.find(|c| !is_domain_char(c)).unwrap_or(after.len());
        let domain = after.get(..end).unwrap_or_default().trim_end_matches('.');
        before.ends_with(|c: char| c.is_alphanumeric() || "._%+-".contains(c))
            && domain.rsplit_once('.').is_some_and(|(name, tld)| {
                !name.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
            })
    })
}

pub(crate) fn contains_personal_data(text: &str) -> bool {
    let groups = digit_groups(text);
    contains_identifier(text)
        || contains_email(text)
        || (0..groups.len())
            .filter_map(|i| groups.get(i..))
            .any(|g| starts_with_document(g) || starts_with_card(g) || starts_with_phone(g))
}

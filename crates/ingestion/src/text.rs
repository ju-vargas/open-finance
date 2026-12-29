//! Validação e normalização de textos vindos de fora (Pluggy e formulários).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidText;

/// Aceita o texto se não passa de `max` caracteres nem tem caractere de
/// controle; devolve-o sem espaços nas pontas.
pub(crate) fn clean(text: &str, max: usize) -> Result<String, InvalidText> {
    let trimmed = text.trim();
    if trimmed.chars().count() > max || trimmed.chars().any(char::is_control) {
        return Err(InvalidText);
    }
    Ok(trimmed.to_owned())
}

/// Como `clean`, mas recusa texto vazio.
pub(crate) fn required(text: &str, max: usize) -> Result<String, InvalidText> {
    let cleaned = clean(text, max)?;
    if cleaned.is_empty() {
        Err(InvalidText)
    } else {
        Ok(cleaned)
    }
}

const MAX_NOTE_LEN: usize = 100;

pub(crate) fn note(text: &str) -> Result<Option<String>, InvalidText> {
    Ok(Some(clean(text, MAX_NOTE_LEN)?).filter(|n| !n.is_empty()))
}

/// Maiúsculas e espaços repetidos reduzidos a um (formato do hash, I4).
pub(crate) fn for_hash(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

/// Duas categorias são a mesma sem diferenciar maiúsculas, como no Daily Limit.
pub(crate) fn same_category(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Como `for_hash`, e ainda sem acentos: para comparar regras (I3).
pub(crate) fn for_matching(text: &str) -> String {
    for_hash(text).chars().map(strip_accent).collect()
}

fn strip_accent(c: char) -> char {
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

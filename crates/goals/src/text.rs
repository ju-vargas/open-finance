//! Textos digitados pelo usuário: nomes, descrições e palavras-chave (G11).

use crate::GoalsError;

pub(crate) const MAX_TEXT_LEN: usize = 200;
pub(crate) const MAX_KEYWORD_LEN: usize = 64;

pub(crate) fn validated(text: &str, max: usize) -> Result<String, GoalsError> {
    let trimmed = text.trim();
    let ok =
        !trimmed.is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control);
    if ok {
        Ok(trimmed.to_owned())
    } else {
        Err(GoalsError::InvalidText)
    }
}

/// Palavra-chave opcional: vazia vira `None`; guardada em maiúsculas (G4).
pub(crate) fn keyword(text: Option<&str>) -> Result<Option<String>, GoalsError> {
    match text.map(str::trim) {
        None | Some("") => Ok(None),
        Some(k) => validated(k, MAX_KEYWORD_LEN).map(|k| Some(k.to_uppercase())),
    }
}

pub(crate) fn valid_day(day: u8) -> Result<u8, GoalsError> {
    if (1..=31).contains(&day) {
        Ok(day)
    } else {
        Err(GoalsError::InvalidDay)
    }
}

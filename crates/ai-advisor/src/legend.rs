//! A legenda local: a que nome corresponde cada rótulo (AI9). Fica só no
//! app, fora do texto que o usuário copia.

const MAX_NAME_CHARS: usize = 200;

fn valid(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= MAX_NAME_CHARS
        && !text.chars().any(char::is_control)
}

/// "Caixinha 1" = "Viagem" (Value Object).
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "LegendRecord", into = "LegendRecord")
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendEntry {
    label: String,
    name: String,
}

/// Rótulo ou nome vazio, longo demais ou com caractere de controle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidLegendEntry;

impl LegendEntry {
    pub fn new(label: &str, name: &str) -> Result<Self, InvalidLegendEntry> {
        if valid(label) && valid(name) {
            Ok(Self {
                label: label.to_owned(),
                name: name.to_owned(),
            })
        } else {
            Err(InvalidLegendEntry)
        }
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Os nomes, na mesma ordem dos números que o app passa. Vazio: sem legenda.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalNames {
    pub savings_boxes: Vec<String>,
    pub fixed_bills: Vec<String>,
}

#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LegendRecord {
    label: String,
    name: String,
}

#[cfg(feature = "serde")]
impl TryFrom<LegendRecord> for LegendEntry {
    type Error = &'static str;
    fn try_from(r: LegendRecord) -> Result<Self, Self::Error> {
        Self::new(&r.label, &r.name).map_err(|_| "legenda inválida")
    }
}

#[cfg(feature = "serde")]
impl From<LegendEntry> for LegendRecord {
    fn from(e: LegendEntry) -> Self {
        Self {
            label: e.label,
            name: e.name,
        }
    }
}

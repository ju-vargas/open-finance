//! Identidades. A posição do Ingestion é referenciada só por id (regra 3,
//! Cap. 10); aqui é um conceito do Wealth, não o do Ingestion.

use std::fmt;

const MAX_ID_LEN: usize = 128;
/// O app tem um Wealth só (WL1).
const SINGLE: &str = "wealth";
/// O app tem um plano de aposentadoria só (RP1).
const SINGLE_PLAN: &str = "retirement";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidId;

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "identificador vazio, longo demais (> {MAX_ID_LEN}) ou com caractere de controle"
        )
    }
}

impl std::error::Error for InvalidId {}

fn validate(value: &str) -> Result<String, InvalidId> {
    let ok = !value.trim().is_empty()
        && value.chars().count() <= MAX_ID_LEN
        && !value.chars().any(char::is_control);
    if ok {
        Ok(value.to_owned())
    } else {
        Err(InvalidId)
    }
}

macro_rules! id_type {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[cfg_attr(
            feature = "serde",
            derive(serde::Serialize, serde::Deserialize),
            serde(try_from = "String", into = "String")
        )]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = InvalidId;
            fn try_from(value: String) -> Result<Self, InvalidId> {
                Self::new(&value)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl $name {
            pub fn new(value: &str) -> Result<Self, InvalidId> {
                validate(value).map(Self)
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    )+};
}

id_type!(
    WealthId,
    /// A posição de investimento ou de ação que chega do Ingestion.
    InvestmentPositionId,
    RetirementPlanId,
);

impl WealthId {
    pub fn single() -> Self {
        Self(SINGLE.to_owned())
    }
}

impl RetirementPlanId {
    pub fn single() -> Self {
        Self(SINGLE_PLAN.to_owned())
    }
}

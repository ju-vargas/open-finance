//! Identidades. Outros Aggregates são referenciados só por id (regra 3, Cap. 10).

use std::fmt;

const MAX_ID_LEN: usize = 128;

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
    /// Conta trazida do Open Finance.
    AccountId,
    /// Cartão trazido do Open Finance.
    CardId,
    /// Transação bruta do Open Finance.
    TransactionId,
    /// Gasto em dinheiro físico registrado à mão.
    CashExpenseId,
    /// O nome da loja normalizado: uma regra por nome (RN1).
    CategoryRuleId,
    /// Posição de investimento ou ação trazida do Open Finance.
    InvestmentPositionId,
);

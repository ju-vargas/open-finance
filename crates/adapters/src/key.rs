use std::fmt::Write;

use zeroize::{Zeroize, Zeroizing};

/// Chave do banco: 256 bits aleatórios (P2). Sem `Debug`, `Display` nem
/// `Clone`, para não ir parar em log ou em cópias; apagada da memória ao sair.
pub struct DatabaseKey([u8; 32]);

impl DatabaseKey {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Uma chave nova, do gerador aleatório do sistema operacional (K1).
    pub fn generate() -> Result<Self, KeyGenerationError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|_| KeyGenerationError)?;
        let key = Self(bytes);
        bytes.zeroize();
        Ok(key)
    }

    /// A chave como veio do cofre: exatamente 32 bytes.
    pub(crate) fn from_slice(bytes: &[u8]) -> Option<Self> {
        <[u8; 32]>::try_from(bytes).ok().map(Self)
    }

    pub(crate) fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// `PRAGMA rekey`, na mesma forma crua do `PRAGMA key`.
    pub(crate) fn rekey_pragma(&self) -> Zeroizing<String> {
        self.statement("rekey")
    }

    /// `PRAGMA key` na forma crua (`x'...'`): o SQLCipher usa a chave como
    /// está, sem derivação. O texto é apagado da memória ao sair.
    pub(crate) fn pragma(&self) -> Zeroizing<String> {
        self.statement("key")
    }

    fn statement(&self, pragma: &str) -> Zeroizing<String> {
        let mut sql = Zeroizing::new(String::with_capacity(96));
        sql.push_str("PRAGMA ");
        sql.push_str(pragma);
        sql.push_str(" = \"x'");
        for byte in &self.0 {
            // Escrever numa String não falha.
            let _ = write!(sql, "{byte:02x}");
        }
        sql.push_str("'\";");
        sql
    }
}

/// O gerador aleatório do sistema não respondeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyGenerationError;

impl Drop for DatabaseKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

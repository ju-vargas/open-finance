use zeroize::Zeroizing;

use crate::credential::CredentialProvider;
use crate::error::CredentialError;

const MAX_SECRET_LEN: usize = 512;

/// Segredo de uma credencial. Sem `Debug`, `Display` nem `Clone`: não vai
/// para log nem é copiado; é apagado da memória ao sair (C3, C4).
pub struct CredentialSecret(Inner);

enum Inner {
    OpenFinance {
        client_id: Zeroizing<String>,
        client_secret: Zeroizing<String>,
    },
}

fn validated(value: &str) -> Result<Zeroizing<String>, CredentialError> {
    let ok = !value.is_empty()
        && value.chars().count() <= MAX_SECRET_LEN
        && !value.chars().any(|c| c.is_whitespace() || c.is_control());
    if ok {
        Ok(Zeroizing::new(value.to_owned()))
    } else {
        Err(CredentialError::InvalidSecret)
    }
}

impl CredentialSecret {
    /// Credencial do Meu Pluggy: Client ID e Client Secret.
    pub fn open_finance(client_id: &str, client_secret: &str) -> Result<Self, CredentialError> {
        Ok(Self(Inner::OpenFinance {
            client_id: validated(client_id)?,
            client_secret: validated(client_secret)?,
        }))
    }

    pub fn provider(&self) -> CredentialProvider {
        match self.0 {
            Inner::OpenFinance { .. } => CredentialProvider::OpenFinance,
        }
    }

    /// (Client ID, Client Secret).
    pub fn open_finance_parts(&self) -> (&str, &str) {
        match &self.0 {
            Inner::OpenFinance {
                client_id,
                client_secret,
            } => (client_id.as_str(), client_secret.as_str()),
        }
    }

    /// Bytes guardados no cofre. Os valores não têm espaços, então a quebra de
    /// linha separa Client ID e Client Secret sem ambiguidade.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::new());
        match &self.0 {
            Inner::OpenFinance {
                client_id,
                client_secret,
            } => {
                bytes.extend_from_slice(client_id.as_bytes());
                bytes.push(b'\n');
                bytes.extend_from_slice(client_secret.as_bytes());
            }
        }
        bytes
    }

    /// Lê o que está no cofre, validando de novo.
    pub fn from_bytes(provider: CredentialProvider, bytes: &[u8]) -> Result<Self, CredentialError> {
        let text = std::str::from_utf8(bytes).map_err(|_| CredentialError::InvalidSecret)?;
        match provider {
            CredentialProvider::OpenFinance => {
                let (id, secret) = text
                    .split_once('\n')
                    .ok_or(CredentialError::InvalidSecret)?;
                Self::open_finance(id, secret)
            }
        }
    }
}

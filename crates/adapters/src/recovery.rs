//! Código de recuperação: a chave do banco em base32 de Crockford, com um
//! caractere verificador módulo 37 (K2).

use zeroize::{Zeroize, Zeroizing};

use crate::database::StartupError;
use crate::key::DatabaseKey;

const DATA: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Os 32 símbolos de dado e os 5 que só o verificador usa.
const CHECK: &[u8; 37] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ*~$=U";
const DIGITS: usize = 52;
const GROUP: usize = 4;

/// O código, pronto para mostrar uma vez. Sem `Debug` nem `Clone`: é a chave
/// do banco em outra forma; apagado da memória ao sair.
pub struct RecoveryCode(Zeroizing<String>);

impl RecoveryCode {
    pub fn of(key: &DatabaseKey) -> Self {
        let mut digits = Zeroizing::new(Vec::with_capacity(DIGITS));
        let mut acc: u32 = 0;
        let mut bits: u32 = 0;
        for byte in key.as_bytes() {
            acc = (acc.wrapping_shl(8) | u32::from(*byte)) & 0x1fff;
            bits = bits.saturating_add(8);
            while bits >= 5 {
                bits = bits.saturating_sub(5);
                digits.push(acc.wrapping_shr(bits) & 31);
            }
        }
        // Sobra 1 bit: vai no alto do último dígito, com 4 bits de zero.
        digits.push(acc.wrapping_shl(5_u32.saturating_sub(bits)) & 31);
        acc.zeroize();

        let mut text = Zeroizing::new(String::with_capacity(70));
        for (i, digit) in digits.iter().enumerate() {
            if i > 0 && i % GROUP == 0 {
                text.push('-');
            }
            text.push(symbol(DATA, *digit));
        }
        text.push('-');
        text.push(symbol(CHECK, checksum(&digits)));
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Lê o código digitado: maiúsculas e minúsculas são iguais, `I` e `L`
    /// valem `1`, `O` vale `0`, e hífens e espaços são ignorados.
    pub fn parse(text: &str) -> Result<DatabaseKey, StartupError> {
        let invalid = StartupError::InvalidRecoveryCode;
        let mut values = Zeroizing::new(Vec::with_capacity(DIGITS.saturating_add(1)));
        for c in text.chars() {
            if c == '-' || c.is_whitespace() {
                continue;
            }
            let c = match c.to_ascii_uppercase() {
                'I' | 'L' => '1',
                'O' => '0',
                other => other,
            };
            let value = CHECK
                .iter()
                .position(|s| char::from(*s) == c)
                .ok_or(invalid)?;
            values.push(u32::try_from(value).map_err(|_| invalid)?);
            if values.len() > DIGITS.saturating_add(1) {
                return Err(invalid);
            }
        }
        let (check, digits) = values.split_last().ok_or(invalid)?;
        if digits.len() != DIGITS || digits.iter().any(|d| *d >= 32) {
            return Err(invalid);
        }
        if checksum(digits) != *check {
            return Err(invalid);
        }
        // Os 4 bits de sobra no fim têm de ser zero.
        if digits.last().is_none_or(|d| d & 0b1111 != 0) {
            return Err(invalid);
        }

        let mut bytes = Zeroizing::new([0u8; 32]);
        let mut acc: u32 = 0;
        let mut bits: u32 = 0;
        let mut out = bytes.iter_mut();
        for digit in digits {
            acc = (acc.wrapping_shl(5) | digit) & 0x1fff;
            bits = bits.saturating_add(5);
            if bits >= 8 {
                bits = bits.saturating_sub(8);
                if let Some(slot) = out.next() {
                    *slot = u8::try_from(acc.wrapping_shr(bits) & 0xff).map_err(|_| invalid)?;
                }
            }
        }
        acc.zeroize();
        Ok(DatabaseKey::from_bytes(*bytes))
    }
}

fn symbol(alphabet: &[u8], value: u32) -> char {
    usize::try_from(value)
        .ok()
        .and_then(|i| alphabet.get(i))
        .map_or('?', |b| char::from(*b))
}

/// O número formado pelos dígitos em base 32, módulo 37. Como 37 é primo e
/// não divide 32 nem 31, um dígito trocado ou dois vizinhos invertidos
/// sempre mudam o resultado.
fn checksum(digits: &[u32]) -> u32 {
    digits
        .iter()
        .fold(0u32, |r, d| r.wrapping_mul(32).wrapping_add(*d) % 37)
}

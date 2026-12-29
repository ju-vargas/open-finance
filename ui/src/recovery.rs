//! A confirmação de que o código de recuperação foi guardado: 4 caracteres
//! de posições sorteadas (K5, UI6).

/// Caracteres de dado do código, sem os hífens e sem o verificador.
pub const DATA_CHARACTERS: usize = 52;
const ASKED: usize = 4;

/// O gerador aleatório do sistema não respondeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RandomUnavailable;

/// As posições pedidas, contadas a partir de 1 e em ordem crescente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Challenge {
    ordinals: [usize; ASKED],
}

impl Challenge {
    /// Sorteia pelo gerador do sistema.
    pub fn draw() -> Result<Self, RandomUnavailable> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|_| RandomUnavailable)?;
        let mut random = [0u32; ASKED];
        let (words, _) = bytes.as_chunks::<4>();
        for (value, word) in random.iter_mut().zip(words) {
            *value = u32::from_le_bytes(*word);
        }
        Ok(Self::from_random(random))
    }

    /// Fisher-Yates parcial: 4 posições distintas entre as 52. O viés do
    /// resto da divisão é desprezível para uma confirmação.
    pub fn from_random(random: [u32; ASKED]) -> Self {
        let mut pool: [usize; DATA_CHARACTERS] = std::array::from_fn(|i| i.saturating_add(1));
        for (i, value) in random.iter().enumerate() {
            let remaining = DATA_CHARACTERS.saturating_sub(i);
            let offset = usize::try_from(*value)
                .ok()
                .and_then(|v| v.checked_rem(remaining))
                .unwrap_or(0);
            pool.swap(i, i.saturating_add(offset));
        }
        let mut ordinals = [0usize; ASKED];
        for (slot, ordinal) in ordinals.iter_mut().zip(pool.iter()) {
            *slot = *ordinal;
        }
        ordinals.sort_unstable();
        Self { ordinals }
    }

    pub fn ordinals(&self) -> [usize; ASKED] {
        self.ordinals
    }

    /// Confere os caracteres digitados, lidos como o código: maiúsculas e
    /// minúsculas são iguais, `I` e `L` valem `1`, e `O` vale `0`.
    pub fn check(&self, code: &str, typed: &[String; ASKED]) -> bool {
        let characters: Vec<char> = code.chars().filter(|c| *c != '-').collect();
        // O último é o verificador.
        if characters.len() != DATA_CHARACTERS.saturating_add(1) {
            return false;
        }
        self.ordinals
            .iter()
            .zip(typed.iter())
            .all(|(ordinal, answer)| {
                let expected = ordinal.checked_sub(1).and_then(|i| characters.get(i));
                let mut chars = answer.trim().chars();
                match (expected, chars.next(), chars.next()) {
                    (Some(expected), Some(given), None) => normalize(given) == normalize(*expected),
                    _ => false,
                }
            })
    }
}

fn normalize(c: char) -> char {
    match c.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    }
}

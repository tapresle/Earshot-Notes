use std::fmt;
use std::fs::File;
use std::io::{self, Read};

use sha2::{Digest, Sha256};

const KEY_BYTES: usize = 32;
const CHECK_BYTES: usize = 3;
const BITS_PER_CHARACTER: usize = 5;
const CHARACTERS: usize = (KEY_BYTES + CHECK_BYTES) * 8 / BITS_PER_CHARACTER;
const GROUP: usize = 4;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, PartialEq, Eq)]
pub struct DatabaseKey([u8; KEY_BYTES]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryKeyError {
    #[error("a recovery key has 56 letters and numbers")]
    WrongLength,
    #[error("a recovery key has only letters and numbers")]
    UnknownCharacter,
    #[error("the recovery key has a typing mistake")]
    Mistyped,
}

impl DatabaseKey {
    pub fn generate() -> io::Result<Self> {
        let mut bytes = [0; KEY_BYTES];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: [u8; KEY_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    pub fn recovery_key(&self) -> String {
        let mut bytes = self.0.to_vec();
        bytes.extend(check_bytes(&self.0));
        let characters: Vec<char> = (0..CHARACTERS)
            .map(|index| ALPHABET[five_bits(&bytes, index)] as char)
            .collect();
        characters
            .chunks(GROUP)
            .map(String::from_iter)
            .collect::<Vec<_>>()
            .join("-")
    }

    pub fn from_recovery_key(typed: &str) -> Result<Self, RecoveryKeyError> {
        let values = typed
            .chars()
            .filter(|char| !char.is_whitespace() && *char != '-')
            .map(|char| character_value(char).ok_or(RecoveryKeyError::UnknownCharacter))
            .collect::<Result<Vec<u8>, _>>()?;
        if values.len() != CHARACTERS {
            return Err(RecoveryKeyError::WrongLength);
        }
        let bytes = join_five_bits(&values);
        let (key, check) = bytes.split_at(KEY_BYTES);
        let key: [u8; KEY_BYTES] = key.try_into().map_err(|_| RecoveryKeyError::WrongLength)?;
        if check != check_bytes(&key) {
            return Err(RecoveryKeyError::Mistyped);
        }
        Ok(Self(key))
    }
}

fn check_bytes(key: &[u8; KEY_BYTES]) -> [u8; CHECK_BYTES] {
    let digest = Sha256::digest(key);
    std::array::from_fn(|index| digest[index])
}

fn five_bits(bytes: &[u8], index: usize) -> usize {
    (0..BITS_PER_CHARACTER)
        .map(|offset| index * BITS_PER_CHARACTER + offset)
        .fold(0, |value, bit| {
            value << 1 | usize::from(bytes[bit / 8] >> (7 - bit % 8) & 1)
        })
}

fn join_five_bits(values: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; values.len() * BITS_PER_CHARACTER / 8];
    for (index, value) in values.iter().enumerate() {
        for offset in 0..BITS_PER_CHARACTER {
            let bit = index * BITS_PER_CHARACTER + offset;
            bytes[bit / 8] |= (value >> (BITS_PER_CHARACTER - 1 - offset) & 1) << (7 - bit % 8);
        }
    }
    bytes
}

fn character_value(char: char) -> Option<u8> {
    let char = match char.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|known| *known as char == char)
        .map(|index| index as u8)
}

impl fmt::Debug for DatabaseKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DatabaseKey(hidden)")
    }
}

#[cfg(test)]
mod tests;

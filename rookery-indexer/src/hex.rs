use serde::de::Error;
use serde::{Deserialize, Deserializer};

const DIGITS: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn encode(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0xF])
        .map(|digit| char::from(DIGITS[usize::from(digit)]))
        .collect()
}

pub(crate) fn deserialize<'de, const N: usize, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[u8; N], D::Error> {
    decode(&String::deserialize(deserializer)?)
        .ok_or_else(|| D::Error::custom(format!("expected {N} bytes in hexadecimal")))
}

fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digits = text.as_bytes();
    if digits.len() != N * 2 {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, [high, low]) in bytes.iter_mut().zip(digits.as_chunks().0) {
        *byte = nibble(*high)? << 4 | nibble(*low)?;
    }
    Some(bytes)
}

fn nibble(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|nibble| nibble.try_into().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_encoded_comes_back_the_same() {
        let bytes = [0, 9, 10, 127, 128, 255];
        assert_eq!(encode(&bytes), "00090a7f80ff");
        assert_eq!(decode::<6>("00090a7f80ff"), Some(bytes));
    }

    #[test]
    fn a_wrong_size_or_letter_is_rejected() {
        assert_eq!(decode::<2>("00"), None);
        assert_eq!(decode::<2>("00zz"), None);
        assert_eq!(decode::<2>("é00"), None);
    }
}

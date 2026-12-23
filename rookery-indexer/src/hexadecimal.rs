use serde::de::Error;
use serde::{Deserialize, Deserializer};

const DIGITOS: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn escrever(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0xF])
        .map(|digito| char::from(DIGITOS[usize::from(digito)]))
        .collect()
}

pub(crate) fn deserializar<'de, const N: usize, D: Deserializer<'de>>(
    origem: D,
) -> Result<[u8; N], D::Error> {
    ler(&String::deserialize(origem)?)
        .ok_or_else(|| D::Error::custom(format!("faltam {N} bytes em hexadecimal")))
}

fn ler<const N: usize>(texto: &str) -> Option<[u8; N]> {
    let digitos = texto.as_bytes();
    if digitos.len() != N * 2 {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, [alto, baixo]) in bytes.iter_mut().zip(digitos.as_chunks().0) {
        *byte = valor(*alto)? << 4 | valor(*baixo)?;
    }
    Some(bytes)
}

fn valor(digito: u8) -> Option<u8> {
    char::from(digito)
        .to_digit(16)
        .and_then(|valor| valor.try_into().ok())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_que_foi_escrito_volta_igual() {
        let bytes = [0, 9, 10, 127, 128, 255];
        assert_eq!(escrever(&bytes), "00090a7f80ff");
        assert_eq!(ler::<6>("00090a7f80ff"), Some(bytes));
    }

    #[test]
    fn tamanho_ou_letra_errada_sao_recusados() {
        assert_eq!(ler::<2>("00"), None);
        assert_eq!(ler::<2>("00zz"), None);
        assert_eq!(ler::<2>("é00"), None);
    }
}

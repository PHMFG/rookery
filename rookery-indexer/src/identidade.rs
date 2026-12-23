use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::hexadecimal;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Identidade([u8; 16]);

impl Identidade {
    pub const fn bytes(self) -> [u8; 16] {
        self.0
    }
}

impl From<[u8; 16]> for Identidade {
    fn from(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for Identidade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hexadecimal::escrever(&self.0))
    }
}

impl fmt::Debug for Identidade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Serialize for Identidade {
    fn serialize<S: Serializer>(&self, destino: S) -> Result<S::Ok, S::Error> {
        destino.serialize_str(&hexadecimal::escrever(&self.0))
    }
}

impl<'de> Deserialize<'de> for Identidade {
    fn deserialize<D: Deserializer<'de>>(origem: D) -> Result<Self, D::Error> {
        hexadecimal::deserializar(origem).map(Self)
    }
}

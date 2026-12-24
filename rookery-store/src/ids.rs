use std::fmt;
use std::str::FromStr;

use rusqlite::ToSql;
use rusqlite::types::{Assign, FromSql, FromSqlResult, ValueRef};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! identificador {
    ($nome:ident) => {
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $nome(Uuid);

        impl $nome {
            pub(crate) fn novo() -> Self {
                Self(Uuid::now_v7())
            }

            pub const fn bytes(self) -> [u8; 16] {
                self.0.into_bytes()
            }

            pub const fn dos_bytes(bytes: [u8; 16]) -> Self {
                Self(Uuid::from_bytes(bytes))
            }
        }

        impl fmt::Display for $nome {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl FromStr for $nome {
            type Err = uuid::Error;

            fn from_str(texto: &str) -> Result<Self, Self::Err> {
                Uuid::from_str(texto).map(Self)
            }
        }

        impl ToSql for $nome {
            fn to_sql(&self, destino: Assign<'_>) -> rusqlite::Result<()> {
                destino.assign_transient_blob(self.0.as_bytes())
            }
        }

        impl FromSql for $nome {
            fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
                <[u8; 16]>::column_result(valor).map(|bytes| Self(Uuid::from_bytes(bytes)))
            }
        }
    };
}

identificador!(ItemId);
identificador!(PastaId);
identificador!(EtiquetaId);
identificador!(ConsultaId);
identificador!(AnotacaoId);
identificador!(BibliotecaId);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Impressao([u8; 32]);

impl Impressao {
    pub(crate) const fn nova(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub(crate) const fn bytes(self) -> [u8; 32] {
        self.0
    }

    pub(crate) fn do_nome(nome: &str) -> Option<Self> {
        if nome.len() != 64 || !nome.is_ascii() {
            return None;
        }
        let mut bytes = [0; 32];
        for (posicao, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&nome[posicao * 2..posicao * 2 + 2], 16).ok()?;
        }
        Some(Self(bytes))
    }
}

impl fmt::Display for Impressao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl ToSql for Impressao {
    fn to_sql(&self, destino: Assign<'_>) -> rusqlite::Result<()> {
        destino.assign_transient_blob(self.0)
    }
}

impl FromSql for Impressao {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        <[u8; 32]>::column_result(valor).map(Self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ordem(u32);

impl ToSql for Ordem {
    fn to_sql(&self, destino: Assign<'_>) -> rusqlite::Result<()> {
        self.0.to_sql(destino)
    }
}

impl FromSql for Ordem {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        u32::column_result(valor).map(Self)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn impressao_volta_do_nome_do_arquivo() {
        let impressao = Impressao::nova([171; 32]);
        assert_eq!(Impressao::do_nome(&impressao.to_string()), Some(impressao));
        assert_eq!(Impressao::do_nome("gato"), None);
        assert_eq!(Impressao::do_nome(&"z".repeat(64)), None);
    }
}

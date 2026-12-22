use std::fmt;

use rusqlite::ToSql;
use rusqlite::types::{Assign, FromSql, FromSqlResult, ValueRef};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(Uuid);

impl ItemId {
    pub(crate) fn novo() -> Self {
        Self(Uuid::now_v7())
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl ToSql for ItemId {
    fn to_sql(&self, destino: Assign<'_>) -> rusqlite::Result<()> {
        destino.assign_transient_blob(self.0.as_bytes())
    }
}

impl FromSql for ItemId {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        <[u8; 16]>::column_result(valor).map(|bytes| Self(Uuid::from_bytes(bytes)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Impressao([u8; 32]);

impl Impressao {
    pub(crate) const fn nova(bytes: [u8; 32]) -> Self {
        Self(bytes)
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

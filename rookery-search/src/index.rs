use std::fmt;
use std::path::PathBuf;

use rookery_store::{Error, ItemId};

pub trait SemanticIndex {
    fn search(
        &self,
        phrase: &str,
        limit: usize,
        among: Option<&[ItemId]>,
    ) -> Result<Vec<SimilarItem>, Unavailable>;
    fn similar(&self, with: &ToRead, limit: usize) -> Result<Vec<SimilarItem>, Unavailable>;
    fn missing(&self, items: &[ItemId]) -> Result<Vec<ItemId>, Unavailable>;
    fn store(&self, new_items: &[ToRead]) -> Result<(), Unavailable>;
    fn forget(&self, items: &[ItemId]) -> Result<(), Unavailable>;
    fn forget_description(&self, items: &[ItemId]) -> Result<(), Unavailable>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimilarItem {
    pub item: ItemId,
    pub similarity: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToRead {
    pub item: ItemId,
    pub reading: Reading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Image(PathBuf),
    Text {
        title: String,
        text: String,
        file: Option<PathBuf>,
    },
}

#[derive(Debug)]
pub enum Unavailable {
    ModelMissing,
    Stopped(String),
    Library(Error),
}

impl From<Error> for Unavailable {
    fn from(error: Error) -> Self {
        Self::Library(error)
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ModelMissing => write!(
                f,
                "o modelo de pesquisa não está instalado; a busca por texto e filtros continua"
            ),
            Self::Stopped(cause) => write!(
                f,
                "a pesquisa por significado parou: {cause}; a busca por texto e filtros continua"
            ),
            Self::Library(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Unavailable {}

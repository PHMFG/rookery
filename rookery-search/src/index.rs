use std::fmt;
use std::path::PathBuf;

use rookery_store::{Error, ItemId};

pub trait Indice {
    fn procurar(
        &self,
        frase: &str,
        quantos: usize,
        entre: Option<&[ItemId]>,
    ) -> Result<Vec<Semelhante>, Falta>;
    fn parecidos(&self, com: &ParaLer, quantos: usize) -> Result<Vec<Semelhante>, Falta>;
    fn faltam(&self, itens: &[ItemId]) -> Result<Vec<ItemId>, Falta>;
    fn guardar(&self, novos: &[ParaLer]) -> Result<(), Falta>;
    fn esquecer(&self, itens: &[ItemId]) -> Result<(), Falta>;
    fn esquecer_descricao(&self, itens: &[ItemId]) -> Result<(), Falta>;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Semelhante {
    pub item: ItemId,
    pub semelhanca: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParaLer {
    pub item: ItemId,
    pub leitura: Leitura,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leitura {
    Imagem(PathBuf),
    Texto {
        titulo: String,
        texto: String,
        arquivo: Option<PathBuf>,
    },
}

#[derive(Debug)]
pub enum Falta {
    SemModelo,
    Parado(String),
    Biblioteca(Error),
}

impl From<Error> for Falta {
    fn from(erro: Error) -> Self {
        Self::Biblioteca(erro)
    }
}

impl fmt::Display for Falta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SemModelo => write!(
                f,
                "o modelo de pesquisa não está instalado; a busca por texto e filtros continua"
            ),
            Self::Parado(causa) => write!(
                f,
                "a pesquisa por significado parou: {causa}; a busca por texto e filtros continua"
            ),
            Self::Biblioteca(erro) => erro.fmt(f),
        }
    }
}

impl std::error::Error for Falta {}

use std::fmt;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Falha {
    SemModelo,
    Modelo(String),
    Ilegivel(String),
    Banco(String),
    Pedido(String),
    Versao { programa: u32 },
}

impl fmt::Display for Falha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SemModelo => write!(f, "o modelo de pesquisa não está instalado"),
            Self::Modelo(causa) => write!(f, "o modelo de pesquisa falhou: {causa}"),
            Self::Ilegivel(causa) => write!(f, "o conteúdo não pôde ser lido: {causa}"),
            Self::Banco(causa) => write!(f, "o banco dos vetores falhou: {causa}"),
            Self::Pedido(causa) => write!(f, "o pedido não foi entendido: {causa}"),
            Self::Versao { programa } => write!(
                f,
                "o programa de pesquisa aberto usa o protocolo {programa}, diferente do deste app"
            ),
        }
    }
}

impl std::error::Error for Falha {}

#[derive(Debug)]
pub enum Erro {
    Programa(Falha),
    Prazo,
    Parou(String),
    Arquivo { caminho: PathBuf, causa: io::Error },
    Conversa(io::Error),
}

impl Erro {
    pub(crate) fn arquivo(caminho: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let caminho = caminho.into();
        move |causa| Self::Arquivo { caminho, causa }
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Programa(falha) => falha.fmt(f),
            Self::Prazo => write!(f, "a pesquisa por significado não respondeu a tempo"),
            Self::Parou(causa) => write!(f, "o programa de pesquisa parou: {causa}"),
            Self::Arquivo { caminho, causa } => write!(f, "{}: {causa}", caminho.display()),
            Self::Conversa(causa) => write!(f, "a conversa com o programa falhou: {causa}"),
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Programa(falha) => Some(falha),
            Self::Arquivo { causa, .. } | Self::Conversa(causa) => Some(causa),
            Self::Prazo | Self::Parou(_) => None,
        }
    }
}

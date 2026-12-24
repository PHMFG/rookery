use std::fmt;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Failure {
    #[serde(rename = "SemModelo")]
    ModelMissing,
    #[serde(rename = "Modelo")]
    Model(String),
    #[serde(rename = "Ilegivel")]
    Unreadable(String),
    #[serde(rename = "Banco")]
    Database(String),
    #[serde(rename = "Pedido")]
    Request(String),
    #[serde(rename = "Versao")]
    Version {
        #[serde(rename = "programa")]
        program: u32,
    },
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ModelMissing => write!(f, "o modelo de pesquisa não está instalado"),
            Self::Model(cause) => write!(f, "o modelo de pesquisa falhou: {cause}"),
            Self::Unreadable(cause) => write!(f, "o conteúdo não pôde ser lido: {cause}"),
            Self::Database(cause) => write!(f, "o banco dos vetores falhou: {cause}"),
            Self::Request(cause) => write!(f, "o pedido não foi entendido: {cause}"),
            Self::Version { program } => write!(
                f,
                "o programa de pesquisa aberto usa o protocolo {program}, diferente do deste app"
            ),
        }
    }
}

impl std::error::Error for Failure {}

#[derive(Debug)]
pub enum Error {
    Program(Failure),
    Timeout,
    Stopped(String),
    File { path: PathBuf, cause: io::Error },
    Connection(io::Error),
}

impl Error {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |cause| Self::File { path, cause }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Program(failure) => failure.fmt(f),
            Self::Timeout => write!(f, "a pesquisa por significado não respondeu a tempo"),
            Self::Stopped(cause) => write!(f, "o programa de pesquisa parou: {cause}"),
            Self::File { path, cause } => write!(f, "{}: {cause}", path.display()),
            Self::Connection(cause) => write!(f, "a conversa com o programa falhou: {cause}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Program(failure) => Some(failure),
            Self::File { cause, .. } | Self::Connection(cause) => Some(cause),
            Self::Timeout | Self::Stopped(_) => None,
        }
    }
}

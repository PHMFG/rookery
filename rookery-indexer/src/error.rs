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
            Self::ModelMissing => write!(f, "the search model is not installed"),
            Self::Model(cause) => write!(f, "the search model failed: {cause}"),
            Self::Unreadable(cause) => write!(f, "the content could not be read: {cause}"),
            Self::Database(cause) => write!(f, "the vector database failed: {cause}"),
            Self::Request(cause) => write!(f, "the request was not understood: {cause}"),
            Self::Version { program } => write!(
                f,
                "the running search program uses protocol {program}, which differs from this app's"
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
            Self::Timeout => write!(f, "search by meaning did not respond in time"),
            Self::Stopped(cause) => write!(f, "the search program stopped: {cause}"),
            Self::File { path, cause } => write!(f, "{}: {cause}", path.display()),
            Self::Connection(cause) => write!(f, "communication with the program failed: {cause}"),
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

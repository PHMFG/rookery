use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Falha {
    SemPrevia(String),
    Demorou,
}

impl fmt::Display for Falha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SemPrevia(causa) => write!(f, "o macOS não fez a prévia: {causa}"),
            Self::Demorou => write!(f, "o macOS demorou demais para fazer a prévia"),
        }
    }
}

impl std::error::Error for Falha {}

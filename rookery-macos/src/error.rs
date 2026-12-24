use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    TimedOut,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPreview(cause) => write!(f, "o macOS não fez a prévia: {cause}"),
            Self::TimedOut => write!(f, "o macOS demorou demais para fazer a prévia"),
        }
    }
}

impl std::error::Error for Failure {}

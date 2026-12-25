use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    TimedOut,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPreview(cause) => write!(f, "macOS did not make the preview: {cause}"),
            Self::TimedOut => write!(f, "macOS took too long to make the preview"),
        }
    }
}

impl std::error::Error for Failure {}

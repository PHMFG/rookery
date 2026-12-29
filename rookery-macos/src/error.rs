use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview(String),
    NotDrawable(String),
    NotPlayable(String),
    TimedOut,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPreview(cause) => write!(f, "macOS did not make the preview: {cause}"),
            Self::NotDrawable(cause) => write!(f, "macOS did not draw the model: {cause}"),
            Self::NotPlayable(cause) => write!(f, "macOS does not play this file: {cause}"),
            Self::TimedOut => write!(f, "macOS took too long to answer"),
        }
    }
}

impl std::error::Error for Failure {}

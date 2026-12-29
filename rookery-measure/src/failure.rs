use std::{fmt, io};

#[derive(Debug)]
pub enum Failure {
    NotPackaged(io::Error),
    Refused(String),
    Unfinished,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotPackaged(cause) => write!(f, "the app was not packaged: {cause}"),
            Self::Refused(program) => write!(f, "the program {program} failed"),
            Self::Unfinished => write!(
                f,
                "the steps did not reach the end: the window was closed, the time ran out, or the window has no Stage at its root"
            ),
        }
    }
}

impl std::error::Error for Failure {}

impl From<io::Error> for Failure {
    fn from(cause: io::Error) -> Self {
        Self::NotPackaged(cause)
    }
}

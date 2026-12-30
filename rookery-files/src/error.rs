use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    File { path: PathBuf, cause: io::Error },
    Changed { path: PathBuf },
    FolderInUse { path: PathBuf },
    FolderGone { path: PathBuf },
}

impl Error {
    pub(crate) fn file<C: Into<io::Error>>(path: impl Into<PathBuf>) -> impl FnOnce(C) -> Self {
        let path = path.into();
        move |cause| Self::File {
            path,
            cause: cause.into(),
        }
    }

    pub fn what_happened(&self) -> String {
        match self {
            Self::File { path, cause } => format!("could not use {}: {cause}", path.display()),
            Self::Changed { path } => format!(
                "{} is not as it was expected to be, and nothing was written",
                path.display()
            ),
            Self::FolderInUse { path } => format!(
                "another program is taking too long to write in {}",
                path.display()
            ),
            Self::FolderGone { path } => {
                format!("{} was moved, deleted, or replaced", path.display())
            }
        }
    }

    pub const fn next_step(&self) -> &'static str {
        match self {
            Self::File { .. } => "make sure the disk is connected and that you have permission",
            Self::Changed { .. } => "read the file again before writing",
            Self::FolderInUse { .. } => "try again",
            Self::FolderGone { .. } => "connect the disk or choose the new folder",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}; {}", self.what_happened(), self.next_step())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { cause, .. } => Some(cause),
            Self::Changed { .. } | Self::FolderInUse { .. } | Self::FolderGone { .. } => None,
        }
    }
}

use std::fmt;
use std::io::{self, ErrorKind};
use std::path::PathBuf;

use semver::Version;

#[derive(Debug)]
pub enum Error {
    InvalidUrl(String),
    InvalidVersion(String),
    InvalidKey,
    NotInsideApp,
    TempFolder,
    AppMoved,
    AlreadyRunning,
    Canceled,
    NoResponse(String),
    Rejected {
        code: u16,
    },
    ResponseTooLarge {
        limit: u64,
    },
    UnreadableManifest(String),
    InvalidSignature,
    VersionMismatch {
        expected: Version,
        received: Version,
    },
    DownloadCutShort {
        received: u64,
        expected: u64,
    },
    TamperedPackage,
    InvalidPackage(String),
    DifferentApp {
        expected: String,
        received: String,
    },
    DifferentDeveloper(String),
    BrokenSeal(String),
    DiskWithoutSwap,
    DidNotReopen(Box<Error>),
    Program {
        name: &'static str,
        cause: String,
    },
    File {
        path: PathBuf,
        cause: io::Error,
    },
}

impl Error {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |cause| Self::File { path, cause }
    }

    pub fn next_step(&self) -> &'static str {
        match self {
            Self::InvalidUrl(_) | Self::InvalidVersion(_) | Self::InvalidKey => {
                "Download the app again from its page."
            }
            Self::NotInsideApp => "Open the app from its icon and try again.",
            Self::TempFolder => {
                "Close the app, drag it to the Applications folder, and open it again."
            }
            Self::AppMoved | Self::DidNotReopen(_) => "Close the app and open it again.",
            Self::AlreadyRunning => "Wait for the other window to finish.",
            Self::Canceled => "Nothing changed. Update whenever you want.",
            Self::NoResponse(_) | Self::DownloadCutShort { .. } => {
                "Nothing changed. Check your internet connection and try again."
            }
            Self::Rejected { .. }
            | Self::ResponseTooLarge { .. }
            | Self::UnreadableManifest(_)
            | Self::Program { .. } => "Nothing changed. Try again later.",
            Self::InvalidSignature
            | Self::VersionMismatch { .. }
            | Self::TamperedPackage
            | Self::InvalidPackage(_)
            | Self::DifferentApp { .. }
            | Self::DifferentDeveloper(_)
            | Self::BrokenSeal(_) => {
                "Nothing changed, and the file was not installed. Try again later, and if it keeps happening, tell the app's developer."
            }
            Self::DiskWithoutSwap => {
                "Move the app to the Applications folder on this Mac and try again."
            }
            Self::File { cause, .. } => disk_next_step(cause.kind()),
        }
    }
}

fn disk_next_step(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Move the app to a folder you can change, or ask the person who manages this Mac."
        }
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "Free up disk space and try again.",
        _ => "Try again. If it keeps happening, restart your Mac.",
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl(text) => {
                write!(f, "the update address is not valid: {text}")
            }
            Self::InvalidVersion(text) => {
                write!(f, "the version is not in the 1.2.3 format: {text}")
            }
            Self::InvalidKey => write!(f, "the public update key is not valid"),
            Self::NotInsideApp => write!(f, "this program is not inside an .app"),
            Self::TempFolder => write!(
                f,
                "macOS opened the app in a temporary folder, where it cannot be replaced"
            ),
            Self::AppMoved => write!(f, "the app was moved after it was opened"),
            Self::AlreadyRunning => write!(f, "an update is already in progress"),
            Self::Canceled => write!(f, "the update was canceled"),
            Self::NoResponse(cause) => {
                write!(f, "the update server did not respond: {cause}")
            }
            Self::Rejected { code } => {
                write!(f, "the update server responded with error {code}")
            }
            Self::ResponseTooLarge { limit } => {
                write!(f, "the server sent more than the expected {limit} bytes")
            }
            Self::UnreadableManifest(cause) => {
                write!(f, "could not read what the server published: {cause}")
            }
            Self::InvalidSignature => {
                write!(
                    f,
                    "the signature on the new version is not from the app's developer"
                )
            }
            Self::VersionMismatch { expected, received } => {
                write!(
                    f,
                    "the announced version is {expected}, but {received} arrived"
                )
            }
            Self::DownloadCutShort { received, expected } => write!(
                f,
                "the download stopped partway: {received} of {expected} bytes"
            ),
            Self::TamperedPackage => {
                write!(f, "the downloaded file is not the one that was published")
            }
            Self::InvalidPackage(cause) => {
                write!(
                    f,
                    "the downloaded file does not contain a complete app: {cause}"
                )
            }
            Self::DifferentApp { expected, received } => {
                write!(
                    f,
                    "the file belongs to another app: {received}, not {expected}"
                )
            }
            Self::DifferentDeveloper(team) => write!(
                f,
                "the new version was not signed by the same team as the current one ({team})"
            ),
            Self::BrokenSeal(cause) => {
                write!(f, "macOS would not open the new version: {cause}")
            }
            Self::DiskWithoutSwap => write!(
                f,
                "the disk that holds the app does not allow replacing the version safely"
            ),
            Self::DidNotReopen(cause) => write!(
                f,
                "the new version is already installed, but the app could not reopen by itself: {cause}"
            ),
            Self::Program { name, cause } => write!(f, "the macOS {name} command failed: {cause}"),
            Self::File { path, cause } => write!(f, "{}: {cause}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { cause, .. } => Some(cause),
            Self::DidNotReopen(cause) => Some(cause),
            _ => None,
        }
    }
}

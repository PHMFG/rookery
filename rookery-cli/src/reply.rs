use rookery_store::Error;
use serde_json::{Value, json};

const FORMAT: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Success,
    ProblemsFound,
    UsageError,
    LibraryNotFound,
    LibraryInUse,
    AppTooOld,
    DiskFull,
    File,
    Database,
    NotFound,
    Conflict,
    MadeByTestVersion,
}

impl Code {
    pub const ALL: [Self; 12] = [
        Self::Success,
        Self::ProblemsFound,
        Self::UsageError,
        Self::LibraryNotFound,
        Self::LibraryInUse,
        Self::AppTooOld,
        Self::DiskFull,
        Self::File,
        Self::Database,
        Self::NotFound,
        Self::Conflict,
        Self::MadeByTestVersion,
    ];

    pub const fn number(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::ProblemsFound => 1,
            Self::UsageError => 2,
            Self::LibraryNotFound => 3,
            Self::LibraryInUse => 4,
            Self::AppTooOld => 5,
            Self::DiskFull => 6,
            Self::File => 7,
            Self::Database => 8,
            Self::NotFound => 9,
            Self::Conflict => 10,
            Self::MadeByTestVersion => 11,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Success => "ok",
            Self::ProblemsFound => "problems_found",
            Self::UsageError => "usage",
            Self::LibraryNotFound => "library_not_found",
            Self::LibraryInUse => "library_in_use",
            Self::AppTooOld => "app_too_old",
            Self::DiskFull => "disk_full",
            Self::File => "file",
            Self::Database => "database",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::MadeByTestVersion => "made_by_test_version",
        }
    }

    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Success => "It worked",
            Self::ProblemsFound => "The check found problems",
            Self::UsageError => "A command or option that does not exist",
            Self::LibraryNotFound => "There is no library at that location",
            Self::LibraryInUse => "Another program is using the library",
            Self::AppTooOld => "The library is newer than this program",
            Self::DiskFull => "Not enough space on the disk",
            Self::File => "A file or folder could not be used",
            Self::Database => "The library database failed",
            Self::NotFound => "What you asked for does not exist",
            Self::Conflict => "The request does not fit what is already there",
            Self::MadeByTestVersion => "The library was made by a test version, before 0.3.0",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub data: Value,
    pub text: String,
    pub code: Code,
}

impl Reply {
    pub fn ok(data: Value, text: impl Into<String>) -> Self {
        Self {
            data,
            text: text.into(),
            code: Code::Success,
        }
    }

    pub fn with_code(self, code: Code) -> Self {
        Self { code, ..self }
    }

    pub(crate) fn to_json(&self, subcommand: &str) -> Value {
        json!({
            "format": FORMAT,
            "ok": self.code == Code::Success,
            "command": subcommand,
            "code": self.code.name(),
            "data": self.data,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: Code,
    pub message: String,
    pub next_step: String,
}

impl Failure {
    pub fn new(code: Code, message: impl Into<String>, next_step: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            next_step: next_step.into(),
        }
    }

    pub(crate) fn to_json(&self, subcommand: &str) -> Value {
        json!({
            "format": FORMAT,
            "ok": false,
            "command": subcommand,
            "code": self.code.name(),
            "error": { "message": self.message, "next": self.next_step },
        })
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let code = match error {
            Error::Database(_)
            | Error::LostDatabase { .. }
            | Error::ReplacedDatabase { .. }
            | Error::LostJournal { .. }
            | Error::UnreadableQuery(_) => Code::Database,
            Error::File { .. } | Error::MissingOriginal | Error::UnreadableBackup { .. } => {
                Code::File
            }
            Error::AppTooOld { .. } | Error::OutdatedFormat { .. } => Code::AppTooOld,
            Error::LibraryNotFound { .. } => Code::LibraryNotFound,
            Error::LibraryInUse => Code::LibraryInUse,
            Error::MadeByTestVersion => Code::MadeByTestVersion,
            Error::DiskFull { .. } => Code::DiskFull,
            Error::ItemNotFound
            | Error::FolderNotFound
            | Error::TagNotFound
            | Error::AnnotationNotFound => Code::NotFound,
            Error::EmptyName | Error::EmptyAnnotation => Code::UsageError,
            Error::FolderNotEmpty { .. }
            | Error::BackupInsideLibrary
            | Error::FolderInsideItself
            | Error::ChangedSince
            | Error::NothingToUndo => Code::Conflict,
        };
        Self::new(code, error.what_happened(), error.next_step())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_code_has_its_own_number_and_name() {
        let numbers: HashSet<u8> = Code::ALL.map(Code::number).into();
        let names: HashSet<&str> = Code::ALL.map(Code::name).into();
        assert_eq!((numbers.len(), names.len()), (12, 12));
    }

    #[test]
    fn every_failure_says_the_next_step() {
        let failure = Failure::from(Error::LibraryInUse);
        assert_eq!(failure.code, Code::LibraryInUse);
        assert!(!failure.next_step.is_empty());
    }
}

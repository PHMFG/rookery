use std::fmt;
use std::io;
use std::path::PathBuf;

const MEGA: u64 = 1024 * 1024;

#[derive(Debug)]
pub enum Error {
    Database(rusqlite::Error),
    File { path: PathBuf, cause: io::Error },
    AppTooOld { library: u32, app: u32 },
    OutdatedFormat { library: u32 },
    MadeByTestVersion,
    LibraryNotFound { path: PathBuf },
    LostDatabase { path: PathBuf },
    ReplacedDatabase { path: PathBuf },
    LostJournal { path: PathBuf },
    BackupInsideLibrary,
    UnreadableBackup { path: PathBuf },
    FolderNotEmpty { path: PathBuf },
    LibraryInUse,
    DiskFull { missing: u64 },
    MissingOriginal,
    ItemNotFound,
    FolderNotFound,
    TagNotFound,
    AnnotationNotFound,
    FolderInsideItself,
    EmptyName,
    EmptyAnnotation,
    ChangedSince,
    NothingToUndo,
    UnreadableQuery(serde_json::Error),
}

impl Error {
    pub(crate) fn file(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |cause| Self::File { path, cause }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(cause: rusqlite::Error) -> Self {
        Self::Database(cause)
    }
}

impl Error {
    pub fn what_happened(&self) -> String {
        match self {
            Self::Database(cause) => format!("the library database failed: {cause}"),
            Self::File { path, cause } => {
                format!("could not use {}: {cause}", path.display())
            }
            Self::AppTooOld { library, app } => {
                format!(
                    "the library is at version {library}, and this app only knows version {app}"
                )
            }
            Self::OutdatedFormat { library } => {
                format!("the library is still at version {library}")
            }
            Self::MadeByTestVersion => {
                "this library was made by a test version, and nothing was changed".to_owned()
            }
            Self::LibraryNotFound { path } => {
                format!("there is no library at {}", path.display())
            }
            Self::LostDatabase { path } => {
                format!(
                    "the library database, {}, is missing, but the rest of the library is in place",
                    path.display()
                )
            }
            Self::ReplacedDatabase { path } => {
                format!(
                    "the library database, {}, was replaced while the library was open, and this change was not saved",
                    path.display()
                )
            }
            Self::LostJournal { path } => {
                format!(
                    "{}, which holds the newest changes, was deleted while the library was open, and this change may not be saved",
                    path.display()
                )
            }
            Self::BackupInsideLibrary => {
                "the backup cannot be inside the library itself".to_owned()
            }
            Self::UnreadableBackup { path } => {
                format!("{} is not a backup that can be opened", path.display())
            }
            Self::FolderNotEmpty { path } => {
                format!("the folder {} already has other files", path.display())
            }
            Self::LibraryInUse => "another program is using the library".to_owned(),
            Self::DiskFull { missing } => {
                format!("the disk needs {} MB more space", missing.div_ceil(MEGA))
            }
            Self::MissingOriginal => "the file left the library before it was recorded".to_owned(),
            Self::ItemNotFound => "the item does not exist or is already in the Trash".to_owned(),
            Self::FolderNotFound => "the folder does not exist in the library".to_owned(),
            Self::TagNotFound => "the tag does not exist in the library".to_owned(),
            Self::AnnotationNotFound => "the annotation no longer exists".to_owned(),
            Self::FolderInsideItself => "a folder cannot be inside itself".to_owned(),
            Self::EmptyName => "the name is empty".to_owned(),
            Self::EmptyAnnotation => "the annotation is empty".to_owned(),
            Self::ChangedSince => {
                "something changed after this operation, so it cannot be undone".to_owned()
            }
            Self::NothingToUndo => "there is nothing left to undo or redo".to_owned(),
            Self::UnreadableQuery(cause) => {
                format!("the saved search could not be read: {cause}")
            }
        }
    }

    pub const fn next_step(&self) -> &'static str {
        match self {
            Self::Database(_) => "check the library with `rookery check`",
            Self::File { .. } => "make sure the disk is connected and that you have permission",
            Self::AppTooOld { .. } => "update the app",
            Self::OutdatedFormat { .. } => {
                "open it in an up-to-date app or use `rookery repair`, which makes a backup first"
            }
            Self::MadeByTestVersion => "open it with Rookery 0.2.0",
            Self::LibraryNotFound { .. } => "connect the disk or choose the new folder",
            Self::LostDatabase { .. } => {
                "if the folder is still being copied or synced, wait for it to finish and check that the database arrived. If it does not arrive, quit the apps and use `rookery repair`, which goes back to the best backup"
            }
            Self::ReplacedDatabase { .. } => {
                "quit the app, open it again, and check what is in the library before making the change again"
            }
            Self::LostJournal { .. } => {
                "quit the apps, which saves the changes made before this one, open them again, and check what is in the library"
            }
            Self::BackupInsideLibrary => "choose another folder",
            Self::UnreadableBackup { .. } => "choose another backup",
            Self::FolderNotEmpty { .. } => "choose an empty folder",
            Self::LibraryInUse => "quit the apps and try again",
            Self::DiskFull { .. } => "free up space and try again",
            Self::MissingOriginal => "add the file again",
            Self::ItemNotFound
            | Self::FolderNotFound
            | Self::TagNotFound
            | Self::AnnotationNotFound => "refresh the list",
            Self::FolderInsideItself => "choose another place",
            Self::EmptyName | Self::EmptyAnnotation => "enter at least one letter",
            Self::ChangedSince => "change back by hand whatever you want to restore",
            Self::NothingToUndo => "you do not need to do anything",
            Self::UnreadableQuery(_) => "create the search again",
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
            Self::Database(cause) => Some(cause),
            Self::File { cause, .. } => Some(cause),
            Self::UnreadableQuery(cause) => Some(cause),
            _ => None,
        }
    }
}

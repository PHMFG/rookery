use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::ops::Deref;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::connection::{database_path, journal_path, open_for_writing};
use crate::{Effect, Error, journal, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    number: u64,
}

#[derive(Clone, Copy)]
enum Journal {
    NotKept,
    Empty,
    Started(FileIdentity),
}

struct DatabaseFiles {
    folder: PathBuf,
    identity: FileIdentity,
    journal: Journal,
}

pub(crate) struct OpenDatabase {
    connection: Connection,
    files: DatabaseFiles,
}

pub(crate) struct WriteTransaction<'a> {
    transaction: Transaction<'a>,
    files: &'a DatabaseFiles,
}

impl From<Metadata> for FileIdentity {
    fn from(data: Metadata) -> Self {
        Self {
            device: data.dev(),
            number: data.ino(),
        }
    }
}

impl FileIdentity {
    fn at(path: &Path) -> Result<Option<Self>, Error> {
        match fs::metadata(path) {
            Ok(data) => Ok(Some(data.into())),
            Err(cause) if cause.kind() == ErrorKind::NotFound => Ok(None),
            Err(cause) => Err(Error::file(path)(cause)),
        }
    }
}

impl Journal {
    fn on_disk(folder: &Path) -> Self {
        match fs::metadata(journal_path(folder)) {
            Err(_) => Self::NotKept,
            Ok(data) if data.len() == 0 => Self::Empty,
            Ok(data) => Self::Started(data.into()),
        }
    }
}

impl DatabaseFiles {
    fn require_unmoved(&self) -> Result<(), Error> {
        let path = database_path(&self.folder);
        match FileIdentity::at(&path)? {
            Some(present) if present == self.identity => self.require_same_journal(),
            Some(_) => Err(Error::ReplacedDatabase { path }),
            None if self.folder.is_dir() => Err(Error::LostDatabase { path }),
            None => Err(Error::LibraryNotFound {
                path: self.folder.clone(),
            }),
        }
    }

    fn require_same_journal(&self) -> Result<(), Error> {
        let path = journal_path(&self.folder);
        let is_same = match self.journal {
            Journal::NotKept => true,
            Journal::Empty => FileIdentity::at(&path)?.is_some(),
            Journal::Started(journal) => FileIdentity::at(&path)? == Some(journal),
        };
        if is_same {
            Ok(())
        } else {
            Err(Error::LostJournal { path })
        }
    }
}

impl OpenDatabase {
    pub fn open<T>(
        folder: &Path,
        prepare: impl FnOnce(&mut Connection) -> Result<T, Error>,
    ) -> Result<(Self, T), Error> {
        let path = database_path(folder);
        let before = fs::metadata(&path).ok().filter(|data| data.len() > 0);
        let mut connection = open_for_writing(folder)?;
        let prepared = prepare(&mut connection)?;
        let after = fs::metadata(&path).map_err(Error::file(&path))?;
        let identity = FileIdentity::from(before.unwrap_or(after));
        journal::start(&connection, folder, identity.number)?;
        let database = Self {
            connection,
            files: DatabaseFiles {
                folder: folder.to_path_buf(),
                identity,
                journal: Journal::on_disk(folder),
            },
        };
        database.require_unmoved()?;
        Ok((database, prepared))
    }

    pub fn require_unmoved(&self) -> Result<(), Error> {
        self.files.require_unmoved()
    }

    pub fn begin(&mut self) -> Result<WriteTransaction<'_>, Error> {
        self.files.require_unmoved()?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        Ok(WriteTransaction {
            transaction,
            files: &self.files,
        })
    }
}

impl Deref for OpenDatabase {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

impl WriteTransaction<'_> {
    pub fn finish(self, effect: Effect) -> Result<(), Error> {
        match effect {
            Effect::Apply => self.commit(),
            Effect::DryRun => Ok(self.transaction.rollback()?),
        }
    }

    pub fn commit(self) -> Result<(), Error> {
        self.transaction.commit()?;
        self.files.require_unmoved()
    }
}

impl<'a> Deref for WriteTransaction<'a> {
    type Target = Transaction<'a>;

    fn deref(&self) -> &Transaction<'a> {
        &self.transaction
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Author, Library};

    fn opened(folder: &Path) -> Library {
        Library::open_or_create(folder, Author::screen("test")).expect("the folder is new")
    }

    #[test]
    fn a_database_deleted_in_the_middle_of_a_write_is_not_reported_as_saved() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut library = opened(folder.path());
        let transaction = library.connection.begin().expect("it is in place");
        transaction
            .execute("INSERT INTO app_data VALUES ('test', 'key', x'00')", [])
            .expect("the transaction is open");
        fs::remove_file(database_path(folder.path())).expect("it exists");
        assert!(matches!(
            transaction.commit(),
            Err(Error::LostDatabase { .. })
        ));
    }

    #[test]
    fn a_database_replaced_while_it_opens_does_not_open() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        let other = tempfile::tempdir().expect("the temporary folder accepts writes");
        drop(opened(folder.path()));
        drop(opened(other.path()));
        let reply = OpenDatabase::open(folder.path(), |_| {
            fs::rename(database_path(other.path()), database_path(folder.path()))
                .map_err(Error::file(folder.path()))
        });
        assert!(matches!(reply, Err(Error::ReplacedDatabase { .. })));
        drop(reply);
        drop(opened(folder.path()));
        let backups = fs::read_dir(folder.path().join("backups")).expect("it was created");
        assert!(
            backups
                .filter_map(Result::ok)
                .any(|entry| { entry.file_name().to_string_lossy().starts_with("replaced-") })
        );
    }

    #[test]
    fn a_disk_that_keeps_no_journal_file_still_accepts_writes() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        drop(opened(folder.path()));
        let (mut database, ()) = OpenDatabase::open(folder.path(), |connection| {
            connection
                .execute_batch("PRAGMA main.journal_mode = DELETE")
                .map_err(Error::from)
        })
        .expect("the database is in place");
        assert!(!journal_path(folder.path()).exists());
        let transaction = database.begin().expect("the database is in place");
        assert!(transaction.commit().is_ok());
    }
}

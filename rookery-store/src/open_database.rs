use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::ops::Deref;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::connection::{database_path, journal_path, open_for_writing};
use crate::{Effect, Error, migration};

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    number: u64,
}

struct DatabaseFiles {
    folder: PathBuf,
    identity: FileIdentity,
    has_journal: bool,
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

impl DatabaseFiles {
    fn require_unmoved(&self) -> Result<(), Error> {
        if self.read_identity(&database_path(&self.folder))? != self.identity {
            return Err(Error::ReplacedDatabase {
                path: database_path(&self.folder),
            });
        }
        if self.has_journal {
            self.read_identity(&journal_path(&self.folder))?;
        }
        Ok(())
    }

    fn read_identity(&self, path: &Path) -> Result<FileIdentity, Error> {
        let data = fs::metadata(path).map_err(|cause| match cause.kind() {
            ErrorKind::NotFound if self.folder.is_dir() => Error::LostDatabase {
                path: path.to_path_buf(),
            },
            ErrorKind::NotFound => Error::LibraryNotFound {
                path: self.folder.clone(),
            },
            _ => Error::file(path)(cause),
        })?;
        Ok(data.into())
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
        let database = Self {
            connection,
            files: DatabaseFiles {
                folder: folder.to_path_buf(),
                identity: before.unwrap_or(after).into(),
                has_journal: journal_path(folder).exists(),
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

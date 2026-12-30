use std::cell::Cell;
use std::fs::{self, File, Metadata};
use std::io::ErrorKind;
use std::ops::Deref;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::connection::{database_path, journal_path, open_for_writing};
use crate::journal::{JournalFiles, JournalIdentity, Note, Place};
use crate::session::SharedConnection;
use crate::{Effect, Error, journal, migration};

const LOOKS_AT_A_CHANGING_JOURNAL: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    number: u64,
}

struct DatabaseFiles {
    folder: PathBuf,
    identity: FileIdentity,
    place: Place,
    journal: Option<File>,
    index: Option<i64>,
    noted: Cell<Option<JournalIdentity>>,
}

pub(crate) struct OpenDatabase {
    connection: SharedConnection,
    files: DatabaseFiles,
}

pub(crate) struct WriteTransaction<'a> {
    transaction: Transaction<'a>,
    database: &'a OpenDatabase,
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

fn open_journal(folder: &Path) -> Result<Option<File>, Error> {
    let path = journal_path(folder);
    match File::open(&path) {
        Ok(journal) => Ok(Some(journal)),
        Err(cause) if cause.kind() == ErrorKind::NotFound => Ok(None),
        Err(cause) => Err(Error::file(path)(cause)),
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
        let Some(journal) = &self.journal else {
            return Ok(());
        };
        let path = journal_path(&self.folder);
        for _ in 0..LOOKS_AT_A_CHANGING_JOURNAL {
            let opened = journal.metadata().map_err(Error::file(&path))?;
            if FileIdentity::at(&path)? == Some(opened.into()) {
                return Ok(());
            }
        }
        Err(Error::LostJournal { path })
    }

    fn require_journal(&self, noted: Option<JournalFiles>) -> Result<(), Error> {
        let path = journal_path(&self.folder);
        let opened = match &self.journal {
            Some(journal) => Some(journal.metadata().map_err(Error::file(&path))?),
            None => None,
        };
        let is_noted = noted.is_none_or(|files| {
            opened.is_some_and(|data| JournalIdentity::of(&data).is_same_file(files.journal))
        });
        if is_noted {
            Ok(())
        } else {
            Err(Error::LostJournal { path })
        }
    }

    fn note_journal(&self) -> Result<(), Error> {
        let Some(journal) = &self.journal else {
            return Ok(());
        };
        let data = journal
            .metadata()
            .map_err(Error::file(journal_path(&self.folder)))?;
        let present = JournalIdentity::with_content(&data);
        if let Some(journal) = present
            && present != self.noted.get()
        {
            let note = Note {
                database: self.identity.number,
                place: self.place,
                files: Some(JournalFiles {
                    journal,
                    index: self.index,
                }),
                put_back: Note::remembered(&self.folder).and_then(|note| note.put_back),
            };
            note.remember(&self.folder)?;
            self.noted.set(present);
        }
        Ok(())
    }
}

impl OpenDatabase {
    pub fn open<T>(
        folder: &Path,
        prepare: impl FnOnce(&mut Connection) -> Result<T, Error>,
    ) -> Result<(Self, T), Error> {
        let path = database_path(folder);
        let before = fs::metadata(&path).ok().filter(|data| data.len() > 0);
        let mut connection = SharedConnection::enter(folder, open_for_writing)?;
        let prepared = prepare(&mut connection)?;
        let after = fs::metadata(&path).map_err(Error::file(&path))?;
        let identity = FileIdentity::from(before.unwrap_or(after));
        journal::start(&connection, folder);
        connection.note_new_journal()?;
        let noted = connection.files();
        let place_noted = connection.place();
        let database = Self {
            connection,
            files: DatabaseFiles {
                folder: folder.to_path_buf(),
                identity,
                place: place_noted,
                journal: open_journal(folder)?,
                index: noted.and_then(|files| files.index),
                noted: Cell::new(None),
            },
        };
        let place = database
            .files
            .require_journal(noted)
            .and_then(|()| database.files.note_journal())
            .and_then(|()| database.files.require_unmoved());
        database.saving_what_was_lost(place)?;
        Ok((database, prepared))
    }

    pub fn require_unmoved(&self) -> Result<(), Error> {
        self.saving_what_was_lost(self.files.require_unmoved())
    }

    fn saving_what_was_lost(&self, place: Result<(), Error>) -> Result<(), Error> {
        if matches!(place, Err(Error::LostJournal { .. })) {
            self.connection.put_journal_back();
        }
        place
    }

    pub fn begin(&mut self) -> Result<WriteTransaction<'_>, Error> {
        self.require_unmoved()?;
        self.files.note_journal()?;
        let transaction =
            Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        Ok(WriteTransaction {
            transaction,
            database: self,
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
        let _the_next_write_notes_it = self.database.files.note_journal();
        self.database.require_unmoved()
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
    fn a_database_deleted_before_it_opens_is_not_created_again() {
        let folder = tempfile::tempdir().expect("the temporary folder accepts writes");
        drop(opened(folder.path()));
        fs::remove_file(database_path(folder.path())).expect("it exists");
        let reply = OpenDatabase::open(folder.path(), |_| Ok(()));
        assert!(matches!(reply, Err(Error::LostDatabase { .. })));
        assert!(!database_path(folder.path()).exists());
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

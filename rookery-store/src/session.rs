use std::fs::{self, File, TryLockError};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use rusqlite::config::DbConfig;

use crate::Error;
use crate::connection::{database_path, journal_path};
use crate::journal::{self, JournalFiles, JournalIdentity, Note};

const TIME_TO_CLOSE: Duration = Duration::from_millis(500);
const TIME_FOR_A_WATCHER_TO_SAVE: Duration = Duration::from_millis(1_200);
const PAUSE: Duration = Duration::from_millis(5);
const JOURNAL_MODE: &str = "wal";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    InPlace,
    Changing,
    LostJournal,
    AnotherDatabase,
    NoDatabase,
}

pub(crate) struct SharedConnection {
    connection: Connection,
    folder: PathBuf,
    note: Note,
    _lock: Option<File>,
}

struct Visit {
    lock: Option<File>,
    expected: Option<Note>,
}

enum Refusal {
    ForNow(Standing),
    Failed(Error),
}

impl From<Standing> for Refusal {
    fn from(standing: Standing) -> Self {
        Self::ForNow(standing)
    }
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl Standing {
    fn of(noted: Note, folder: &Path) -> Self {
        let Some(present) = Note::on_disk(folder) else {
            return Self::NoDatabase;
        };
        if present.database != noted.database {
            return Self::AnotherDatabase;
        }
        match (noted.files, present.files) {
            (None, _) => Self::InPlace,
            (Some(noted), Some(present)) if present.are_the_same_as(noted) => Self::InPlace,
            _ => Self::LostJournal,
        }
    }

    fn error(self, folder: &Path) -> Error {
        let path = database_path(folder);
        match self {
            Self::InPlace | Self::Changing => Error::LibraryInUse,
            Self::LostJournal => Error::LostJournal {
                path: journal_path(folder),
            },
            Self::AnotherDatabase => Error::ReplacedDatabase { path },
            Self::NoDatabase if folder.is_dir() => Error::LostDatabase { path },
            Self::NoDatabase => Error::LibraryNotFound {
                path: folder.to_path_buf(),
            },
        }
    }
}

struct Patience {
    since: Instant,
}

impl Patience {
    fn new() -> Self {
        Self {
            since: Instant::now(),
        }
    }

    fn wait(&self, standing: Standing, folder: &Path) -> Result<(), Error> {
        let limit = match standing {
            Standing::LostJournal => TIME_FOR_A_WATCHER_TO_SAVE,
            _ => TIME_TO_CLOSE,
        };
        if self.since.elapsed() >= limit {
            return Err(standing.error(folder));
        }
        thread::sleep(PAUSE);
        Ok(())
    }
}

fn is_taken(attempt: Result<(), TryLockError>) -> bool {
    matches!(attempt, Err(TryLockError::WouldBlock))
}

fn is_someone_inside(folder: &Path) -> bool {
    File::open(folder).is_ok_and(|lock| is_taken(lock.try_lock()))
}

fn note_of_those_inside(folder: &Path) -> Result<Note, Standing> {
    let complete = |note: &Note| note.files.is_some_and(|files| files.index.is_some());
    let note = Note::remembered(folder)
        .or_else(|| Note::on_disk(folder).filter(complete))
        .ok_or(Standing::LostJournal)?;
    match Standing::of(note, folder) {
        Standing::InPlace => Ok(note),
        other => Err(other),
    }
}

pub(crate) fn require_in_place(folder: &Path) -> Result<Option<Note>, Error> {
    let patience = Patience::new();
    loop {
        match note_of_those_inside(folder) {
            Ok(note) => return Ok(Some(note)),
            Err(Standing::NoDatabase) => return Ok(None),
            Err(_) if !is_someone_inside(folder) => return Ok(None),
            Err(standing) => patience.wait(standing, folder)?,
        }
    }
}

pub(crate) fn require_unchanged(folder: &Path, before: Option<Note>) -> Result<(), Error> {
    match before {
        Some(note) if Standing::of(note, folder) != Standing::InPlace => {
            keep_for_the_next(note, folder);
            require_in_place(folder).map(drop)
        }
        _ => Ok(()),
    }
}

fn keep_for_the_next(note: Note, folder: &Path) {
    if Note::remembered(folder).is_none() {
        let _the_files_themselves_are_compared = note.remember(folder);
    }
}

fn connect(
    folder: &Path,
    open: impl Fn(&Path) -> Result<Connection, Error>,
) -> Result<(Connection, bool), Error> {
    let connection = open(folder)?;
    connection.query_row("PRAGMA main.schema_version", [], |_| Ok(()))?;
    let keeps_a_journal = keeps_a_journal(&connection)?;
    Ok((connection, keeps_a_journal))
}

fn keeps_a_journal(connection: &Connection) -> Result<bool, Error> {
    let mode: String = connection.query_row("PRAGMA main.journal_mode", [], |row| row.get(0))?;
    Ok(mode == JOURNAL_MODE)
}

fn leave_the_journal_alone(connection: &Connection) {
    let _closing_goes_on =
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true);
}

impl Visit {
    fn begin(folder: &Path) -> Result<Self, Refusal> {
        let lock = File::open(folder).ok();
        let is_refused = |attempt: fn(&File) -> Result<(), TryLockError>| {
            lock.as_ref().is_some_and(|lock| is_taken(attempt(lock)))
        };
        if !is_refused(File::try_lock) {
            journal::set_foreign_aside_in_turn(folder)?;
            return Ok(Self {
                lock,
                expected: None,
            });
        }
        if is_refused(File::try_lock_shared) {
            return Err(Refusal::ForNow(Standing::Changing));
        }
        let expected = Some(note_of_those_inside(folder)?);
        Ok(Self { lock, expected })
    }

    fn standing(&self, folder: &Path) -> Standing {
        match self.expected {
            Some(note) => Standing::of(note, folder),
            None if database_path(folder).is_file() => Standing::InPlace,
            None => Standing::NoDatabase,
        }
    }

    fn joined(&self, folder: &Path, keeps_a_journal: bool) -> Result<Note, Standing> {
        let present = Note::on_disk(folder).ok_or(Standing::NoDatabase)?;
        match self.standing(folder) {
            Standing::InPlace if journal::is_foreign(folder) => Err(Standing::AnotherDatabase),
            Standing::InPlace if keeps_a_journal && present.files.is_none() => {
                Err(Standing::LostJournal)
            }
            Standing::InPlace => Ok(present),
            other => Err(other),
        }
    }

    fn enter(
        self,
        folder: &Path,
        open: impl Fn(&Path) -> Result<Connection, Error>,
    ) -> Result<SharedConnection, Refusal> {
        let connected = connect(folder, open);
        let joined = match &connected {
            Ok((_, keeps_a_journal)) => self.joined(folder, *keeps_a_journal),
            Err(_) => Err(self.standing(folder)),
        };
        if let Some(note) = self.expected {
            keep_for_the_next(note, folder);
        }
        match (connected, joined) {
            (Ok((connection, _)), Ok(note)) => {
                if self
                    .expected
                    .is_none_or(|expected| expected.files.is_none())
                {
                    let _the_files_themselves_are_compared = note.remember(folder);
                }
                Ok(SharedConnection {
                    connection,
                    folder: folder.to_path_buf(),
                    note,
                    _lock: self.lock.filter(|lock| lock.lock_shared().is_ok()),
                })
            }
            (Ok((connection, _)), Err(standing)) => {
                leave_the_journal_alone(&connection);
                Err(Refusal::ForNow(standing))
            }
            (Err(Error::Database(_)), Err(standing)) if standing != Standing::InPlace => {
                Err(Refusal::ForNow(standing))
            }
            (Err(error), _) => Err(Refusal::Failed(error)),
        }
    }
}

impl SharedConnection {
    pub fn enter(
        folder: &Path,
        open: impl Fn(&Path) -> Result<Connection, Error>,
    ) -> Result<Self, Error> {
        let patience = Patience::new();
        loop {
            match Visit::begin(folder).and_then(|visit| visit.enter(folder, &open)) {
                Ok(shared) => return Ok(shared),
                Err(Refusal::ForNow(standing)) => patience.wait(standing, folder)?,
                Err(Refusal::Failed(error)) => return Err(error),
            }
        }
    }

    pub fn without_a_trace(
        folder: &Path,
        open: impl Fn(&Path) -> Result<Connection, Error>,
    ) -> Result<Self, Error> {
        let (connection, _) = connect(folder, open)?;
        let note = Note::on_disk(folder).ok_or_else(|| Standing::NoDatabase.error(folder))?;
        Ok(Self {
            connection,
            folder: folder.to_path_buf(),
            note,
            _lock: None,
        })
    }

    pub fn note_new_journal(&mut self) -> Result<(), Error> {
        let files = if keeps_a_journal(&self.connection)? {
            let on_disk = || Note::on_disk(&self.folder).and_then(|note| note.files);
            self.note.files.or_else(on_disk)
        } else {
            None
        };
        if files.is_some() != self.note.files.is_some() {
            self.note.files = files;
            let _the_files_themselves_are_compared = self.note.remember(&self.folder);
        }
        Ok(())
    }

    pub fn require_unmoved(&self) -> Result<(), Error> {
        let standing = Standing::of(self.note, &self.folder);
        match standing {
            Standing::InPlace | Standing::Changing => Ok(()),
            Standing::NoDatabase => self.require_database(),
            Standing::AnotherDatabase => Err(standing.error(&self.folder)),
            Standing::LostJournal => {
                self.save_lost_journal();
                Err(standing.error(&self.folder))
            }
        }
    }

    fn require_database(&self) -> Result<(), Error> {
        let path = database_path(&self.folder);
        match path.try_exists() {
            Ok(true) => Ok(()),
            Ok(false) if self.folder.is_dir() => Err(Error::LostDatabase { path }),
            Ok(false) => Err(Error::LibraryNotFound {
                path: self.folder.clone(),
            }),
            Err(cause) => Err(Error::file(path)(cause)),
        }
    }

    pub fn save_lost_journal(&self) {
        let patience = Instant::now();
        while !self.has_changes_in_another_journal()
            && !self.copy_journal_to_the_database().unwrap_or(false)
            && patience.elapsed() < TIME_TO_CLOSE
        {
            thread::sleep(PAUSE);
        }
    }

    fn copy_journal_to_the_database(&self) -> rusqlite::Result<bool> {
        self.connection
            .query_row("PRAGMA main.wal_checkpoint(PASSIVE)", [], |row| {
                let is_busy: bool = row.get(0)?;
                let (in_the_journal, copied): (i64, i64) = (row.get(1)?, row.get(2)?);
                Ok(!is_busy && copied == in_the_journal)
            })
    }

    pub const fn files(&self) -> Option<JournalFiles> {
        self.note.files
    }

    fn has_changes_in_another_journal(&self) -> bool {
        self.note.files.is_some_and(|files| {
            fs::metadata(journal_path(&self.folder))
                .ok()
                .and_then(|journal| JournalIdentity::with_content(&journal))
                .is_some_and(|present| !present.is_same_file(files.journal))
        })
    }
}

impl Deref for SharedConnection {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

impl DerefMut for SharedConnection {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }
}

impl Drop for SharedConnection {
    fn drop(&mut self) {
        if self.has_changes_in_another_journal() {
            leave_the_journal_alone(&self.connection);
        }
    }
}

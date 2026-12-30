use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rusqlite::Connection;
use rusqlite::config::DbConfig;

use crate::Error;
use crate::connection::{database_path, journal_path};
use crate::journal::{self, JournalFiles, JournalIdentity, Note, Place};
use crate::kept_journal::{self, Presence};

const TRIES_WHILE_SOMEONE_CLOSES: u32 = 80;
const TRIES_WHILE_THE_JOURNAL_IS_GONE: u32 = 320;
const TRIES_WHILE_SOMEONE_OPENS: u32 = 3200;
const PAUSE: Duration = Duration::from_millis(5);
const JOURNAL_MODE: &str = "wal";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    journal: Option<File>,
    presence: Presence,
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
            Self::NoDatabase => Error::LostDatabase { path },
        }
    }
}

struct Patience {
    tries: BTreeMap<Standing, u32>,
    is_put_back: bool,
}

impl Patience {
    const fn new() -> Self {
        Self {
            tries: BTreeMap::new(),
            is_put_back: false,
        }
    }

    const fn most_tries(&self, standing: Standing) -> u32 {
        match standing {
            Standing::LostJournal if !self.is_put_back => TRIES_WHILE_THE_JOURNAL_IS_GONE,
            Standing::Changing => TRIES_WHILE_SOMEONE_OPENS,
            _ => TRIES_WHILE_SOMEONE_CLOSES,
        }
    }

    fn wait(&mut self, standing: Standing, folder: &Path) -> Result<(), Error> {
        let is_lost = standing == Standing::LostJournal;
        if is_lost && !self.is_put_back && journal::is_put_back(folder) {
            self.is_put_back = true;
            self.tries.clear();
        }
        let most_tries = self.most_tries(standing);
        let tries = self.tries.entry(standing).or_default();
        if *tries >= most_tries {
            return Err(standing.error(folder));
        }
        *tries += 1;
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

fn is_someone_opening(folder: &Path) -> bool {
    File::open(folder).is_ok_and(|lock| is_taken(lock.try_lock_shared()))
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
    let mut patience = Patience::new();
    loop {
        match note_of_those_inside(folder) {
            Ok(note) => return Ok(Some(note)),
            Err(Standing::NoDatabase) => return Ok(None),
            Err(_) if !is_someone_inside(folder) => return Ok(None),
            Err(_) if is_someone_opening(folder) => patience.wait(Standing::Changing, folder)?,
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

fn open_journal(folder: &Path, note: Note) -> Option<File> {
    let noted = note.files?.journal;
    let journal = File::open(journal_path(folder)).ok()?;
    let opened = JournalIdentity::of(&journal.metadata().ok()?);
    opened.is_same_file(noted).then_some(journal)
}

pub(crate) fn leave_the_journal_alone(connection: &Connection) {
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
            journal::require_its_own_journal_in_turn(folder)?;
            kept_journal::bring_back_in_turn(folder)?;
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

    fn joined(
        &self,
        folder: &Path,
        keeps_a_journal: bool,
    ) -> Result<(Note, Option<File>), Standing> {
        let present = Note::on_disk(folder).ok_or(Standing::NoDatabase)?;
        match self.standing(folder) {
            Standing::InPlace if journal::is_foreign(folder) => Err(Standing::AnotherDatabase),
            Standing::InPlace if keeps_a_journal && present.files.is_none() => {
                Err(Standing::LostJournal)
            }
            Standing::InPlace => {
                let journal = open_journal(folder, present);
                if journal.is_none() && present.files.is_some() {
                    return Err(Standing::LostJournal);
                }
                Ok((present, journal))
            }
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
            (Ok((connection, _)), Ok((note, journal))) => {
                if self
                    .expected
                    .is_none_or(|expected| expected.files.is_none())
                {
                    let _the_files_themselves_are_compared = note.remember(folder);
                }
                let lock = self.lock.filter(|lock| lock.lock_shared().is_ok());
                let presence = Presence::new(lock, folder.to_path_buf());
                presence.keep(note.files.map(|files| files.journal));
                Ok(SharedConnection {
                    connection,
                    folder: folder.to_path_buf(),
                    note,
                    journal,
                    presence,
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
        let mut patience = Patience::new();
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
            journal: None,
            presence: Presence::new(File::open(folder).ok(), folder.to_path_buf()),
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
            self.journal = open_journal(&self.folder, self.note);
            self.presence.keep(files.map(|files| files.journal));
            let _the_files_themselves_are_compared = self.note.remember(&self.folder);
        }
        Ok(())
    }

    pub fn require_journal(&self) -> Result<(), Error> {
        let standing = Standing::of(self.note, &self.folder);
        if standing != Standing::LostJournal {
            return Ok(());
        }
        self.put_journal_back();
        Err(standing.error(&self.folder))
    }

    pub fn put_journal_back(&self) {
        if let Some(journal) = &self.journal {
            let _the_message_asks_to_check_what_is_there =
                journal::put_back(&self.folder, self.note, journal);
        }
    }

    pub const fn place(&self) -> Place {
        self.note.place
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
        match Standing::of(self.note, &self.folder) {
            Standing::LostJournal => self.put_journal_back(),
            Standing::InPlace => self.presence.leave_in_order(),
            _ => {}
        }
        if self.has_changes_in_another_journal() {
            leave_the_journal_alone(&self.connection);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::connection::open_for_reading;
    use crate::{Author, CheckDepth, Library, Problem, Reader, check};

    const BEFORE: usize = 145;

    fn library(folder: &Path) -> Library {
        Library::open_or_create(folder, Author::screen("test")).expect("it is in place")
    }

    fn folders_after_a_change_while_one_opens_and_the_other_closes(
        folder: &Path,
        change: impl Fn(),
    ) -> usize {
        drop(library(folder));
        let held = RefCell::new(Some(Reader::open(folder).expect("it is in place")));
        for number in 0..BEFORE {
            library(folder)
                .create_folder(&number.to_string(), None)
                .expect("it is in place");
        }
        let opened = SharedConnection::enter(folder, |folder| {
            let held = held.take();
            if held.is_some() {
                change();
            }
            let connection = open_for_reading(folder)?;
            let _it_may_see_a_mixed_database =
                connection.query_row("PRAGMA main.schema_version", [], |_| Ok(()));
            drop(held);
            Ok(connection)
        });
        drop(opened.expect("nobody else is in the library"));
        let report = check(folder, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert!(!report.problems.contains(&Problem::DamagedDatabase));
        let folders = Reader::open(folder).and_then(|reader| reader.folders());
        folders.expect("it reads").len()
    }

    #[test]
    fn a_journal_deleted_while_one_opens_and_the_other_closes_loses_nothing() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        let folders = folders_after_a_change_while_one_opens_and_the_other_closes(folder, || {
            fs::remove_file(journal_path(folder)).expect("the library is open");
        });
        assert_eq!(folders, BEFORE);
    }

    #[test]
    fn an_opening_held_by_the_disk_tries_again() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        drop(library(folder));
        let held = RefCell::new(Some(Reader::open(folder).expect("it is in place")));
        let opened = SharedConnection::enter(folder, |folder| {
            if let Some(held) = held.take() {
                drop(held);
                thread::sleep(Duration::from_millis(2100));
            }
            open_for_reading(folder)
        });
        assert!(opened.is_ok());
    }

    #[test]
    fn whoever_arrives_waits_for_a_slow_opening_of_someone_else() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        drop(library(folder));
        let opening = File::open(folder).expect("it is in place");
        opening.lock().expect("nobody else is in the library");
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(2600));
                drop(opening);
            });
            let reply = Reader::open(folder).map(drop);
            assert!(reply.is_ok(), "{reply:?}");
        });
    }

    #[test]
    fn the_wait_for_one_reason_does_not_shorten_the_wait_for_another() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let mut patience = Patience::new();
        for _ in 0..150 {
            let reply = patience.wait(Standing::LostJournal, inside.path());
            reply.expect("someone may be closing the library");
        }
        assert!(patience.wait(Standing::Changing, inside.path()).is_ok());
    }

    #[test]
    fn a_database_replaced_while_one_opens_and_the_other_closes_is_not_changed() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let other = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        drop(library(other.path()));
        let folders = folders_after_a_change_while_one_opens_and_the_other_closes(folder, || {
            fs::rename(database_path(other.path()), database_path(folder))
                .expect("both are in the temporary folder");
        });
        assert_eq!(folders, 0);
    }
}

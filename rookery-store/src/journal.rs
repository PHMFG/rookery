use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind, Seek, SeekFrom};
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{FileExt, MetadataExt as _};
use std::path::Path;

use rusqlite::Connection;

use crate::backup::{backups_folder, set_database_aside, with_suffix};
use crate::connection::{database_path, index_path, journal_path, now, use_lock_path};
use crate::{Error, ItemId, original};

const NANOSECONDS: i64 = 1_000_000_000;
const NO_JOURNAL: &str = "none";
const UNKNOWN: &str = "-";
const WORDS_BEFORE_THE_PLACE: usize = 6;
const NOTE_SIZE: usize = 192;
pub(crate) const SIDECARS: [&str; 2] = ["-wal", "-shm"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct JournalIdentity {
    number: u64,
    created: i64,
}

#[derive(Clone, Copy)]
pub(crate) struct JournalFiles {
    pub journal: JournalIdentity,
    pub index: Option<i64>,
}

#[derive(Clone, Copy)]
pub(crate) struct Place {
    database_created: Option<i64>,
    folder: Option<u64>,
}

#[derive(Clone, Copy)]
pub(crate) struct Note {
    pub database: u64,
    pub place: Place,
    pub files: Option<JournalFiles>,
    pub put_back: Option<PutBack>,
}

#[derive(Clone, Copy)]
pub(crate) struct PutBack {
    created: i64,
    number: Option<u64>,
}

impl PutBack {
    fn of(journal: &Metadata) -> Self {
        Self {
            created: created(journal),
            number: Some(journal.ino()),
        }
    }

    fn remembered<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        Some(Self {
            created: words.next()?.parse().ok()?,
            number: words.next().and_then(|word| word.parse().ok()),
        })
    }

    fn is(self, journal: JournalIdentity) -> bool {
        self.created == journal.created && self.number.is_none_or(|number| number == journal.number)
    }
}

fn created(file: &Metadata) -> i64 {
    file.st_birthtime()
        .saturating_mul(NANOSECONDS)
        .saturating_add(file.st_birthtime_nsec())
}

pub(crate) fn index_on_disk(folder: &Path) -> Option<i64> {
    fs::metadata(index_path(folder)).ok().as_ref().map(created)
}

impl JournalIdentity {
    pub(crate) fn of(journal: &Metadata) -> Self {
        Self {
            number: journal.ino(),
            created: created(journal),
        }
    }

    pub(crate) fn with_content(journal: &Metadata) -> Option<Self> {
        (journal.len() > 0).then(|| Self::of(journal))
    }

    pub(crate) fn is_same_file(self, other: Self) -> bool {
        self.created == other.created
    }
}

impl Place {
    fn remembered<'a>(words: &mut impl Iterator<Item = &'a str>) -> Self {
        Self {
            database_created: words.next().and_then(|word| word.parse().ok()),
            folder: words.next().and_then(|word| word.parse().ok()),
        }
    }

    fn words(self) -> String {
        let created = self
            .database_created
            .map_or(UNKNOWN.to_owned(), |time| time.to_string());
        let folder = self
            .folder
            .map_or(UNKNOWN.to_owned(), |number| number.to_string());
        format!("{created} {folder}")
    }

    fn has_another_database(self, before: Self) -> bool {
        let is_the_same_folder = before.folder.is_some() && self.folder == before.folder;
        let is_the_same_age = self.database_created == before.database_created;
        is_the_same_folder && before.database_created.is_some() && !is_the_same_age
    }
}

impl JournalFiles {
    fn on_disk(folder: &Path) -> Option<Self> {
        let journal = fs::metadata(journal_path(folder)).ok()?;
        Some(Self {
            journal: JournalIdentity::of(&journal),
            index: index_on_disk(folder),
        })
    }

    fn remembered<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<Self> {
        Some(Self {
            journal: JournalIdentity {
                number: words.next()?.parse().ok()?,
                created: words.next()?.parse().ok()?,
            },
            index: words.next().and_then(|word| word.parse().ok()),
        })
    }

    pub(crate) fn are_the_same_as(self, noted: Self) -> bool {
        self.journal.is_same_file(noted.journal)
            && (noted.index.is_none() || noted.index == self.index)
    }
}

impl Note {
    pub(crate) fn on_disk(folder: &Path) -> Option<Self> {
        let database = fs::metadata(database_path(folder)).ok()?;
        Some(Self {
            database: database.ino(),
            place: Place {
                database_created: Some(created(&database)),
                folder: fs::metadata(folder).ok().map(|data| data.ino()),
            },
            files: JournalFiles::on_disk(folder),
            put_back: None,
        })
    }

    pub(crate) fn remembered(folder: &Path) -> Option<Self> {
        let text = fs::read_to_string(use_lock_path(folder)).ok()?;
        let mut words = text.split_whitespace();
        let database = words.next()?.parse().ok()?;
        let mut words = words.peekable();
        let files = match words.peek()? {
            &NO_JOURNAL => None,
            _ => Some(JournalFiles::remembered(&mut words)?),
        };
        Some(Self {
            database,
            files,
            put_back: PutBack::remembered(&mut words),
            place: Place::remembered(&mut text.split_whitespace().skip(WORDS_BEFORE_THE_PLACE)),
        })
    }

    pub(crate) fn remember(self, folder: &Path) -> Result<(), Error> {
        let database = self.database;
        let Some(JournalFiles { journal, index }) = self.files else {
            return write_note(folder, &format!("{database} {NO_JOURNAL}\n"));
        };
        let JournalIdentity { number, created } = journal;
        let word = |time: Option<i64>| time.map_or(UNKNOWN.to_owned(), |time| time.to_string());
        let index = word(index);
        let place = self.place.words();
        let put_back = word(self.put_back.map(|it| it.created));
        let put_back_number = self
            .put_back
            .and_then(|it| it.number)
            .map_or(UNKNOWN.to_owned(), |number| number.to_string());
        write_note(
            folder,
            &format!(
                "{database} {number} {created} {index} {put_back} {put_back_number} {place}\n"
            ),
        )
    }
}

pub(crate) fn start(connection: &Connection, folder: &Path) {
    let is_empty = fs::metadata(journal_path(folder)).is_ok_and(|data| data.len() == 0);
    if is_empty {
        let _another_app_may_be_writing = connection.pragma_update(None, "user_version", 0);
    }
}

pub(crate) fn forget_owner(folder: &Path) -> Result<(), Error> {
    write_note(folder, "")
}

fn write_note(folder: &Path, text: &str) -> Result<(), Error> {
    let path = use_lock_path(folder);
    File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .and_then(|file| file.write_all_at(format!("{text:<NOTE_SIZE$}").as_bytes(), 0))
        .map_err(Error::file(path))
}

pub(crate) fn require_its_own_journal(folder: &Path) -> Result<(), Error> {
    if owner(folder) == Owner::ThisDatabase {
        return Ok(());
    }
    let inside = File::open(folder).map_err(Error::file(folder))?;
    match inside.try_lock() {
        Ok(()) => require_its_own_journal_in_turn(folder),
        Err(_) => Ok(()),
    }
}

pub(crate) fn require_its_own_journal_in_turn(folder: &Path) -> Result<(), Error> {
    match owner(folder) {
        Owner::ThisDatabase => Ok(()),
        Owner::AnotherDatabase => set_journal_aside(folder),
        Owner::Unknown => {
            set_database_aside(folder)?;
            Note::on_disk(folder).map_or(Ok(()), |note| note.remember(folder))
        }
    }
}

fn set_journal_aside(folder: &Path) -> Result<(), Error> {
    let aside = backups_folder(folder)?.join(format!("replaced-{}.db", now()));
    for sidecar in SIDECARS {
        let from = with_suffix(&database_path(folder), sidecar);
        match fs::rename(&from, with_suffix(&aside, sidecar)) {
            Err(cause) if cause.kind() != ErrorKind::NotFound => {
                return Err(Error::file(from)(cause));
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn put_back(folder: &Path, note: Note, journal: &File) -> Result<(), Error> {
    let _some_disks_have_no_locks = journal.lock();
    let result = put_back_in_turn(folder, note, journal);
    let _it_was_locked_here = journal.unlock();
    result
}

fn put_back_in_turn(folder: &Path, note: Note, mut journal: &File) -> Result<(), Error> {
    let path = journal_path(folder);
    if is_already_there(folder, note, journal).map_err(Error::file(&path))? {
        return Ok(());
    }
    let incoming = original::incoming_folder(folder);
    fs::create_dir_all(&incoming).map_err(Error::file(&incoming))?;
    let temporary = incoming.join(ItemId::new().to_string());
    let placed = File::create_new(&temporary)
        .and_then(|mut copy| {
            journal.seek(SeekFrom::Start(0))?;
            io::copy(&mut journal, &mut copy)?;
            Ok((PutBack::of(&copy.metadata()?), copy))
        })
        .map_err(Error::file(&temporary))
        .and_then(|(put_back, copy)| {
            let put_back = Some(put_back);
            Note { put_back, ..note }.remember(folder)?;
            fs::rename(&temporary, &path).map_err(Error::file(&path))?;
            copy.sync_all().map_err(Error::file(&path))
        });
    if placed.is_err() {
        let _cleaning_removes_it_later = fs::remove_file(&temporary);
    }
    placed
}

fn is_already_there(folder: &Path, note: Note, mut journal: &File) -> io::Result<bool> {
    if journal.metadata()?.len() == 0 {
        return Ok(true);
    }
    let present = match File::open(journal_path(folder)) {
        Ok(present) => present,
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Ok(false),
        Err(cause) => return Err(cause),
    };
    let data = present.metadata()?;
    let is_from_before = note
        .files
        .is_some_and(|files| JournalIdentity::of(&data).is_same_file(files.journal));
    if data.len() == 0 || is_from_before {
        return Ok(is_from_before);
    }
    if !is_put_back(folder) {
        return Ok(true);
    }
    journal.seek(SeekFrom::Start(0))?;
    Ok(digest(journal)? == digest(&present)?)
}

pub(crate) fn is_put_back(folder: &Path) -> bool {
    let put_back = Note::remembered(folder).and_then(|note| note.put_back);
    let present = fs::metadata(journal_path(folder)).ok();
    put_back.is_some_and(|it| Some(it.created) == present.as_ref().map(created))
}

fn digest(content: &File) -> io::Result<blake3::Hash> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(content)?;
    Ok(hasher.finalize())
}

pub(crate) fn has_same_content(one: &Path, other: &Path) -> io::Result<bool> {
    let (one, other) = (File::open(one)?, File::open(other)?);
    Ok(one.metadata()?.len() == other.metadata()?.len() && digest(&one)? == digest(&other)?)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    ThisDatabase,
    AnotherDatabase,
    Unknown,
}

pub(crate) fn is_foreign(folder: &Path) -> bool {
    owner(folder) == Owner::AnotherDatabase
}

fn owner(folder: &Path) -> Owner {
    let journal = fs::metadata(journal_path(folder)).ok();
    let journal = journal.as_ref().and_then(JournalIdentity::with_content);
    let noted = Note::remembered(folder).and_then(|note| Some((note, note.files?)));
    let (Some(present), Some(journal), Some((before, files))) =
        (Note::on_disk(folder), journal, noted)
    else {
        return Owner::ThisDatabase;
    };
    if present.database == before.database {
        return Owner::ThisDatabase;
    }
    let is_the_noted = journal == files.journal || before.put_back.is_some_and(|it| it.is(journal));
    let was_created_with_it = journal.is_same_file(files.journal)
        || before
            .put_back
            .is_some_and(|it| it.created == journal.created);
    let has_another_database = present.place.has_another_database(before.place);
    match is_the_noted || was_created_with_it && has_another_database {
        true => Owner::AnotherDatabase,
        false => Owner::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::lock_opening;
    use crate::{Author, Library, Reader};

    #[test]
    fn whoever_repairs_sets_an_old_journal_aside_without_waiting_for_whoever_opens() {
        let inside = tempfile::tempdir().expect("the temporary folder accepts writes");
        let folder = inside.path();
        let library =
            || Library::open_or_create(folder, Author::screen("test")).expect("it is in place");
        drop(library());
        let database = Connection::open(database_path(folder)).expect("it is in place");
        crate::session::leave_the_journal_alone(&database);
        database
            .query_row("SELECT count(*) FROM folder", [], |_| Ok(()))
            .expect("it reads");
        library()
            .create_folder("one", None)
            .expect("it is in place");
        let copy = folder.join("copy");
        fs::copy(database_path(folder), &copy).expect("the folder accepts writes");
        drop(database);
        fs::rename(copy, database_path(folder)).expect("the folder accepts writes");
        let opening = lock_opening(folder).expect("nobody else opens it");
        assert!(is_foreign(folder));
        require_its_own_journal(folder).expect("it does not wait");
        assert!(!journal_path(folder).exists());
        drop(opening);
        assert!(Reader::open(folder).is_ok());
    }

    #[test]
    fn a_copy_made_in_the_same_instant_the_journal_was_created_has_every_change() {
        let place = tempfile::tempdir().expect("the temporary folder accepts writes");
        let (folder, copy) = (place.path().join("library"), place.path().join("copy"));
        let library =
            || Library::open_or_create(&folder, Author::screen("test")).expect("it is in place");
        drop(library());
        let _open = Reader::open(&folder).expect("it is in place");
        library()
            .create_folder("one", None)
            .expect("it is in place");
        fs::create_dir(&copy).expect("the folder accepts writes");
        for name in ["rookery.db", "rookery.db-wal", "thumbnails.db", "use.lock"] {
            let content = fs::read(folder.join(name)).expect("the library is open");
            fs::write(copy.join(name), content).expect("the folder accepts writes");
        }
        let created =
            |folder: &Path| fs::metadata(journal_path(folder)).and_then(|it| it.created());
        let instant = created(&folder).expect("the library is open");
        File::options()
            .write(true)
            .open(journal_path(&copy))
            .and_then(|journal| journal.set_modified(instant))
            .expect("the folder accepts writes");
        assert_eq!(created(&copy).expect("it was copied"), instant);
        let folders = Reader::open(&copy).and_then(|reader| reader.folders());
        assert_eq!(folders.expect("it reads").len(), 1);
    }
}

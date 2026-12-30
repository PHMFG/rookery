use std::fs::{self, File, Metadata};
use std::io::{self, ErrorKind, Seek, SeekFrom};
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{FileExt, MetadataExt as _};
use std::path::Path;

use rusqlite::Connection;

use crate::backup::{backups_folder, with_suffix};
use crate::connection::{
    database_path, index_path, journal_path, lock_opening, now, use_lock_path,
};
use crate::{Error, ItemId, original};

const NANOSECONDS: i64 = 1_000_000_000;
const NO_JOURNAL: &str = "none";
const UNKNOWN: &str = "-";
const NOTE_SIZE: usize = 128;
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
pub(crate) struct Note {
    pub database: u64,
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
        let put_back = word(self.put_back.map(|it| it.created));
        let put_back_number = self
            .put_back
            .and_then(|it| it.number)
            .map_or(UNKNOWN.to_owned(), |number| number.to_string());
        write_note(
            folder,
            &format!("{database} {number} {created} {index} {put_back} {put_back_number}\n"),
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

pub(crate) fn set_foreign_aside(folder: &Path) -> Result<(), Error> {
    if !is_foreign(folder) {
        return Ok(());
    }
    let _one_app_at_a_time = lock_opening(folder)?;
    set_foreign_aside_in_turn(folder)
}

pub(crate) fn set_foreign_aside_in_turn(folder: &Path) -> Result<(), Error> {
    if !is_foreign(folder) {
        return Ok(());
    }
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

pub(crate) fn is_foreign(folder: &Path) -> bool {
    let present = Note::on_disk(folder).zip(
        fs::metadata(journal_path(folder))
            .ok()
            .and_then(|journal| JournalIdentity::with_content(&journal)),
    );
    let before = Note::remembered(folder);
    match (present, before.and_then(|note| Some((note, note.files?)))) {
        (Some((present, journal)), Some((before, files))) => {
            let is_known =
                journal == files.journal || before.put_back.is_some_and(|it| it.is(journal));
            is_known && present.database != before.database
        }
        _ => false,
    }
}

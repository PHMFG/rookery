use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rusqlite::Connection;

use crate::Error;
use crate::backup::{backups_folder, with_suffix};
use crate::connection::{
    database_path, index_path, journal_path, lock_opening, now, use_lock_path,
};

const NANOSECONDS: i64 = 1_000_000_000;
const NO_JOURNAL: &str = "none";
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
}

fn created(file: &Metadata) -> i64 {
    file.st_birthtime()
        .saturating_mul(NANOSECONDS)
        .saturating_add(file.st_birthtime_nsec())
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
        let index = fs::metadata(index_path(folder)).ok();
        Some(Self {
            journal: JournalIdentity::of(&journal),
            index: index.as_ref().map(created),
        })
    }

    fn remembered<'a>(mut words: impl Iterator<Item = &'a str>) -> Option<Self> {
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
        })
    }

    pub(crate) fn remembered(folder: &Path) -> Option<Self> {
        let text = fs::read_to_string(use_lock_path(folder)).ok()?;
        let mut words = text.split_whitespace();
        let database = words.next()?.parse().ok()?;
        let mut words = words.peekable();
        let files = match words.peek()? {
            &NO_JOURNAL => None,
            _ => Some(JournalFiles::remembered(words)?),
        };
        Some(Self { database, files })
    }

    pub(crate) fn remember(self, folder: &Path) -> Result<(), Error> {
        let database = self.database;
        let Some(JournalFiles { journal, index }) = self.files else {
            return write_note(folder, &format!("{database} {NO_JOURNAL}\n"));
        };
        let JournalIdentity { number, created } = journal;
        let index = index.map_or_else(String::new, |index| index.to_string());
        write_note(folder, &format!("{database} {number} {created} {index}\n"))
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
    fs::write(&path, text).map_err(Error::file(path))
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

pub(crate) fn is_foreign(folder: &Path) -> bool {
    let present = Note::on_disk(folder).zip(
        fs::metadata(journal_path(folder))
            .ok()
            .and_then(|journal| JournalIdentity::with_content(&journal)),
    );
    let before = Note::remembered(folder);
    match (present, before.and_then(|note| Some((note, note.files?)))) {
        (Some((present, journal)), Some((before, files))) => {
            journal == files.journal && present.database != before.database
        }
        _ => false,
    }
}

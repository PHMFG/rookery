use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rusqlite::Connection;

use crate::Error;
use crate::backup::{backups_folder, with_suffix};
use crate::connection::{database_path, journal_path, lock_opening, now, use_lock_path};

const NANOSECONDS: i64 = 1_000_000_000;
pub(crate) const SIDECARS: [&str; 2] = ["-wal", "-shm"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct JournalIdentity {
    number: u64,
    created: i64,
}

struct Pair {
    database: u64,
    journal: JournalIdentity,
}

impl JournalIdentity {
    pub(crate) fn of(journal: &Metadata) -> Option<Self> {
        (journal.len() > 0).then(|| Self {
            number: journal.ino(),
            created: journal
                .st_birthtime()
                .saturating_mul(NANOSECONDS)
                .saturating_add(journal.st_birthtime_nsec()),
        })
    }
}

impl Pair {
    fn on_disk(folder: &Path) -> Option<Self> {
        let journal = fs::metadata(journal_path(folder)).ok()?;
        let database = fs::metadata(database_path(folder)).ok()?;
        Some(Self {
            database: database.ino(),
            journal: JournalIdentity::of(&journal)?,
        })
    }

    fn remembered(folder: &Path) -> Option<Self> {
        let text = fs::read_to_string(use_lock_path(folder)).ok()?;
        let mut numbers = text.split_whitespace();
        Some(Self {
            database: numbers.next()?.parse().ok()?,
            journal: JournalIdentity {
                number: numbers.next()?.parse().ok()?,
                created: numbers.next()?.parse().ok()?,
            },
        })
    }
}

pub(crate) fn start(connection: &Connection, folder: &Path) {
    let is_empty = fs::metadata(journal_path(folder)).is_ok_and(|data| data.len() == 0);
    if is_empty {
        let _another_app_may_be_writing = connection.pragma_update(None, "user_version", 0);
    }
}

pub(crate) fn note_owner(
    folder: &Path,
    database: u64,
    journal: JournalIdentity,
) -> Result<(), Error> {
    let JournalIdentity { number, created } = journal;
    remember(folder, &format!("{database} {number} {created}\n"))
}

pub(crate) fn forget_owner(folder: &Path) -> Result<(), Error> {
    remember(folder, "")
}

fn remember(folder: &Path, text: &str) -> Result<(), Error> {
    let path = use_lock_path(folder);
    fs::write(&path, text).map_err(Error::file(path))
}

pub(crate) fn set_foreign_aside(folder: &Path) -> Result<(), Error> {
    if !is_foreign(folder) {
        return Ok(());
    }
    let _one_app_at_a_time = lock_opening(folder)?;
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
    match (Pair::on_disk(folder), Pair::remembered(folder)) {
        (Some(present), Some(before)) => {
            present.journal == before.journal && present.database != before.database
        }
        _ => false,
    }
}

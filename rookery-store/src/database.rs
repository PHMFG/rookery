use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::connection::{
    TIMEOUT, database_path, is_busy, is_damaged, open_without_touching_journal, thumbnails_path,
    use_lock_path,
};
use crate::{Error, journal, migration, old_library, session};

#[derive(Debug)]
pub(crate) enum DatabaseState {
    Absent,
    Lost,
    NotYetCreated,
    Unreadable(rusqlite::Error),
    Created,
}

impl DatabaseState {
    pub(crate) fn inspect(folder: &Path, timeout: Duration) -> Result<Self, Error> {
        journal::set_foreign_aside(folder)?;
        let before = session::require_in_place(folder)?;
        old_library::refuse(folder)?;
        let probed = match Self::probe(folder, timeout) {
            Err(_) if !database_path(folder).is_file() => Self::probe(folder, timeout),
            reply => reply,
        };
        session::require_unchanged(folder, before)?;
        match probed {
            Err(Error::Database(cause)) if is_damaged(&cause) => Ok(Self::Unreadable(cause)),
            Err(Error::Database(cause)) if is_busy(&cause) => Err(Error::LibraryInUse),
            reply => reply,
        }
    }

    fn probe(folder: &Path, timeout: Duration) -> Result<Self, Error> {
        let database = database_path(folder);
        if !database.is_file() {
            let is_rookery = use_lock_path(folder).exists() || thumbnails_path(folder).exists();
            let used = is_rookery && has_usage_sign(folder)?;
            if !database.is_file() {
                return Ok(if used { Self::Lost } else { Self::Absent });
            }
        }
        if !lacks_format(&database, timeout)? {
            return Ok(Self::Created);
        }
        let used = has_tables(&database, timeout)? || has_usage_sign(folder)?;
        Ok(match (lacks_format(&database, timeout)?, used) {
            (false, _) => Self::Created,
            (true, true) => Self::Lost,
            (true, false) => Self::NotYetCreated,
        })
    }
}

pub(crate) fn require_database(folder: &Path) -> Result<(), Error> {
    match DatabaseState::inspect(folder, TIMEOUT)? {
        DatabaseState::Absent => Err(Error::LibraryNotFound {
            path: folder.to_path_buf(),
        }),
        DatabaseState::Lost => Err(Error::LostDatabase {
            path: database_path(folder),
        }),
        DatabaseState::Unreadable(cause) => Err(cause.into()),
        DatabaseState::NotYetCreated | DatabaseState::Created => Ok(()),
    }
}

fn has_no_bytes(database: &Path) -> Result<bool, Error> {
    let data = fs::metadata(database).map_err(Error::file(database))?;
    Ok(data.len() == 0)
}

fn lacks_format(database: &Path, timeout: Duration) -> Result<bool, Error> {
    Ok(has_no_bytes(database)?
        || migration::has_no_format(&open_without_touching_journal(database, timeout)?)?)
}

fn has_tables(database: &Path, timeout: Duration) -> Result<bool, Error> {
    Ok(!has_no_bytes(database)?
        && !has_no_tables(&open_without_touching_journal(database, timeout)?)?)
}

fn has_usage_sign(folder: &Path) -> Result<bool, Error> {
    let thumbnails = thumbnails_path(folder);
    let thumbnails_without_tables = !thumbnails.exists()
        || Connection::open(&thumbnails)
            .and_then(|connection| has_no_tables(&connection))
            .unwrap_or(false);
    Ok(!thumbnails_without_tables || !has_only_files(folder)?)
}

fn has_no_tables(connection: &Connection) -> rusqlite::Result<bool> {
    connection.query_row("SELECT count(*) = 0 FROM sqlite_schema", [], |row| {
        row.get(0)
    })
}

fn has_only_files(folder: &Path) -> Result<bool, Error> {
    for entry in fs::read_dir(folder).map_err(Error::file(folder))? {
        let entry = entry.map_err(Error::file(folder))?;
        let kind = entry.file_type().map_err(Error::file(folder))?;
        if !kind.is_file() && !entry.file_name().to_string_lossy().starts_with('.') {
            return Ok(false);
        }
    }
    Ok(true)
}

use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::config::DbConfig;
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::text_folding::{compare_names, fold_text};
use crate::{Error, old_library};

pub(crate) const TIMEOUT: Duration = Duration::from_secs(20);
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(3);
const SHORT_TIMEOUT: Duration = Duration::from_millis(150);
const PAUSE: Duration = Duration::from_millis(5);
const USE_LOCK: &str = "use.lock";
const OPENING_LOCK: &str = "opening.lock";
const SEARCH_ENGINE: &str = "fts5";

const THUMBNAIL_TABLE: &str = "CREATE TABLE IF NOT EXISTS thumbnails.thumbnail (
     fingerprint BLOB PRIMARY KEY NOT NULL,
     data BLOB NOT NULL
 ) STRICT";

pub(crate) const SIGNATURE_TABLE: &str = "CREATE TABLE IF NOT EXISTS thumbnails.signature (
     fingerprint BLOB PRIMARY KEY NOT NULL REFERENCES thumbnail (fingerprint) ON DELETE CASCADE,
     data BLOB NOT NULL
 ) STRICT, WITHOUT ROWID";

pub(crate) type UseLock = Arc<File>;

pub(crate) fn database_path(folder: &Path) -> PathBuf {
    folder.join("rookery.db")
}

pub(crate) fn journal_path(folder: &Path) -> PathBuf {
    folder.join("rookery.db-wal")
}

pub(crate) fn index_path(folder: &Path) -> PathBuf {
    folder.join("rookery.db-shm")
}

pub(crate) fn thumbnails_path(folder: &Path) -> PathBuf {
    folder.join("thumbnails.db")
}

pub(crate) fn create_if_missing(path: &Path) -> Result<(), Error> {
    match File::create_new(path) {
        Err(cause) if cause.kind() != ErrorKind::AlreadyExists => Err(Error::file(path)(cause)),
        _ => Ok(()),
    }
}

pub(crate) fn open_for_writing(folder: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        database_path(folder),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let thumbnails = thumbnails_path(folder);
    create_if_missing(&thumbnails)?;
    configure(&connection, &thumbnails.to_string_lossy())?;
    Ok(connection)
}

pub(crate) fn open_for_reading(folder: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        database_path(folder),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let thumbnails = thumbnails_path(folder);
    if thumbnails.is_file() {
        configure(&connection, &thumbnails.to_string_lossy())?;
    } else {
        configure(&connection, ":memory:")?;
        connection.execute_batch(THUMBNAIL_TABLE)?;
    }
    connection.execute_batch(
        "PRAGMA main.cache_size = -512;
         PRAGMA thumbnails.cache_size = -256;
         PRAGMA query_only = ON;",
    )?;
    Ok(connection)
}

pub(crate) fn open_for_watching(folder: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        database_path(folder),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(TIMEOUT)?;
    connection.execute_batch(
        "PRAGMA main.cache_size = -16;
         PRAGMA query_only = ON;",
    )?;
    Ok(connection)
}

pub(crate) fn open_database_only(folder: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(
        database_path(folder),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(TIMEOUT)?;
    register_functions(&connection)?;
    Ok(connection)
}

pub(crate) fn has_table(connection: &Connection, name: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT count(*) > 0 FROM main.sqlite_schema WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get(0),
    )
}

pub(crate) fn require_readable(path: &Path) -> Result<(), Error> {
    File::open(path).map(drop).map_err(Error::file(path))
}

pub(crate) fn thumbnails_header_damaged(folder: &Path) -> Result<bool, Error> {
    let path = thumbnails_path(folder);
    if !path.exists() {
        return Ok(false);
    }
    require_readable(&path)?;
    let read_result = open_without_touching_journal(&path, SHORT_TIMEOUT).and_then(|connection| {
        connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| {
            row.get::<_, u32>(0)
        })
    });
    Ok(read_result.is_err_and(|cause| is_damaged(&cause)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Integrity {
    Intact,
    SearchIndexOnly,
    Damaged,
}

pub(crate) fn integrity(path: &Path, pragma_text: &str) -> Result<Integrity, Error> {
    match query_pragma(path, pragma_text) {
        Ok(replies) if replies == ["ok"] => Ok(Integrity::Intact),
        Ok(replies)
            if replies
                .iter()
                .all(|row| row.to_ascii_lowercase().contains(SEARCH_ENGINE)) =>
        {
            Ok(Integrity::SearchIndexOnly)
        }
        Ok(_) => Ok(Integrity::Damaged),
        Err(cause) if is_damaged(&cause) => Ok(Integrity::Damaged),
        Err(cause) if is_busy(&cause) => Err(Error::LibraryInUse),
        Err(cause) => Err(cause.into()),
    }
}

pub(crate) fn open_without_touching_journal(
    path: &Path,
    timeout: Duration,
) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(timeout)?;
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    Ok(connection)
}

pub(crate) fn open_ignoring_journal(database: &Path) -> rusqlite::Result<Connection> {
    let escaped = database
        .to_string_lossy()
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    Connection::open_with_flags(
        format!("file:{escaped}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
}

fn query_pragma(path: &Path, pragma_text: &str) -> rusqlite::Result<Vec<String>> {
    let connection = open_without_touching_journal(path, CHECK_TIMEOUT)?;
    let mut query = connection.prepare(pragma_text)?;
    query
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()
}

pub(crate) fn is_damaged(cause: &rusqlite::Error) -> bool {
    matches!(
        cause.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

pub(crate) fn report_if_in_use(error: Error) -> Error {
    match error {
        Error::Database(cause) if is_busy(&cause) => Error::LibraryInUse,
        other => other,
    }
}

pub(crate) fn is_busy(cause: &rusqlite::Error) -> bool {
    matches!(
        cause.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

pub(crate) fn prepare_thumbnails(connection: &Connection) -> Result<(), Error> {
    connection.execute_batch(
        "PRAGMA main.journal_mode = WAL;
         PRAGMA thumbnails.journal_mode = WAL;",
    )?;
    connection.execute_batch(THUMBNAIL_TABLE)?;
    match connection.execute_batch(SIGNATURE_TABLE) {
        Err(cause) if !is_damaged(&cause) => Err(cause.into()),
        _ => Ok(()),
    }
}

pub(crate) fn mark_in_use(folder: &Path) -> Result<UseLock, Error> {
    let _my_turn = lock_opening(folder)?;
    mark_in_use_in_turn(folder)
}

pub(crate) fn mark_in_use_in_turn(folder: &Path) -> Result<UseLock, Error> {
    let lock = lock_file(folder, USE_LOCK, TIMEOUT, File::try_lock_shared)?;
    Ok(Arc::new(lock))
}

pub(crate) fn use_exclusively(folder: &Path) -> Result<File, Error> {
    let _my_turn = lock_file(folder, OPENING_LOCK, SHORT_TIMEOUT, File::try_lock)?;
    use_exclusively_in_turn(folder)
}

pub(crate) fn use_exclusively_in_turn(folder: &Path) -> Result<File, Error> {
    lock_file(folder, USE_LOCK, SHORT_TIMEOUT, File::try_lock)
}

pub(crate) fn lock_opening(folder: &Path) -> Result<File, Error> {
    lock_file(folder, OPENING_LOCK, TIMEOUT, File::try_lock)
}

fn lock_file(
    folder: &Path,
    name: &str,
    timeout: Duration,
    attempt: impl Fn(&File) -> Result<(), TryLockError>,
) -> Result<File, Error> {
    let path = folder.join(name);
    if !path.exists() {
        old_library::refuse(folder)?;
    }
    let lock = File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(Error::file(&path))?;
    retry(&path, timeout, || attempt(&lock))?;
    Ok(lock)
}

fn retry(
    path: &Path,
    timeout: Duration,
    attempt: impl Fn() -> Result<(), TryLockError>,
) -> Result<(), Error> {
    let end = Instant::now() + timeout;
    loop {
        match attempt() {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(cause)) => return Err(Error::file(path)(cause)),
            Err(TryLockError::WouldBlock) if Instant::now() >= end => {
                return Err(Error::LibraryInUse);
            }
            Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
        }
    }
}

pub(crate) fn now() -> i64 {
    as_milliseconds(SystemTime::now())
}

pub(crate) fn as_milliseconds(when: SystemTime) -> i64 {
    when.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

pub(crate) fn register_functions(connection: &Connection) -> Result<(), Error> {
    let pure = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    connection.create_scalar_function("fold_text", 1, pure, |arguments| {
        Ok(fold_text(&arguments.get::<String>(0)?))
    })?;
    connection.create_collation("alphabetical", compare_names)?;
    Ok(())
}

fn configure(connection: &Connection, thumbnails: &str) -> Result<(), Error> {
    connection.busy_timeout(TIMEOUT)?;
    register_functions(connection)?;
    connection.execute("ATTACH DATABASE ?1 AS thumbnails", [thumbnails])?;
    connection.execute_batch(
        "PRAGMA main.synchronous = NORMAL;
         PRAGMA thumbnails.synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA main.cache_size = -2048;
         PRAGMA thumbnails.cache_size = -1024;
         PRAGMA mmap_size = 0;",
    )?;
    Ok(())
}

pub(crate) fn use_lock_path(folder: &Path) -> PathBuf {
    folder.join(USE_LOCK)
}

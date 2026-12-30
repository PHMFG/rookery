use std::fs::{self, File, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::calendar::format_day;
use crate::connection::{
    CHECK_TIMEOUT, as_milliseconds, database_path, is_damaged, now, open_ignoring_journal,
    open_without_touching_journal, register_functions, report_if_in_use, require_readable,
    thumbnails_path, use_exclusively,
};
use crate::database::DatabaseState;
use crate::journal::{self, SIDECARS};
use crate::parallel::{ProgressFn, in_parallel};
use crate::reader::{ChangeKind, library_id};
use crate::{
    Effect, Error, Fingerprint, ItemId, Library, LibraryId, Reader, disk_space, kept_journal,
    migration, old_library, original,
};

const DAYS_KEPT: usize = 7;
const DAILY_PREFIX: &str = "day-";
const DAMAGED_PREFIX: &str = "damaged-";
const PARTIAL_DATABASE: &str = "rookery.copying";
const APPS_FOLDER: &str = "apps";
const CONTENT_TABLES: [&str; 6] = [
    "item",
    "folder",
    "tag",
    "saved_query",
    "annotation",
    "app_data",
];
const COPY_ATTEMPTS: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopySummary {
    pub originals: usize,
    pub bytes: u64,
    pub missing: usize,
    pub altered: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatabaseBackup {
    pub path: PathBuf,
    pub created_at: i64,
    pub items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recovery {
    Backup(DatabaseBackup),
    EmptyBackup(PathBuf),
    NewDatabase,
}

struct StoredContent {
    fingerprint: Fingerprint,
    extension: String,
    bytes: u64,
}

impl StoredContent {
    fn path_in(&self, folder: &Path) -> PathBuf {
        original::path(folder, self.fingerprint, &self.extension)
    }

    fn is_intact_in(&self, folder: &Path) -> bool {
        original::is_intact(&self.path_in(folder), self.fingerprint, self.bytes)
    }
}

impl Library {
    pub fn back_up_today(&self) -> Result<Option<PathBuf>, Error> {
        let name = format!("{DAILY_PREFIX}{}.db", format_day(now())?);
        let destination = backups_path(&self.folder).join(name);
        if destination.exists() {
            return Ok(None);
        }
        if self.effect == Effect::DryRun {
            return Ok(Some(destination));
        }
        let backups = backups_folder(&self.folder)?;
        copy_database(&self.connection, &destination)?;
        let mut old_backups = backups_starting_with(&backups, DAILY_PREFIX)?;
        if old_backups.len() > DAYS_KEPT {
            old_backups.retain(|backup| self.recognizes(backup));
        }
        old_backups.sort();
        let excess = old_backups.len().saturating_sub(DAYS_KEPT);
        let kept = last_with_content(&old_backups);
        old_backups.truncate(excess);
        old_backups.retain(|backup| Some(backup) != kept.as_ref());
        for old in old_backups {
            match fs::remove_file(&old) {
                Err(cause) if cause.kind() != io::ErrorKind::NotFound => {
                    return Err(Error::file(&old)(cause));
                }
                _ => {}
            }
        }
        Ok(Some(destination))
    }

    fn recognizes(&self, backup: &Path) -> bool {
        open_backup(backup)
            .and_then(|backup| library_id(&backup))
            .is_ok_and(|its| its == self.id())
    }

    pub fn back_up_to(
        &self,
        destination: &Path,
        progress: ProgressFn<'_>,
    ) -> Result<CopySummary, Error> {
        let inside = real_path(&self.folder)?;
        require_free_destination(&inside, destination)?;
        if self.effect == Effect::DryRun {
            return self.measure_backup();
        }
        fs::create_dir_all(destination).map_err(Error::file(destination))?;
        let outside = real_path(destination)?;
        let partial = outside.join(PARTIAL_DATABASE);
        copy_database(&self.connection, &partial)?;
        let contents = contents(&open_backup(&partial)?)?;
        let copied = copy_originals(&inside, &outside, &contents, Effect::Apply, progress)?;
        copy_thumbnails(&inside, &outside)?;
        copy_app_data(&inside.join(APPS_FOLDER), &outside.join(APPS_FOLDER))?;
        let database = database_path(&outside);
        fs::rename(&partial, &database).map_err(Error::file(&database))?;
        Ok(copied)
    }

    fn measure_backup(&self) -> Result<CopySummary, Error> {
        let (present_files, missing): (Vec<_>, Vec<_>) = contents(&self.connection)?
            .into_iter()
            .map(|content| fs::metadata(content.path_in(&self.folder)))
            .partition(Result::is_ok);
        Ok(CopySummary {
            originals: present_files.len(),
            bytes: present_files.iter().flatten().map(Metadata::len).sum(),
            missing: missing.len(),
            altered: 0,
        })
    }
}

pub fn restore(
    folder: &Path,
    backup: &Path,
    effect: Effect,
    progress: ProgressFn<'_>,
) -> Result<CopySummary, Error> {
    require_known_format(folder)?;
    let current = database_path(folder);
    let whole = backup.is_dir();
    let database = if whole {
        database_path(backup)
    } else {
        backup.to_path_buf()
    };
    if original::same_file(&database, &current) {
        return Err(Error::BackupInsideLibrary);
    }
    if old_library::is_old_database(&database) == Some(true) {
        return Err(Error::MadeByTestVersion);
    }
    let connection = check_backup(&database)?;
    let _exclusive = use_exclusively(folder)?;
    require_known_format(folder)?;
    let contents = contents(&connection)?;
    if effect == Effect::DryRun {
        return if whole {
            copy_originals(backup, folder, &contents, effect, progress)
        } else {
            Ok(count_missing(folder, &contents))
        };
    }
    set_aside_if_possible(folder)?;
    if !whole {
        swap_database(folder, &connection)?;
        return Ok(count_missing(folder, &contents));
    }
    let copied = copy_originals(backup, folder, &contents, effect, progress)?;
    let swapped = swap_app_data(backup, folder)?;
    if let Err(error) = swap_database(folder, &connection) {
        swapped.roll_back()?;
        return Err(error);
    }
    Ok(copied)
}

pub fn require_known_format(folder: &Path) -> Result<(), Error> {
    match DatabaseState::inspect(folder, CHECK_TIMEOUT)? {
        DatabaseState::Absent => Err(Error::LibraryNotFound {
            path: folder.to_path_buf(),
        }),
        DatabaseState::Created => {
            open_without_touching_journal(&database_path(folder), CHECK_TIMEOUT)
                .map_err(Error::from)
                .and_then(|connection| migration::require_known_format(&connection))
                .map_err(report_if_in_use)
        }
        DatabaseState::Lost | DatabaseState::NotYetCreated | DatabaseState::Unreadable(_) => Ok(()),
    }
}

fn set_aside_if_possible(folder: &Path) -> Result<(), Error> {
    if !matches!(
        DatabaseState::inspect(folder, CHECK_TIMEOUT)?,
        DatabaseState::Created
    ) {
        return set_damaged_aside(folder).map(drop);
    }
    match set_current_aside(folder, "before-restore") {
        Err(Error::Database(cause)) if is_damaged(&cause) => set_damaged_aside(folder).map(drop),
        aside_path => aside_path.map(drop),
    }
}

fn count_missing(folder: &Path, contents: &[StoredContent]) -> CopySummary {
    CopySummary {
        missing: contents
            .iter()
            .filter(|content| !content.path_in(folder).is_file())
            .count(),
        ..CopySummary::default()
    }
}

fn backups_path(folder: &Path) -> PathBuf {
    folder.join("backups")
}

pub(crate) fn backups_folder(folder: &Path) -> Result<PathBuf, Error> {
    let backups = backups_path(folder);
    fs::create_dir_all(&backups).map_err(Error::file(&backups))?;
    Ok(backups)
}

pub(crate) fn copy_database(connection: &Connection, destination: &Path) -> Result<(), Error> {
    let temporary = temporary_beside(destination);
    let copied = copy_database_via(connection, destination, &temporary);
    if copied.is_err() {
        let _never_existed = fs::remove_file(&temporary);
    }
    copied
}

pub(crate) fn back_up_before_upgrade(
    connection: &Connection,
    folder: &Path,
    version: u32,
) -> Result<(), Error> {
    let backups = backups_folder(folder)?;
    let prefix = format!("rookery-v{version}");
    let previous_backups = backups_starting_with(&backups, &prefix)?;
    if previous_backups.is_empty() {
        return copy_database(connection, &backups.join(format!("{prefix}.db")));
    }
    let new = backups.join(format!("{prefix}-{}.db", now()));
    copy_database(connection, &new)?;
    let content = original::compute(&new)?;
    if previous_backups
        .iter()
        .any(|previous| original::compute(previous).is_ok_and(|its| its == content))
    {
        fs::remove_file(&new).map_err(Error::file(&new))?;
    }
    Ok(())
}

fn copy_database_via(
    connection: &Connection,
    destination: &Path,
    temporary: &Path,
) -> Result<(), Error> {
    let folder = destination.parent().unwrap_or(destination);
    let pages: u64 = connection.query_row("PRAGMA main.page_count", [], |row| row.get(0))?;
    let size: u64 = connection.query_row("PRAGMA main.page_size", [], |row| row.get(0))?;
    disk_space::require(folder, pages * size)?;
    connection.execute("VACUUM main INTO ?1", [temporary.to_string_lossy()])?;
    File::open(temporary)
        .and_then(|file| file.sync_all())
        .map_err(Error::file(temporary))?;
    fs::rename(temporary, destination).map_err(Error::file(destination))
}

fn temporary_beside(destination: &Path) -> PathBuf {
    let name = destination
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    destination.with_file_name(format!(".{name}-{}.copying", ItemId::new()))
}

pub(crate) fn set_current_aside(folder: &Path, reason: &str) -> Result<PathBuf, Error> {
    let destination = backups_folder(folder)?.join(format!("{reason}-{}.db", now()));
    let connection = Connection::open(database_path(folder))?;
    copy_database(&connection, &destination)?;
    drop(connection);
    kept_journal::forget_if_closed(folder)?;
    Ok(destination)
}

pub(crate) fn set_damaged_aside(folder: &Path) -> Result<Option<PathBuf>, Error> {
    let name = format!("{DAMAGED_PREFIX}{}.db", now());
    let aside_path = backups_folder(folder)?.join(name);
    for sidecar in ["", "-wal"] {
        let from = with_suffix(&database_path(folder), sidecar);
        if from.exists() {
            fs::copy(&from, with_suffix(&aside_path, sidecar)).map_err(Error::file(&from))?;
        }
    }
    Ok(aside_path.is_file().then_some(aside_path))
}

pub(crate) fn set_database_aside(folder: &Path) -> Result<(), Error> {
    let aside = backups_folder(folder)?.join(format!("{DAMAGED_PREFIX}{}.db", now()));
    let database = database_path(folder);
    fs::copy(&database, aside)
        .map(drop)
        .map_err(Error::file(database))
}

pub(crate) fn set_thumbnails_aside(folder: &Path) -> Result<PathBuf, Error> {
    let thumbnails = thumbnails_path(folder);
    let name = format!("{DAMAGED_PREFIX}thumbnails-{}.db", now());
    let aside = backups_folder(folder)?.join(name);
    for sidecar in ["-shm", "-wal", ""] {
        let from = with_suffix(&thumbnails, sidecar);
        if from.exists() {
            fs::rename(&from, with_suffix(&aside, sidecar)).map_err(Error::file(&from))?;
        }
    }
    Ok(aside)
}

pub(crate) fn delete_set_aside_thumbnails(aside: &Path) -> Result<(), Error> {
    for sidecar in ["-shm", "-wal", ""] {
        let from = with_suffix(aside, sidecar);
        if from.exists() {
            fs::remove_file(&from).map_err(Error::file(&from))?;
        }
    }
    Ok(())
}

pub(crate) fn with_suffix(path: &Path, sidecar: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(sidecar);
    PathBuf::from(name)
}

pub(crate) fn swap_database(folder: &Path, new: &Connection) -> Result<(), Error> {
    let database = database_path(folder);
    let temporary = folder.join("rookery.new");
    copy_database(new, &temporary)?;
    log_restore(&temporary, &database)?;
    if let Ok(current) = Connection::open(&database) {
        let _ = current.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }
    journal::forget_owner(folder)?;
    kept_journal::forget(folder)?;
    for sidecar in SIDECARS {
        let sidecar = with_suffix(&database, sidecar);
        if sidecar.exists() {
            fs::remove_file(&sidecar).map_err(Error::file(&sidecar))?;
        }
    }
    fs::rename(&temporary, &database).map_err(Error::file(&database))
}

fn log_restore(new: &Path, current: &Path) -> Result<(), Error> {
    let previous_notice = last_notice(current).unwrap_or_else(|_| now());
    let mut connection = Connection::open(new)?;
    let transaction = connection.transaction()?;
    let from_new: i64 =
        transaction.query_row("SELECT ifnull(max(number), 0) FROM change", [], |row| {
            row.get(0)
        })?;
    let next = previous_notice.max(from_new) + 1;
    let when = now();
    transaction.execute(
        "INSERT INTO change (number, item, kind, at) VALUES (?1, zeroblob(16), ?2, ?3)",
        params![next, ChangeKind::RolledBack.code(), when],
    )?;
    for item in changed_items(&transaction, current).unwrap_or_default() {
        transaction.execute(
            "INSERT INTO change (item, kind, at) VALUES (?1, ?2, ?3)",
            params![item, ChangeKind::Replaced.code(), when],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn last_notice(database: &Path) -> Result<i64, Error> {
    let connection = Connection::open(database)?;
    let number: Option<i64> = connection
        .query_row(
            "SELECT seq FROM sqlite_sequence WHERE name = 'change'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(number.unwrap_or(0))
}

fn changed_items(new: &Connection, current: &Path) -> Result<Vec<ItemId>, Error> {
    let read = |connection: &Connection| -> Result<Vec<(ItemId, Fingerprint, String)>, Error> {
        let items = connection
            .prepare(
                "SELECT item.id, item.fingerprint, search_text.content
                 FROM item JOIN search_text ON search_text.item = item.sequence ORDER BY item.id",
            )?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok(items)
    };
    let before = read(&Connection::open(current)?)?;
    let mut changed = read(new)?;
    changed.retain(|after| {
        before
            .binary_search_by_key(&after.0, |(item, ..)| *item)
            .is_ok_and(|position| before[position] != *after)
    });
    Ok(changed.into_iter().map(|(item, ..)| item).collect())
}

pub(crate) fn best_recovery(folder: &Path) -> Result<Recovery, Error> {
    let mut empty = None;
    for path in backups_newest_first(folder)? {
        require_readable(&path)?;
        let checked =
            check_backup(&path).and_then(|connection| Ok((has_content(&connection)?, connection)));
        match checked {
            Ok((true, connection)) => {
                return describe(path, &connection).map(Recovery::Backup);
            }
            Ok((false, _)) => {
                empty.get_or_insert(path);
            }
            Err(_) => {}
        }
    }
    Ok(empty.map_or(Recovery::NewDatabase, Recovery::EmptyBackup))
}

pub(crate) fn backup_from_before_restart(
    folder: &Path,
    connection: &Connection,
) -> Result<Option<DatabaseBackup>, Error> {
    if has_content(connection)? {
        Ok(None)
    } else {
        backup_of_another(folder, connection)
    }
}

fn backup_of_another(
    folder: &Path,
    connection: &Connection,
) -> Result<Option<DatabaseBackup>, Error> {
    let current = library_id_if_any(connection)?;
    let is_from_another = |backup: &PathBuf| -> Result<bool, Error> {
        let connection = open_backup(backup)?;
        Ok(library_id_if_any(&connection)? != current && has_content(&connection)?)
    };
    backups_newest_first(folder)?
        .into_iter()
        .filter(|backup| is_from_another(backup).unwrap_or(false))
        .find_map(|backup| {
            let connection = check_backup(&backup).ok()?;
            Some(describe(backup, &connection))
        })
        .transpose()
}

impl Reader {
    pub fn backup_from_another_library(&self) -> Result<Option<DatabaseBackup>, Error> {
        backup_of_another(self.folder(), &self.connection)
    }
}

fn last_with_content(backups: &[PathBuf]) -> Option<PathBuf> {
    let full =
        |backup: &&PathBuf| open_backup(backup).and_then(|connection| has_content(&connection));
    let found = backups
        .iter()
        .rev()
        .find(|backup| full(backup).unwrap_or(false));
    found.cloned()
}

fn describe(path: PathBuf, connection: &Connection) -> Result<DatabaseBackup, Error> {
    let created_at = fs::metadata(&path)
        .and_then(|data| data.modified())
        .map_err(Error::file(&path))?;
    let items = connection.query_row(
        "SELECT count(*) FROM item WHERE trashed_at IS NULL",
        [],
        |row| row.get(0),
    )?;
    Ok(DatabaseBackup {
        path,
        created_at: as_milliseconds(created_at),
        items,
    })
}

fn library_id_if_any(connection: &Connection) -> Result<Option<LibraryId>, Error> {
    if connection.table_exists(Some("main"), "library")? {
        library_id(connection).map(Some)
    } else {
        Ok(None)
    }
}

fn has_content(connection: &Connection) -> Result<bool, Error> {
    for table in CONTENT_TABLES {
        if !connection.table_exists(Some("main"), table)? {
            continue;
        }
        let sql_query = format!("SELECT EXISTS (SELECT 1 FROM {table})");
        if connection.query_row(&sql_query, [], |row| row.get(0))? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn go_back_to(folder: &Path, backup: &Path) -> Result<(), Error> {
    swap_database(folder, &check_backup(backup)?)
}

fn backups_newest_first(folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let mut backups: Vec<_> = backups_starting_with(&backups_path(folder), "")?
        .into_iter()
        .filter_map(|backup| {
            let when = fs::metadata(&backup)
                .and_then(|data| data.modified())
                .ok()?;
            Some((when, backup))
        })
        .collect();
    backups.sort();
    Ok(backups
        .into_iter()
        .rev()
        .map(|(_, backup)| backup)
        .collect())
}

fn check_backup(database: &Path) -> Result<Connection, Error> {
    let unreadable = || Error::UnreadableBackup {
        path: database.to_path_buf(),
    };
    let connection = open_backup(database).map_err(|_| unreadable())?;
    let reply: String = connection
        .query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))
        .map_err(|_| unreadable())?;
    let format = migration::check(&connection)?;
    if reply == "ok" && format.current > 0 {
        Ok(connection)
    } else {
        Err(unreadable())
    }
}

fn open_backup(database: &Path) -> Result<Connection, Error> {
    let connection =
        open_and_probe(database).or_else(|error| open_without_journal(database).ok_or(error)?)?;
    register_functions(&connection)?;
    Ok(connection)
}

fn open_without_journal(database: &Path) -> Option<rusqlite::Result<Connection>> {
    let journal = fs::metadata(with_suffix(database, "-wal")).map_or(0, |data| data.len());
    (journal == 0).then(|| {
        let connection = open_ignoring_journal(database)?;
        probe(&connection)?;
        Ok(connection)
    })
}

fn open_and_probe(database: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    probe(&connection)?;
    Ok(connection)
}

fn probe(connection: &Connection) -> rusqlite::Result<()> {
    connection.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))
}

fn backups_starting_with(backups: &Path, prefix: &str) -> Result<Vec<PathBuf>, Error> {
    let entries = match fs::read_dir(backups) {
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::file(backups))?,
    };
    Ok(entries
        .filter_map(Result::ok)
        .filter(|incoming| {
            let name = incoming.file_name();
            let name = name.to_string_lossy();
            name.starts_with(prefix) && name.ends_with(".db") && !name.starts_with(DAMAGED_PREFIX)
        })
        .map(|incoming| incoming.path())
        .collect())
}

fn contents(connection: &Connection) -> Result<Vec<StoredContent>, Error> {
    let mut query = connection.prepare("SELECT fingerprint, extension, bytes FROM content")?;
    let contents = query
        .query_map([], |row| {
            Ok(StoredContent {
                fingerprint: row.get(0)?,
                extension: row.get(1)?,
                bytes: row.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(contents)
}

enum CopyOutcome {
    Copied(u64),
    Altered,
    AlreadyThere,
    Missing,
}

fn copy_originals(
    from: &Path,
    to: &Path,
    contents: &[StoredContent],
    effect: Effect,
    progress: ProgressFn<'_>,
) -> Result<CopySummary, Error> {
    if effect == Effect::Apply {
        let incoming = original::incoming_folder(to);
        fs::create_dir_all(&incoming).map_err(Error::file(&incoming))?;
    }
    let replies = in_parallel(contents, progress, |content| {
        copy_original(from, to, content, effect)
    });
    let mut copied = CopySummary::default();
    for reply in replies {
        match reply? {
            CopyOutcome::Copied(bytes) => {
                copied.originals += 1;
                copied.bytes += bytes;
            }
            CopyOutcome::Altered => copied.altered += 1,
            CopyOutcome::Missing => copied.missing += 1,
            CopyOutcome::AlreadyThere => {}
        }
    }
    Ok(copied)
}

fn copy_original(
    from: &Path,
    to: &Path,
    content: &StoredContent,
    effect: Effect,
) -> Result<CopyOutcome, Error> {
    let source = content.path_in(from);
    for _ in 0..COPY_ATTEMPTS {
        match try_copy(from, to, content, effect) {
            Err(Error::File { path, cause })
                if cause.kind() == io::ErrorKind::NotFound && path == source => {}
            copied => return copied,
        }
    }
    Ok(CopyOutcome::Missing)
}

fn try_copy(
    from: &Path,
    to: &Path,
    content: &StoredContent,
    effect: Effect,
) -> Result<CopyOutcome, Error> {
    let (source, destination) = (content.path_in(from), content.path_in(to));
    if content.is_intact_in(to) {
        return Ok(CopyOutcome::AlreadyThere);
    }
    let Ok(data) = fs::metadata(&source) else {
        return Ok(CopyOutcome::Missing);
    };
    if effect == Effect::DryRun {
        return Ok(CopyOutcome::Copied(data.len()));
    }
    disk_space::require_space_to_copy(to, &source)?;
    let temporary = original::incoming_folder(to).join(ItemId::new().to_string());
    original::duplicate(&source, &temporary)?;
    let correct = original::is_intact(&temporary, content.fingerprint, content.bytes);
    if destination.exists() {
        if !correct {
            fs::remove_file(&temporary).map_err(Error::file(&temporary))?;
            return Ok(CopyOutcome::Altered);
        }
        original::move_altered_aside(to, &destination)?;
    }
    original::put_in_place(&temporary, &destination)?;
    Ok(if correct {
        CopyOutcome::Copied(content.bytes)
    } else {
        CopyOutcome::Altered
    })
}

fn copy_thumbnails(from: &Path, to: &Path) -> Result<(), Error> {
    let thumbnails = Connection::open(thumbnails_path(from))?;
    match copy_database(&thumbnails, &thumbnails_path(to)) {
        Err(Error::Database(cause)) if is_damaged(&cause) => Ok(()),
        copied => copied,
    }
}

fn copy_app_data(from: &Path, to: &Path) -> Result<(), Error> {
    if !from.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(to).map_err(Error::file(to))?;
    for incoming in fs::read_dir(from).map_err(Error::file(from))? {
        let incoming = incoming.map_err(Error::file(from))?;
        let (source, destination) = (incoming.path(), to.join(incoming.file_name()));
        let kind = incoming.file_type().map_err(Error::file(&source))?;
        if kind.is_dir() {
            copy_app_data(&source, &destination)?;
        } else if kind.is_file() {
            copy_data_file(&source, &destination)?;
        }
    }
    Ok(())
}

fn copy_data_file(source: &Path, destination: &Path) -> Result<(), Error> {
    let name = source.to_string_lossy();
    if ["-wal", "-shm", ".lock"]
        .iter()
        .any(|sidecar| name.ends_with(sidecar))
    {
        return Ok(());
    }
    if name.ends_with(".db") {
        let connection = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        match copy_database(&connection, destination) {
            Err(Error::Database(cause)) if is_damaged(&cause) => {}
            copied => return copied,
        }
    }
    fs::copy(source, destination)
        .map(drop)
        .map_err(Error::file(source))
}

struct SwappedData(Vec<(PathBuf, PathBuf)>);

impl SwappedData {
    fn roll_back(self) -> Result<(), Error> {
        for (aside_path, place) in self.0.into_iter().rev() {
            if place.exists() {
                fs::remove_dir_all(&place).map_err(Error::file(&place))?;
            }
            if aside_path.exists() {
                fs::rename(&aside_path, &place).map_err(Error::file(&place))?;
            }
        }
        Ok(())
    }
}

fn swap_app_data(backup: &Path, folder: &Path) -> Result<SwappedData, Error> {
    let (new_names, apps) = (folder.join("apps.new"), folder.join(APPS_FOLDER));
    if new_names.exists() {
        fs::remove_dir_all(&new_names).map_err(Error::file(&new_names))?;
    }
    let mut swapped = SwappedData(Vec::new());
    copy_app_data(&backup.join(APPS_FOLDER), &new_names)?;
    if !new_names.is_dir() {
        return Ok(swapped);
    }
    let aside_apps = backups_folder(folder)?.join(format!("apps-before-restore-{}", now()));
    for path in [&apps, &aside_apps] {
        fs::create_dir_all(path).map_err(Error::file(path))?;
    }
    for new in fs::read_dir(&new_names).map_err(Error::file(&new_names))? {
        let new = new.map_err(Error::file(&new_names))?;
        let (place, aside_path) = (apps.join(new.file_name()), aside_apps.join(new.file_name()));
        if let Err(error) = swap_folder(&new.path(), &place, &aside_path) {
            swapped.roll_back()?;
            return Err(error);
        }
        swapped.0.push((aside_path, place));
    }
    fs::remove_dir_all(&new_names).map_err(Error::file(&new_names))?;
    Ok(swapped)
}

fn swap_folder(new: &Path, place: &Path, aside_path: &Path) -> Result<(), Error> {
    if place.exists() {
        fs::rename(place, aside_path).map_err(Error::file(place))?;
    }
    fs::rename(new, place).map_err(|cause| {
        let _given_back = fs::rename(aside_path, place);
        Error::file(place)(cause)
    })
}

fn require_free_destination(inside: &Path, destination: &Path) -> Result<(), Error> {
    let existing = destination.ancestors().find(|ancestor| ancestor.exists());
    if real_path(existing.unwrap_or(Path::new(".")))?.starts_with(inside) {
        return Err(Error::BackupInsideLibrary);
    }
    let started = destination.join(PARTIAL_DATABASE).is_file();
    let busy = destination.exists()
        && fs::read_dir(destination)
            .map_err(Error::file(destination))?
            .next()
            .is_some();
    if busy && !started {
        Err(Error::FolderNotEmpty {
            path: destination.to_path_buf(),
        })
    } else {
        Ok(())
    }
}

fn real_path(path: &Path) -> Result<PathBuf, Error> {
    fs::canonicalize(path).map_err(Error::file(path))
}

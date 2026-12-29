use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::iter;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, Statement};

use crate::backup::{DatabaseBackup, backup_from_before_restart, copy_database};
use crate::connection::{
    CHECK_TIMEOUT, Integrity, database_path, integrity, is_damaged, mark_in_use,
    open_database_only, register_functions, require_readable, thumbnails_path, use_exclusively,
};
use crate::database::DatabaseState;
use crate::history::ITEM_SEARCH_TEXT;
use crate::parallel::{ProgressFn, in_parallel};
use crate::session::SharedConnection;
use crate::{Condition, Error, Fingerprint, ItemId, migration, original};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckDepth {
    Quick,
    Full,
}

impl CheckDepth {
    const fn pragma(self) -> &'static str {
        match self {
            Self::Quick => "PRAGMA quick_check(20)",
            Self::Full => "PRAGMA integrity_check(20)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    DamagedDatabase,
    RestartedEmpty {
        backup: DatabaseBackup,
    },
    OutdatedFormat {
        version: u32,
    },
    MissingOriginal {
        fingerprint: Fingerprint,
        items: usize,
        marked: bool,
    },
    AlteredOriginal {
        fingerprint: Fingerprint,
        items: usize,
        marked: bool,
    },
    UnreadableOriginal {
        fingerprint: Fingerprint,
        items: usize,
        path: PathBuf,
        reason: String,
    },
    ReturnedOriginal {
        fingerprint: Fingerprint,
    },
    UnregisteredFile {
        path: PathBuf,
        bytes: u64,
    },
    AbandonedImport {
        path: PathBuf,
    },
    DamagedThumbnails,
    MissingThumbnail {
        fingerprint: Fingerprint,
    },
    OrphanThumbnail {
        fingerprint: Fingerprint,
    },
    StaleTextIndex,
}

impl Problem {
    pub const fn is_repairable(&self) -> bool {
        !matches!(
            self,
            Self::MissingOriginal { marked: true, .. }
                | Self::AlteredOriginal { marked: true, .. }
                | Self::UnreadableOriginal { .. }
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub problems: Vec<Problem>,
    pub items: usize,
    pub originals: usize,
    pub bytes: u64,
}

impl CheckReport {
    pub const fn is_ok(&self) -> bool {
        self.problems.is_empty()
    }
}

struct Record {
    extension: String,
    bytes: u64,
    items: usize,
    condition: Condition,
}

pub fn check(
    folder: &Path,
    depth: CheckDepth,
    progress: ProgressFn<'_>,
) -> Result<CheckReport, Error> {
    if matches!(
        DatabaseState::inspect(folder, CHECK_TIMEOUT)?,
        DatabaseState::Absent
    ) {
        return Err(Error::LibraryNotFound {
            path: folder.to_path_buf(),
        });
    }
    let in_use = use_exclusively(folder).is_err();
    let _use_lock = mark_in_use(folder)?;
    check_without_locking(folder, depth, in_use, progress)
}

pub(crate) fn check_without_locking(
    folder: &Path,
    depth: CheckDepth,
    in_use: bool,
    progress: ProgressFn<'_>,
) -> Result<CheckReport, Error> {
    let lost = || CheckReport {
        problems: vec![Problem::DamagedDatabase],
        ..CheckReport::default()
    };
    if matches!(
        DatabaseState::inspect(folder, CHECK_TIMEOUT)?,
        DatabaseState::Lost | DatabaseState::Unreadable(_)
    ) {
        return Ok(lost());
    }
    let integrity = integrity(&database_path(folder), depth.pragma())?;
    if integrity == Integrity::Damaged {
        return Ok(lost());
    }
    let connection = SharedConnection::without_a_trace(folder, open_database_only)?;
    let version = match migration::require_current_format(&connection) {
        Ok(_) => None,
        Err(Error::OutdatedFormat { library }) => Some(library),
        Err(other) => return Err(other),
    };
    let restart = backup_from_before_restart(folder, &connection)?
        .map(|backup| Problem::RestartedEmpty { backup });
    if let Some(version) = version {
        return Ok(CheckReport {
            problems: iter::once(Problem::OutdatedFormat { version })
                .chain(restart)
                .collect(),
            ..CheckReport::default()
        });
    }
    let records = records(&connection)?;
    let mut report = CheckReport {
        items: connection.query_row("SELECT count(*) FROM item", [], |row| row.get(0))?,
        originals: records.len(),
        bytes: records.values().map(|record| record.bytes).sum(),
        problems: restart.into_iter().collect(),
    };
    report
        .problems
        .extend(check_originals(folder, &records, depth, progress));
    if !in_use {
        report
            .problems
            .extend(find_leftovers(folder, &records, &connection)?);
    }
    report
        .problems
        .extend(check_thumbnails(folder, &records, &connection)?);
    if integrity == Integrity::SearchIndexOnly || !is_text_index_current(&connection)? {
        report.problems.push(Problem::StaleTextIndex);
    }
    Ok(report)
}

fn records(connection: &Connection) -> Result<HashMap<Fingerprint, Record>, Error> {
    let mut query = connection.prepare(
        "SELECT fingerprint, extension, bytes, condition,
                (SELECT count(*) FROM item WHERE item.fingerprint = content.fingerprint)
         FROM content",
    )?;
    let records = query
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                Record {
                    extension: row.get(1)?,
                    bytes: row.get(2)?,
                    condition: Condition::from_code(row.get(3)?),
                    items: row.get(4)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    Ok(records)
}

fn check_originals(
    folder: &Path,
    records: &HashMap<Fingerprint, Record>,
    depth: CheckDepth,
    progress: ProgressFn<'_>,
) -> Vec<Problem> {
    let mut list: Vec<_> = records.iter().collect();
    list.sort_by_key(|(fingerprint, _)| fingerprint.to_string());
    in_parallel(&list, progress, |(fingerprint, record)| {
        let path = original::path(folder, **fingerprint, &record.extension);
        let found = inspect_file(&path, **fingerprint, record.bytes, depth);
        compare(**fingerprint, record, path, found)
    })
    .into_iter()
    .flatten()
    .collect()
}

enum Found {
    Same,
    Different,
    Nothing,
    Unreadable(io::Error),
}

impl From<io::Error> for Found {
    fn from(cause: io::Error) -> Self {
        match cause.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => Self::Nothing,
            _ => Self::Unreadable(cause),
        }
    }
}

fn inspect_file(path: &Path, fingerprint: Fingerprint, bytes: u64, depth: CheckDepth) -> Found {
    match fs::metadata(path) {
        Err(cause) => cause.into(),
        Ok(data) if data.len() != bytes => Found::Different,
        Ok(_) if depth == CheckDepth::Quick => Found::Same,
        Ok(_) => match original::fingerprint(path) {
            Err(cause) => cause.into(),
            Ok(present) if present == fingerprint => Found::Same,
            Ok(_) => Found::Different,
        },
    }
}

fn compare(
    fingerprint: Fingerprint,
    record: &Record,
    path: PathBuf,
    found: Found,
) -> Option<Problem> {
    let marked = record.condition;
    match found {
        Found::Same if matches!(marked, Condition::Missing | Condition::Altered) => {
            Some(Problem::ReturnedOriginal { fingerprint })
        }
        Found::Same => None,
        Found::Nothing => Some(Problem::MissingOriginal {
            fingerprint,
            items: record.items,
            marked: marked == Condition::Missing,
        }),
        Found::Different => Some(Problem::AlteredOriginal {
            fingerprint,
            items: record.items,
            marked: marked == Condition::Altered,
        }),
        Found::Unreadable(cause) => Some(Problem::UnreadableOriginal {
            fingerprint,
            items: record.items,
            path,
            reason: cause.to_string(),
        }),
    }
}

fn find_leftovers(
    folder: &Path,
    records: &HashMap<Fingerprint, Record>,
    connection: &Connection,
) -> Result<Vec<Problem>, Error> {
    let expected: HashSet<PathBuf> = records
        .iter()
        .map(|(fingerprint, record)| original::path(folder, *fingerprint, &record.extension))
        .collect();
    let to_delete: HashSet<Fingerprint> = connection
        .prepare("SELECT fingerprint FROM to_delete")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let incoming = original::incoming_folder(folder);
    let mut leftovers = Vec::new();
    let mut present = connection.prepare("SELECT 1 FROM content WHERE fingerprint = ?1")?;
    for path in original::files(&original::originals_folder(folder)) {
        let fingerprint = fingerprint_in_name(&path);
        let already_deleted =
            fingerprint.is_some_and(|fingerprint| to_delete.contains(&fingerprint));
        if path.starts_with(&incoming) || already_deleted {
            leftovers.push(Problem::AbandonedImport { path });
            continue;
        }
        let under_other_name = fingerprint
            .and_then(|fingerprint| Some((fingerprint, records.get(&fingerprint)?)))
            .map(|(fingerprint, record)| original::path(folder, fingerprint, &record.extension))
            .is_some_and(|registered| original::same_file(&registered, &path));
        if expected.contains(&path)
            || under_other_name
            || arrived_just_now(fingerprint, records, &mut present)?
        {
            continue;
        }
        let bytes = fs::metadata(&path).map_or(0, |data| data.len());
        leftovers.push(Problem::UnregisteredFile { path, bytes });
    }
    Ok(leftovers)
}

fn fingerprint_in_name(path: &Path) -> Option<Fingerprint> {
    let name = path.file_stem()?.to_str()?;
    Fingerprint::from_name(&name.to_ascii_lowercase())
}

fn arrived_just_now(
    fingerprint: Option<Fingerprint>,
    records: &HashMap<Fingerprint, Record>,
    present: &mut Statement<'_>,
) -> Result<bool, Error> {
    match fingerprint {
        Some(fingerprint) if !records.contains_key(&fingerprint) => {
            Ok(present.exists([fingerprint])?)
        }
        _ => Ok(false),
    }
}

fn check_thumbnails(
    folder: &Path,
    records: &HashMap<Fingerprint, Record>,
    connection: &Connection,
) -> Result<Vec<Problem>, Error> {
    let Some(found_thumbnails) = present_thumbnails(folder)? else {
        return Ok(vec![Problem::DamagedThumbnails]);
    };
    let with_preview: HashSet<Fingerprint> = connection
        .prepare("SELECT fingerprint FROM content WHERE width > 0 AND condition = 0")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut missing: Vec<_> = with_preview
        .difference(&found_thumbnails)
        .copied()
        .collect();
    let mut loose: Vec<_> = found_thumbnails
        .iter()
        .filter(|fingerprint| !records.contains_key(fingerprint))
        .copied()
        .collect();
    missing.sort_by_key(Fingerprint::to_string);
    loose.sort_by_key(Fingerprint::to_string);
    Ok(missing
        .into_iter()
        .map(|fingerprint| Problem::MissingThumbnail { fingerprint })
        .chain(
            loose
                .into_iter()
                .map(|fingerprint| Problem::OrphanThumbnail { fingerprint }),
        )
        .collect())
}

pub(crate) fn present_thumbnails(folder: &Path) -> Result<Option<HashSet<Fingerprint>>, Error> {
    let path = thumbnails_path(folder);
    if !path.exists() {
        return Ok(Some(HashSet::new()));
    }
    require_readable(&path)?;
    if integrity(&path, "PRAGMA quick_check(1)")? != Integrity::Intact {
        return Ok(None);
    }
    match read_thumbnails(&path) {
        Err(cause) if is_damaged(&cause) => Ok(None),
        loaded => Ok(Some(loaded?)),
    }
}

fn read_thumbnails(path: &Path) -> rusqlite::Result<HashSet<Fingerprint>> {
    let connection = Connection::open(path)?;
    connection.busy_timeout(CHECK_TIMEOUT)?;
    if !connection.table_exists(Some("main"), "thumbnail")? {
        return Ok(HashSet::new());
    }
    let mut query = connection.prepare("SELECT fingerprint FROM thumbnail")?;
    query.query_map([], |row| row.get(0))?.collect()
}

fn is_text_index_current(connection: &Connection) -> Result<bool, Error> {
    let stale: usize = connection.query_row(
        &format!(
            "SELECT count(*) FROM item LEFT JOIN search_text ON search_text.item = item.sequence
             WHERE search_text.content IS NOT {ITEM_SEARCH_TEXT}"
        ),
        [],
        |row| row.get(0),
    )?;
    if stale > 0 {
        return Ok(false);
    }
    let temporary = std::env::temp_dir().join(format!("rookery-{}.db", ItemId::new()));
    copy_database(connection, &temporary)?;
    let reply = index_responds(&temporary);
    fs::remove_file(&temporary).map_err(Error::file(&temporary))?;
    Ok(reply)
}

fn index_responds(database: &Path) -> bool {
    Connection::open(database).is_ok_and(|connection| {
        register_functions(&connection).is_ok()
            && connection
                .execute(
                    "INSERT INTO search_index (search_index, rank) VALUES ('integrity-check', 1)",
                    [],
                )
                .is_ok()
    })
}

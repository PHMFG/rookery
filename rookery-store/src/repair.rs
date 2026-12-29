use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, params};

use crate::backup::{
    DatabaseBackup, Recovery, best_recovery, delete_set_aside_thumbnails, go_back_to,
    set_current_aside, set_damaged_aside, set_thumbnails_aside, swap_database,
};
use crate::check::{CheckDepth, CheckReport, Problem, check_without_locking, present_thumbnails};
use crate::connection::{CHECK_TIMEOUT, register_functions, use_exclusively};
use crate::database::DatabaseState;
use crate::history::Record;
use crate::library::{ContentStatus, IfStale, mark_as_put_back, notify_owners, register_content};
use crate::parallel::{ProgressFn, in_parallel};
use crate::prepare::{PreparedFile, prepare, preview};
use crate::reader::ChangeKind;
use crate::rebuild::rebuild_search_texts;
use crate::rescued::RescuedThumbnails;
use crate::source::Source;
use crate::{
    Author, Condition, Effect, Error, Fingerprint, FolderId, ItemId, Library, OperationKind,
    ThumbnailScope, migration, original,
};

const RECOVERED_FOLDER: &str = "Recovered";
const NAME_CODE_LENGTH: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairReport {
    pub check: CheckReport,
    pub backup: Option<PathBuf>,
    pub recovery: Option<Recovery>,
    pub set_aside_thumbnails: Option<PathBuf>,
    pub rescued_thumbnails: Option<RescuedThumbnails>,
    pub remaining: Vec<PathBuf>,
}

pub fn repair(
    folder: &Path,
    author: Author,
    effect: Effect,
    progress: ProgressFn<'_>,
) -> Result<RepairReport, Error> {
    if matches!(
        DatabaseState::inspect(folder, CHECK_TIMEOUT)?,
        DatabaseState::Absent
    ) {
        return Err(Error::LibraryNotFound {
            path: folder.to_path_buf(),
        });
    }
    let exclusive = Arc::new(use_exclusively(folder)?);
    let mut report = check_without_locking(folder, CheckDepth::Full, false, progress)?;
    let recovery = choose_recovery(folder, &report)?;
    let only_appeared_now = report.problems.iter().any(|problem| {
        matches!(
            problem,
            Problem::OutdatedFormat { .. }
                | Problem::DamagedDatabase
                | Problem::RestartedEmpty { .. }
        )
    });
    let damaged_thumbnails = report.problems.contains(&Problem::DamagedThumbnails)
        || only_appeared_now && present_thumbnails(folder)?.is_none();
    let needed = report.problems.iter().any(Problem::is_repairable);
    if effect == Effect::DryRun || !needed {
        return Ok(RepairReport {
            check: report,
            backup: None,
            recovery,
            set_aside_thumbnails: None,
            rescued_thumbnails: None,
            remaining: Vec::new(),
        });
    }
    let damaged = report.problems.contains(&Problem::DamagedDatabase);
    let never_created = Problem::OutdatedFormat { version: 0 };
    let mut backup = if damaged {
        set_damaged_aside(folder)?
    } else if report.problems.contains(&never_created) {
        None
    } else {
        Some(set_current_aside(folder, "before-repair")?)
    };
    if let Some(recovery) = &recovery {
        apply_recovery(folder, recovery)?;
    }
    let mut set_aside_thumbnails = damaged_thumbnails
        .then(|| set_thumbnails_aside(folder))
        .transpose()?;
    let mut library =
        Library::prepare_folder(folder.to_path_buf(), author, exclusive, IfStale::Update)?;
    let targets = if only_appeared_now {
        let rest = check_without_locking(folder, CheckDepth::Full, false, progress)?.problems;
        report.problems.extend(rest.clone());
        rest
    } else {
        report.problems.clone()
    };
    let remaining = library.resolve(&targets)?;
    let rescued_thumbnails = library.remove_loose_thumbnails(&targets)?;
    library.rebuild_thumbnails(ThumbnailScope::Missing, progress)?;
    let lacks_original = |problem: &Problem| {
        matches!(
            problem,
            Problem::MissingOriginal { .. }
                | Problem::AlteredOriginal { .. }
                | Problem::UnreadableOriginal { .. }
        )
    };
    if recovery.is_none()
        && !report.problems.iter().any(lacks_original)
        && let Some(aside) = set_aside_thumbnails.take()
    {
        delete_set_aside_thumbnails(&aside)?;
    }
    if !damaged && targets.is_empty() && !only_appeared_now {
        backup = None;
    }
    Ok(RepairReport {
        check: report,
        backup,
        recovery,
        set_aside_thumbnails,
        rescued_thumbnails,
        remaining,
    })
}

fn choose_recovery(folder: &Path, report: &CheckReport) -> Result<Option<Recovery>, Error> {
    if report.problems.contains(&Problem::DamagedDatabase) {
        return best_recovery(folder).map(Some);
    }
    Ok(report.problems.iter().find_map(|problem| match problem {
        Problem::RestartedEmpty { backup } => Some(Recovery::Backup(backup.clone())),
        _ => None,
    }))
}

fn apply_recovery(folder: &Path, recovery: &Recovery) -> Result<(), Error> {
    match recovery {
        Recovery::Backup(DatabaseBackup { path, .. }) | Recovery::EmptyBackup(path) => {
            go_back_to(folder, path)
        }
        Recovery::NewDatabase => {
            let mut new = Connection::open_in_memory()?;
            register_functions(&new)?;
            migration::update(&mut new, folder)?;
            swap_database(folder, &new)
        }
    }
}

struct FoundFile {
    prepared: PreparedFile,
    source: PathBuf,
}

impl Library {
    fn resolve(&mut self, problems: &[Problem]) -> Result<Vec<PathBuf>, Error> {
        if problems.is_empty() {
            return Ok(Vec::new());
        }
        let (matches, mut remaining) = self.read_found_files(problems)?;
        let returned = self.read_returned_originals(problems)?;
        let (folder, app) = (self.folder.clone(), self.author.app.clone());
        let read_results: Vec<&PreparedFile> = matches
            .iter()
            .map(|found| &found.prepared)
            .chain(&returned)
            .collect();
        self.write_thumbnails(&read_results)?;
        self.run_operation(OperationKind::Repair, |record| {
            if problems.contains(&Problem::StaleTextIndex) {
                rebuild_search_texts(record.transaction)?;
            }
            for problem in problems {
                mark(record, problem)?;
            }
            for prepared in &returned {
                mark_as_put_back(record, prepared)?;
            }
            register_found_files(record, &folder, &app, &matches)
        })?;
        remaining.extend(self.remove_leftovers(problems, &matches)?);
        Ok(remaining)
    }

    fn read_found_files(
        &self,
        problems: &[Problem],
    ) -> Result<(Vec<FoundFile>, Vec<PathBuf>), Error> {
        let paths: Vec<&PathBuf> = problems
            .iter()
            .filter_map(|problem| match problem {
                Problem::UnregisteredFile { path, .. } => Some(path),
                _ => None,
            })
            .collect();
        let folder = &self.folder;
        let read_results = in_parallel(&paths, &|_, _| {}, |path| {
            (path.to_path_buf(), prepare(folder, Source::File(path)))
        });
        let (mut matches, mut unreadable_files) = (Vec::new(), Vec::new());
        for (from, read_result) in read_results {
            match read_result {
                Ok(prepared) => matches.push(FoundFile {
                    prepared,
                    source: from,
                }),
                Err(Error::File { .. }) => unreadable_files.push(from),
                Err(error) => return Err(error),
            }
        }
        Ok((matches, unreadable_files))
    }

    fn read_returned_originals(&self, problems: &[Problem]) -> Result<Vec<PreparedFile>, Error> {
        problems
            .iter()
            .filter_map(|problem| match problem {
                Problem::ReturnedOriginal { fingerprint } => Some(*fingerprint),
                _ => None,
            })
            .map(|fingerprint| self.reread(fingerprint))
            .collect()
    }

    fn reread(&self, fingerprint: Fingerprint) -> Result<PreparedFile, Error> {
        let extension: String = self.connection.query_row(
            "SELECT extension FROM content WHERE fingerprint = ?1",
            [fingerprint],
            |row| row.get(0),
        )?;
        Ok(PreparedFile {
            preview: preview(&original::path(&self.folder, fingerprint, &extension)),
            fingerprint,
            extension,
            bytes: 0,
            name: String::new(),
            in_library: true,
        })
    }

    fn remove_loose_thumbnails(
        &self,
        problems: &[Problem],
    ) -> Result<Option<RescuedThumbnails>, Error> {
        let loose: Vec<Fingerprint> = problems
            .iter()
            .filter_map(|problem| match problem {
                Problem::OrphanThumbnail { fingerprint } => Some(*fingerprint),
                _ => None,
            })
            .collect();
        let rescued = self.rescue_orphan_thumbnails(&loose)?;
        for fingerprint in loose {
            self.connection.execute(
                "DELETE FROM thumbnails.thumbnail WHERE fingerprint = ?1
                 AND fingerprint NOT IN (SELECT fingerprint FROM content)",
                [fingerprint],
            )?;
        }
        Ok(rescued)
    }

    fn remove_leftovers(
        &self,
        problems: &[Problem],
        matches: &[FoundFile],
    ) -> Result<Vec<PathBuf>, Error> {
        let mut leftovers: Vec<&Path> = problems
            .iter()
            .filter_map(|problem| match problem {
                Problem::AbandonedImport { path } => Some(path.as_path()),
                _ => None,
            })
            .collect();
        for found in matches {
            let registered = self.registered_path(found.prepared.fingerprint)?;
            let is_stored = original::compute(&registered)
                .is_ok_and(|(present, _)| present == found.prepared.fingerprint);
            if is_stored && !original::same_file(&registered, &found.source) {
                leftovers.push(&found.source);
            }
        }
        Ok(leftovers
            .into_iter()
            .filter(|leftover| fs::remove_file(leftover).is_err() && leftover.exists())
            .map(Path::to_path_buf)
            .collect())
    }

    fn registered_path(&self, fingerprint: Fingerprint) -> Result<PathBuf, Error> {
        let extension: String = self.connection.query_row(
            "SELECT extension FROM content WHERE fingerprint = ?1",
            [fingerprint],
            |row| row.get(0),
        )?;
        Ok(original::path(&self.folder, fingerprint, &extension))
    }
}

fn mark(record: &Record<'_>, problem: &Problem) -> Result<(), Error> {
    let (fingerprint, condition) = match problem {
        Problem::MissingOriginal { fingerprint, .. } => (fingerprint, Condition::Missing),
        Problem::AlteredOriginal { fingerprint, .. } => (fingerprint, Condition::Altered),
        _ => return Ok(()),
    };
    record.transaction.execute(
        "UPDATE content SET condition = ?2 WHERE fingerprint = ?1",
        params![fingerprint, condition.code()],
    )?;
    notify_owners(record, *fingerprint, ChangeKind::Changed)
}

fn register_found_files(
    record: &Record<'_>,
    folder: &Path,
    app: &str,
    matches: &[FoundFile],
) -> Result<(), Error> {
    let mut recovered = None;
    for found in matches {
        let content = register_content(record, folder, &found.prepared)?;
        if content == ContentStatus::Duplicate {
            continue;
        }
        let destination = match recovered {
            Some(destination) => destination,
            None => *recovered.insert(recovered_folder(record)?),
        };
        let item = ItemId::new();
        record.transaction.execute(
            "INSERT INTO item (id, fingerprint, name, origin, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                item,
                found.prepared.fingerprint,
                recovered_name(&found.prepared),
                app,
                record.now
            ],
        )?;
        record.transaction.execute(
            "INSERT INTO item_folder (item, folder) SELECT sequence, ?2 FROM item WHERE id = ?1",
            params![item, destination],
        )?;
        record.rebuild_search_text(item)?;
        record.log_change(item, ChangeKind::Added)?;
    }
    Ok(())
}

fn recovered_name(prepared: &PreparedFile) -> String {
    let code = prepared.fingerprint.to_string();
    let short = &code[..NAME_CODE_LENGTH];
    if prepared.extension.is_empty() {
        short.to_owned()
    } else {
        format!("{short}.{}", prepared.extension)
    }
}

fn recovered_folder(record: &Record<'_>) -> Result<FolderId, Error> {
    let present = record
        .transaction
        .query_row(
            "SELECT id FROM folder WHERE name = ?1 AND parent IS NULL AND trashed_at IS NULL",
            [RECOVERED_FOLDER],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(present) = present {
        return Ok(present);
    }
    let new = FolderId::new();
    record.transaction.execute(
        "INSERT INTO folder (id, parent, name, created_at) VALUES (?1, NULL, ?2, ?3)",
        params![new, RECOVERED_FOLDER, record.now],
    )?;
    record.log_organized()?;
    Ok(new)
}

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rusqlite::{Transaction, TransactionBehavior, params};
use uuid::Uuid;

use crate::connection::now;
use crate::organize::delete_unused_tags;
use crate::reader::ChangeKind;
use crate::{
    Effect, Error, Fingerprint, ItemId, Library, OperationKind, changeset, migration, original,
};

pub const TRASH_RETENTION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const ABANDONED_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
const ITEM_FINGERPRINT_COLUMN: usize = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanupSummary {
    pub items: usize,
    pub in_use: usize,
    pub originals: usize,
    pub bytes: u64,
}

impl Library {
    pub fn empty_trash(&mut self, retention: Duration) -> Result<CleanupSummary, Error> {
        let limit = time_before_now(retention);
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        let mut cleanup = delete_records(&transaction, limit)?;
        let leftovers = orphan_contents(&transaction)?;
        cleanup.originals = leftovers.len();
        cleanup.bytes = leftovers.iter().map(|(_, _, bytes)| bytes).sum();
        if self.effect == Effect::DryRun {
            transaction.rollback()?;
            return Ok(cleanup);
        }
        for (fingerprint, extension, _) in &leftovers {
            transaction
                .prepare_cached("DELETE FROM content WHERE fingerprint = ?1")?
                .execute([fingerprint])?;
            transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO to_delete (fingerprint, extension) VALUES (?1, ?2)",
                )?
                .execute(params![fingerprint, extension])?;
        }
        forget_how_to_undo(&transaction, limit.min(time_before_now(TRASH_RETENTION)))?;
        delete_unused_tags(&transaction)?;
        transaction.commit()?;
        self.notify();
        self.delete_marked()?;
        self.delete_abandoned_imports()?;
        Ok(cleanup)
    }

    fn delete_marked(&mut self) -> Result<(), Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let marked: Vec<(Fingerprint, String)> = transaction
            .prepare("SELECT fingerprint, extension FROM to_delete")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let (mut deleted, mut failure) = (Vec::new(), None);
        for (fingerprint, extension) in marked {
            let returned = transaction
                .prepare_cached("SELECT 1 FROM content WHERE fingerprint = ?1")?
                .exists([fingerprint])?;
            if !returned {
                let path = original::path(&self.folder, fingerprint, &extension);
                if let Err(error) = delete_if_present(&path) {
                    failure.get_or_insert(error);
                    continue;
                }
                deleted.push(fingerprint);
            }
            transaction
                .prepare_cached("DELETE FROM to_delete WHERE fingerprint = ?1")?
                .execute([fingerprint])?;
        }
        transaction.commit()?;
        self.edit_thumbnails(|transaction| {
            let mut delete = transaction
                .prepare_cached("DELETE FROM thumbnails.thumbnail WHERE fingerprint = ?1")?;
            for fingerprint in &deleted {
                delete.execute([fingerprint])?;
            }
            Ok(())
        })?;
        failure.map_or(Ok(()), Err)
    }

    fn delete_abandoned_imports(&self) -> Result<(), Error> {
        let Ok(entries) = fs::read_dir(original::incoming_folder(&self.folder)) else {
            return Ok(());
        };
        for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
            let name = path.file_name().and_then(|name| name.to_str());
            if name.and_then(age).is_some_and(|age| age > ABANDONED_AFTER) {
                delete_if_present(&path)?;
            }
        }
        Ok(())
    }
}

fn delete_if_present(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(Error::file(path)(cause)),
        _ => Ok(()),
    }
}

fn time_before_now(retention: Duration) -> i64 {
    now().saturating_sub(i64::try_from(retention.as_millis()).unwrap_or(i64::MAX))
}

fn age(name: &str) -> Option<Duration> {
    let (seconds, _) = Uuid::parse_str(name).ok()?.get_timestamp()?.to_unix();
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
        .ok()
}

fn delete_records(transaction: &Transaction<'_>, limit: i64) -> Result<CleanupSummary, Error> {
    let in_use = transaction.query_row(
        "SELECT count(*) FROM item WHERE trashed_at <= ?1 AND id IN (SELECT item FROM usage)",
        [limit],
        |row| row.get(0),
    )?;
    let expired: Vec<ItemId> = transaction
        .prepare(
            "SELECT id FROM item WHERE trashed_at <= ?1 AND id NOT IN (SELECT item FROM usage)",
        )?
        .query_map([limit], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let mut delete = transaction.prepare("DELETE FROM item WHERE id = ?1")?;
    let mut set_note =
        transaction.prepare("INSERT INTO change (item, kind, at) VALUES (?1, ?2, ?3)")?;
    for item in &expired {
        delete.execute([item])?;
        set_note.execute(params![item, ChangeKind::Deleted.code(), now()])?;
    }
    transaction.execute(
        "WITH RECURSIVE kept (id, parent) AS (
             SELECT id, parent FROM folder WHERE trashed_at IS NULL OR trashed_at > ?1
             UNION SELECT folder.id, folder.parent FROM folder JOIN kept ON folder.id = kept.parent
         )
         DELETE FROM folder WHERE id NOT IN (SELECT id FROM kept)",
        [limit],
    )?;
    transaction.execute("DELETE FROM saved_query WHERE trashed_at <= ?1", [limit])?;
    Ok(CleanupSummary {
        items: expired.len(),
        in_use,
        ..CleanupSummary::default()
    })
}

fn orphan_contents(
    transaction: &Transaction<'_>,
) -> Result<Vec<(Fingerprint, String, u64)>, Error> {
    let remembered = remembered_contents(transaction)?;
    let mut query = transaction.prepare(
        "SELECT fingerprint, extension, bytes FROM content
         WHERE fingerprint NOT IN (SELECT fingerprint FROM item)
           AND fingerprint NOT IN (SELECT fingerprint FROM item_version)",
    )?;
    let mut leftovers: Vec<(Fingerprint, String, u64)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<Result<_, _>>()?;
    leftovers.retain(|(fingerprint, _, _)| !remembered.contains(fingerprint));
    Ok(leftovers)
}

fn remembered_contents(transaction: &Transaction<'_>) -> Result<HashSet<Fingerprint>, Error> {
    let mut query = transaction
        .prepare("SELECT changes FROM operation WHERE kind = ?1 AND changes NOT NULL")?;
    let mut transitions = query.query([OperationKind::ReplaceContent.code()])?;
    let mut exists = transaction.prepare("SELECT 1 FROM item WHERE sequence = ?1")?;
    let mut remembered = HashSet::new();
    while let Some(swap) = transitions.next()? {
        let changes: Vec<u8> = swap.get(0)?;
        for row in changeset::read(&changes)? {
            if row.table == "item" && exists.exists([row.value(0)])? {
                remembered.extend(row.fingerprints(ITEM_FINGERPRINT_COLUMN));
            }
        }
    }
    Ok(remembered)
}

fn forget_how_to_undo(transaction: &Transaction<'_>, limit: i64) -> Result<(), Error> {
    transaction.execute(
        "UPDATE operation SET changes = NULL WHERE at <= ?1 AND changes IS NOT NULL",
        [limit],
    )?;
    Ok(())
}

use rusqlite::{Connection, TransactionBehavior, params};

use crate::connection::now;
use crate::duplicates::write_signature;
use crate::history::ITEM_SEARCH_TEXT;
use crate::library::write_colors;
use crate::migration::SEARCH_TRIGGERS;
use crate::parallel::{ProgressFn, in_parallel};
use crate::prepare::{PreparedFile, preview};
use crate::reader::ChangeKind;
use crate::{Condition, Effect, Error, Fingerprint, Library, migration, original};

const BATCH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThumbnailScope {
    Missing,
    All,
}

impl Library {
    pub fn rebuild_thumbnails(
        &mut self,
        scope: ThumbnailScope,
        progress: ProgressFn<'_>,
    ) -> Result<usize, Error> {
        let targets = self.missing_thumbnails(scope)?;
        let folder = self.folder.clone();
        if self.effect == Effect::DryRun {
            let would_succeed = in_parallel(&targets, progress, |(fingerprint, extension)| {
                preview(&original::path(&folder, *fingerprint, extension))
                    .thumbnail()
                    .is_some()
            });
            return Ok(would_succeed.into_iter().filter(|correct| *correct).count());
        }
        let mut done_count = 0;
        for (number, batch) in targets.chunks(BATCH).enumerate() {
            let before = number * BATCH;
            let advance = |done: usize, _: usize| progress(before + done, targets.len());
            let prepared_files =
                in_parallel(batch, &advance, |(fingerprint, extension)| PreparedFile {
                    preview: preview(&original::path(&folder, *fingerprint, extension)),
                    fingerprint: *fingerprint,
                    extension: extension.clone(),
                    bytes: 0,
                    name: String::new(),
                    in_library: true,
                });
            done_count += self.replace_thumbnails(&prepared_files)?;
        }
        self.notify();
        Ok(done_count)
    }

    pub fn rebuild_text_index(&mut self) -> Result<usize, Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        rebuild_search_texts(&transaction)?;
        let items =
            transaction.query_row("SELECT count(*) FROM search_text", [], |row| row.get(0))?;
        match self.effect {
            Effect::Apply => transaction.commit()?,
            Effect::DryRun => transaction.rollback()?,
        }
        self.notify();
        Ok(items)
    }

    fn missing_thumbnails(
        &self,
        scope: ThumbnailScope,
    ) -> Result<Vec<(Fingerprint, String)>, Error> {
        let mut query = self.connection.prepare(
            "SELECT fingerprint, extension FROM content
             WHERE condition IN (0, 1, 2) AND (?1 OR width > 0)
               AND (?1 OR fingerprint NOT IN (SELECT fingerprint FROM thumbnails.thumbnail))",
        )?;
        let targets = query
            .query_map([scope == ThumbnailScope::All], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(targets)
    }

    fn replace_thumbnails(&mut self, prepared_files: &[PreparedFile]) -> Result<usize, Error> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        let mut done_count = 0;
        for prepared in prepared_files {
            let Some(image) = prepared.preview.thumbnail() else {
                continue;
            };
            transaction
                .prepare_cached("DELETE FROM thumbnails.thumbnail WHERE fingerprint = ?1")?
                .execute([prepared.fingerprint])?;
            transaction
                .prepare_cached("DELETE FROM color WHERE fingerprint = ?1")?
                .execute([prepared.fingerprint])?;
            transaction
                .prepare_cached(
                    "INSERT INTO change (item, kind, at)
                     SELECT item.id, ?2, ?3 FROM item JOIN content USING (fingerprint)
                     WHERE fingerprint = ?1 AND condition <> 0",
                )?
                .execute(params![
                    prepared.fingerprint,
                    ChangeKind::Replaced.code(),
                    now()
                ])?;
            transaction
                .prepare_cached(
                    "UPDATE content SET width = ?2, height = ?3, color = ?4, condition = ?5
                     WHERE fingerprint = ?1",
                )?
                .execute(params![
                    prepared.fingerprint,
                    image.width,
                    image.height,
                    image.color,
                    Condition::Intact.code()
                ])?;
            write_colors(&transaction, prepared)?;
            transaction
                .prepare_cached(
                    "INSERT INTO thumbnails.thumbnail (fingerprint, data) VALUES (?1, ?2)",
                )?
                .execute(params![prepared.fingerprint, image.data])?;
            write_signature(&transaction, prepared.fingerprint, &image.signature)?;
            done_count += 1;
        }
        transaction.commit()?;
        Ok(done_count)
    }
}

pub(crate) fn rebuild_search_texts(connection: &Connection) -> Result<(), Error> {
    connection.execute_batch(&format!(
        "DROP TRIGGER search_text_added;
         DROP TRIGGER search_text_removed;
         DROP TRIGGER search_text_changed;
         DELETE FROM search_text;
         INSERT INTO search_text (item, content) SELECT sequence, {ITEM_SEARCH_TEXT} FROM item;
         INSERT INTO search_index (search_index) VALUES ('rebuild');
         {SEARCH_TRIGGERS}"
    ))?;
    Ok(())
}

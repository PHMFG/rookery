use std::cmp::Reverse;
use std::collections::HashSet;

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params};

use crate::annotation::copy_annotations;
use crate::connection::SIGNATURE_TABLE;
use crate::history::Record;
use crate::organize::require;
use crate::parallel::{ProgressFn, in_parallel};
use crate::reader::ChangeKind;
use crate::signature::{MAX_LIGHTNESS_DIFFERENCE, Signature, Sketch};
use crate::{
    Effect, Error, FileKind, Fingerprint, ItemEntry, ItemId, Library, OperationKind, Reader,
};

const BATCH: usize = 256;
const MAX_RATIO_DIFFERENCE: f32 = 0.02;
const BLOCK_SEPARATOR: &str = "\n\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Similarity {
    Identical,
    Similar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicates {
    pub similarity: Similarity,
    pub items: Vec<ItemEntry>,
}

struct Candidate {
    fingerprint: Fingerprint,
    pixel_count: u64,
    ratio: f32,
    sketch: Sketch,
}

impl Reader {
    pub fn duplicates(&self) -> Result<Vec<Duplicates>, Error> {
        let snapshot = self.connection.unchecked_transaction()?;
        let mut groups = similar(&snapshot)?;
        let together: HashSet<Fingerprint> = groups.iter().flatten().copied().collect();
        groups.extend(
            with_more_than_one_item(&snapshot)?
                .into_iter()
                .filter(|fingerprint| !together.contains(fingerprint))
                .map(|fingerprint| vec![fingerprint]),
        );
        let mut duplicates = groups
            .into_iter()
            .map(|contents| self.read_group(&contents))
            .collect::<Result<Vec<_>, _>>()?;
        duplicates.sort_by_key(|group| Reverse(group.items.iter().map(|item| item.sequence).max()));
        Ok(duplicates)
    }

    fn read_group(&self, contents: &[Fingerprint]) -> Result<Duplicates, Error> {
        let mut items = Vec::new();
        for fingerprint in contents {
            self.entries(
                "item.fingerprint = ? AND item.trashed_at IS NULL",
                "item.sequence",
                vec![Value::Blob(fingerprint.bytes().to_vec())],
                |entry| items.push(entry),
            )?;
        }
        items.sort_by_key(|item| (Reverse(pixel_count(item)), item.sequence));
        Ok(Duplicates {
            similarity: match contents {
                [_] => Similarity::Identical,
                _ => Similarity::Similar,
            },
            items,
        })
    }
}

fn pixel_count(item: &ItemEntry) -> u32 {
    u32::from(item.width) * u32::from(item.height)
}

fn with_more_than_one_item(connection: &Connection) -> Result<Vec<Fingerprint>, Error> {
    let fingerprints = connection
        .prepare_cached(
            "SELECT fingerprint FROM item WHERE trashed_at IS NULL
             GROUP BY fingerprint HAVING count(*) > 1",
        )?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(fingerprints)
}

fn similar(connection: &Connection) -> Result<Vec<Vec<Fingerprint>>, Error> {
    if !has_signatures(connection)? {
        return Ok(Vec::new());
    }
    let mut comparison = Comparison::new(connection)?;
    let mut largest_first: Vec<usize> = (0..comparison.candidates.len()).collect();
    largest_first.sort_by_key(|candidate| Reverse(comparison.candidates[*candidate].pixel_count));
    let mut groups = Vec::new();
    for largest in largest_first {
        if comparison.seen[largest] {
            continue;
        }
        let group = comparison.take_group(largest)?;
        if group.len() > 1 {
            groups.push(group);
        }
    }
    Ok(groups)
}

struct Comparison<'a> {
    connection: &'a Connection,
    candidates: Vec<Candidate>,
    seen: Vec<bool>,
    loaded: Vec<Option<Box<Signature>>>,
}

impl<'a> Comparison<'a> {
    fn new(connection: &'a Connection) -> Result<Self, Error> {
        let candidates = read_candidates(connection)?;
        Ok(Self {
            connection,
            seen: vec![false; candidates.len()],
            loaded: vec![None; candidates.len()],
            candidates,
        })
    }

    fn take_group(&mut self, largest: usize) -> Result<Vec<Fingerprint>, Error> {
        self.seen[largest] = true;
        let mut group = vec![largest];
        for possible_match in self.possible_matches(largest) {
            if self.are_similar(largest, possible_match)? {
                self.seen[possible_match] = true;
                group.push(possible_match);
            }
        }
        Ok(group
            .into_iter()
            .map(|candidate| self.candidates[candidate].fingerprint)
            .collect())
    }

    fn possible_matches(&self, largest: usize) -> Vec<usize> {
        let target = &self.candidates[largest];
        let lightness = target.sketch.lightness;
        let start = self.candidates.partition_point(|candidate| {
            candidate.sketch.lightness + MAX_LIGHTNESS_DIFFERENCE < lightness
        });
        self.candidates[start..]
            .iter()
            .zip(start..)
            .take_while(|(candidate, _)| {
                candidate.sketch.lightness <= lightness + MAX_LIGHTNESS_DIFFERENCE
            })
            .filter(|(candidate, position)| !self.seen[*position] && target.may_be_copy(candidate))
            .map(|(_, position)| position)
            .collect()
    }

    fn are_similar(&mut self, one: usize, other: usize) -> Result<bool, Error> {
        for candidate in [one, other] {
            if self.loaded[candidate].is_none() {
                let signature =
                    read_signature(self.connection, self.candidates[candidate].fingerprint)?;
                self.loaded[candidate] = Some(Box::new(signature));
            }
        }
        Ok(self.loaded[one]
            .as_ref()
            .zip(self.loaded[other].as_ref())
            .is_some_and(|(first_signature, second_signature)| {
                first_signature.looks_like(second_signature)
            }))
    }
}

impl Candidate {
    fn may_be_copy(&self, other: &Self) -> bool {
        (self.ratio - other.ratio).abs() <= MAX_RATIO_DIFFERENCE
            && self.sketch.may_look_like(&other.sketch)
    }
}

fn has_signatures(connection: &Connection) -> rusqlite::Result<bool> {
    connection
        .prepare_cached("SELECT 1 FROM thumbnails.sqlite_schema WHERE name = 'signature'")?
        .exists([])
}

fn read_candidates(connection: &Connection) -> Result<Vec<Candidate>, Error> {
    let mut candidates: Vec<Candidate> = connection
        .prepare_cached(
            "SELECT fingerprint, width, height, signature.data
             FROM content JOIN thumbnails.signature USING (fingerprint)
             WHERE kind = ?1 AND width > 0 AND height > 0
               AND EXISTS (SELECT 1 FROM item
                           WHERE item.fingerprint = content.fingerprint AND trashed_at IS NULL)",
        )?
        .query_map([FileKind::Image.code()], |row| {
            let (width, height): (u32, u32) = (row.get(1)?, row.get(2)?);
            Ok(Candidate {
                fingerprint: row.get(0)?,
                pixel_count: u64::from(width) * u64::from(height),
                ratio: (width as f32 / height as f32).ln(),
                sketch: row.get::<_, Signature>(3)?.sketch(),
            })
        })?
        .collect::<Result<_, _>>()?;
    candidates.sort_by_key(|candidate| candidate.sketch.lightness);
    Ok(candidates)
}

fn read_signature(connection: &Connection, fingerprint: Fingerprint) -> Result<Signature, Error> {
    let signature = connection
        .prepare_cached("SELECT data FROM thumbnails.signature WHERE fingerprint = ?1")?
        .query_row([fingerprint], |row| row.get(0))?;
    Ok(signature)
}

impl Library {
    pub fn prepare_duplicates(&mut self, progress: ProgressFn<'_>) -> Result<usize, Error> {
        if !has_signatures(&self.connection)? {
            self.connection.execute_batch(SIGNATURE_TABLE)?;
        }
        let missing = self.missing_signatures()?;
        if self.effect == Effect::DryRun {
            return Ok(missing.len());
        }
        let mut done_count = 0;
        for (number, batch) in missing.chunks(BATCH).enumerate() {
            let advance = |done: usize, _: usize| progress(number * BATCH + done, missing.len());
            let thumbnails = self.read_thumbnails(batch)?;
            let ready: Vec<_> = in_parallel(&thumbnails, &advance, |(fingerprint, data)| {
                let image = image::load_from_memory(data).ok()?;
                Some((*fingerprint, Signature::from_image(&image)))
            })
            .into_iter()
            .flatten()
            .collect();
            done_count += ready.len();
            self.edit_thumbnails(|transaction| {
                ready.iter().try_for_each(|(fingerprint, signature)| {
                    write_signature(transaction, *fingerprint, signature)
                })
            })?;
        }
        Ok(done_count)
    }

    fn missing_signatures(&self) -> Result<Vec<Fingerprint>, Error> {
        let missing = self
            .connection
            .prepare(
                "SELECT fingerprint FROM content JOIN thumbnails.thumbnail USING (fingerprint)
                 WHERE kind = ?1
                   AND fingerprint NOT IN (SELECT fingerprint FROM thumbnails.signature)",
            )?
            .query_map([FileKind::Image.code()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(missing)
    }

    fn read_thumbnails(
        &self,
        fingerprints: &[Fingerprint],
    ) -> Result<Vec<(Fingerprint, Vec<u8>)>, Error> {
        let mut read = self
            .connection
            .prepare_cached("SELECT data FROM thumbnails.thumbnail WHERE fingerprint = ?1")?;
        let mut thumbnails = Vec::with_capacity(fingerprints.len());
        for fingerprint in fingerprints {
            let data = read.query_row([fingerprint], |row| row.get(0)).optional()?;
            thumbnails.extend(data.map(|data| (*fingerprint, data)));
        }
        Ok(thumbnails)
    }

    pub fn merge_duplicates(&mut self, kept: ItemId, duplicates: &[ItemId]) -> Result<(), Error> {
        self.run_operation(OperationKind::Merge, |record| {
            require_outside_trash(record, kept)?;
            for removed in duplicates.iter().filter(|item| **item != kept) {
                require(
                    record
                        .transaction
                        .prepare_cached(
                            "UPDATE item SET trashed_at = ?2
                             WHERE id = ?1 AND trashed_at IS NULL",
                        )?
                        .execute(params![removed, record.now])?,
                )?;
                for sum in MERGE_STATEMENTS {
                    record
                        .transaction
                        .prepare_cached(sum)?
                        .execute(params![kept, removed])?;
                }
                combine_notes(record, kept, *removed)?;
                copy_annotations(record, *removed, kept)?;
                record.log_change(*removed, ChangeKind::Trashed)?;
            }
            record.rebuild_search_text(kept)?;
            record.log_change(kept, ChangeKind::Changed)
        })
    }
}

const MERGE_STATEMENTS: [&str; 3] = [
    "INSERT OR IGNORE INTO item_folder (item, folder)
     SELECT (SELECT sequence FROM item WHERE id = ?1), folder FROM item_folder
     WHERE item = (SELECT sequence FROM item WHERE id = ?2)",
    "INSERT OR IGNORE INTO item_tag (item, tag)
     SELECT (SELECT sequence FROM item WHERE id = ?1), tag FROM item_tag
     WHERE item = (SELECT sequence FROM item WHERE id = ?2)",
    "UPDATE item SET
         rating = max(item.rating, other.rating),
         source_url = CASE item.source_url WHEN '' THEN other.source_url ELSE item.source_url END
     FROM item AS other WHERE item.id = ?1 AND other.id = ?2",
];

fn combine_notes(record: &Record<'_>, kept: ItemId, removed: ItemId) -> Result<(), Error> {
    let (one, other): (String, String) = record
        .transaction
        .prepare_cached(
            "SELECT keeper.note, leaver.note FROM item AS keeper, item AS leaver
             WHERE keeper.id = ?1 AND leaver.id = ?2",
        )?
        .query_row(params![kept, removed], |row| Ok((row.get(0)?, row.get(1)?)))?;
    record
        .transaction
        .prepare_cached("UPDATE item SET note = ?2 WHERE id = ?1")?
        .execute(params![kept, combined_note(one, other)])?;
    Ok(())
}

fn combined_note(one: String, other: String) -> String {
    if contains_block(&one, &other) {
        one
    } else if contains_block(&other, &one) {
        other
    } else {
        format!("{one}{BLOCK_SEPARATOR}{other}")
    }
}

fn contains_block(note: &str, block: &str) -> bool {
    let wrap = |text: &str| format!("{BLOCK_SEPARATOR}{text}{BLOCK_SEPARATOR}");
    block.is_empty() || wrap(note).contains(&wrap(block))
}

fn require_outside_trash(record: &Record<'_>, item: ItemId) -> Result<(), Error> {
    let present = record
        .transaction
        .prepare_cached("SELECT 1 FROM item WHERE id = ?1 AND trashed_at IS NULL")?
        .exists([item])?;
    require(usize::from(present))
}

pub(crate) fn write_signature(
    connection: &Connection,
    fingerprint: Fingerprint,
    signature: &Signature,
) -> rusqlite::Result<()> {
    if !has_signatures(connection)? {
        return Ok(());
    }
    connection
        .prepare_cached(
            "INSERT OR IGNORE INTO thumbnails.signature (fingerprint, data)
             SELECT fingerprint, ?2 FROM thumbnails.thumbnail WHERE fingerprint = ?1",
        )?
        .execute(params![fingerprint, signature])?;
    Ok(())
}

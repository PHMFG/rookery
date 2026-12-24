use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::fallible_streaming_iterator::FallibleStreamingIterator;
use rusqlite::hooks::Action;
use rusqlite::session::{ChangesetItem, ChangesetIter};
use rusqlite::types::{Value, ValueRef};

use crate::{Error, Fingerprint};

type RowKey = (String, Vec<Vec<u8>>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowChange {
    Inserted,
    Deleted,
    Changed,
}

pub(crate) struct ChangedRow {
    pub table: String,
    pub change: RowChange,
    key_columns: Vec<usize>,
    before: Vec<Option<Value>>,
    after: Vec<Option<Value>>,
}

pub(crate) fn read(changes: &[u8]) -> Result<Vec<ChangedRow>, Error> {
    let mut input = changes;
    let input: &mut dyn std::io::Read = &mut input;
    let mut rows = ChangesetIter::start_strm(&input)?;
    let mut loaded = Vec::new();
    while let Some(row) = rows.next()? {
        loaded.push(ChangedRow::read(row)?);
    }
    Ok(loaded)
}

impl ChangedRow {
    fn read(row: &ChangesetItem) -> Result<Self, Error> {
        let operation = row.op()?;
        let columns = usize::try_from(operation.number_of_columns()).unwrap_or(0);
        let change = match operation.code() {
            Action::SQLITE_INSERT => RowChange::Inserted,
            Action::SQLITE_DELETE => RowChange::Deleted,
            _ => RowChange::Changed,
        };
        let values = |exists: bool, read: &dyn Fn(usize) -> rusqlite::Result<Value>| {
            (0..columns)
                .map(|column| exists.then(|| read(column).ok()).flatten())
                .collect()
        };
        Ok(Self {
            table: operation.table_name().to_owned(),
            change,
            key_columns: row
                .pk()?
                .iter()
                .enumerate()
                .filter(|(_, is_in_key)| **is_in_key != 0)
                .map(|(column, _)| column)
                .collect(),
            before: values(change != RowChange::Inserted, &|column| {
                into_owned(row.old_value(column)?)
            }),
            after: values(change != RowChange::Deleted, &|column| {
                into_owned(row.new_value(column)?)
            }),
        })
    }

    pub fn value(&self, column: usize) -> Option<&Value> {
        self.before
            .get(column)
            .and_then(Option::as_ref)
            .or_else(|| self.after.get(column).and_then(Option::as_ref))
    }

    pub fn fingerprints(&self, column: usize) -> impl Iterator<Item = Fingerprint> {
        [&self.before, &self.after]
            .into_iter()
            .filter_map(move |values| match values.get(column) {
                Some(Some(Value::Blob(bytes))) => bytes.as_slice().try_into().ok(),
                _ => None,
            })
            .map(Fingerprint::new)
    }

    pub fn id_blob(&self) -> Option<Vec<u8>> {
        self.value(0).map(as_blob)
    }

    pub fn link(&self) -> Option<(i64, Vec<u8>)> {
        match (self.value(0), self.value(1)) {
            (Some(Value::Integer(item)), Some(other)) => Some((*item, as_blob(other))),
            _ => None,
        }
    }

    fn row_key(&self) -> RowKey {
        let key = self
            .key_columns
            .iter()
            .filter_map(|column| self.value(*column))
            .map(as_blob)
            .collect();
        (self.table.clone(), key)
    }

    fn changed_columns(&self) -> BTreeSet<usize> {
        self.after
            .iter()
            .enumerate()
            .filter_map(|(column, value)| value.as_ref().map(|_| column))
            .collect()
    }
}

enum Part {
    Whole,
    Columns(BTreeSet<usize>),
}

#[derive(Default)]
pub(crate) struct TouchedRows(HashMap<RowKey, Part>);

impl TouchedRows {
    pub fn of(rows: &[ChangedRow]) -> Self {
        let parts = rows.iter().map(|row| {
            let part = if row.change == RowChange::Changed {
                Part::Columns(row.changed_columns())
            } else {
                Part::Whole
            };
            (row.row_key(), part)
        });
        Self(parts.collect())
    }

    pub fn intersects(&self, others: &Self) -> bool {
        self.0.iter().any(|(key, part)| {
            others.0.get(key).is_some_and(|other| match (part, other) {
                (Part::Columns(mine), Part::Columns(theirs)) => !mine.is_disjoint(theirs),
                _ => true,
            })
        })
    }
}

pub(crate) fn inserted_rows<'a>(rows: &'a [ChangedRow], table: &'a str) -> HashSet<Vec<u8>> {
    rows.iter()
        .filter(|row| row.table == table && row.change == RowChange::Inserted)
        .filter_map(ChangedRow::id_blob)
        .collect()
}

fn as_blob(value: &Value) -> Vec<u8> {
    match value {
        Value::Null => Vec::new(),
        Value::Integer(number) => number.to_le_bytes().to_vec(),
        Value::Real(number) => number.to_le_bytes().to_vec(),
        Value::Text(text) => text.clone().into_bytes(),
        Value::Blob(bytes) => bytes.clone(),
    }
}

fn into_owned(value: ValueRef<'_>) -> rusqlite::Result<Value> {
    Ok(value.try_into()?)
}

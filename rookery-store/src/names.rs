use std::collections::HashMap;

use rusqlite::{OptionalExtension, Row, params_from_iter};

use crate::reader::entry_from_row;
use crate::{Error, ItemEntry, Query, Reader, Sequence};

const ENTRY_COLUMNS: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    text: String,
    ends: Vec<u32>,
    formats: Vec<u32>,
    sizes: Vec<u64>,
    known_formats: Vec<String>,
}

impl Names {
    pub fn total(&self) -> usize {
        self.ends.len()
    }

    pub fn name(&self, index: usize) -> &str {
        let end = |index: usize| self.ends.get(index).map(|end| *end as usize);
        let start = index.checked_sub(1).map_or(Some(0), end);
        start
            .zip(end(index))
            .and_then(|(start, end)| self.text.get(start..end))
            .unwrap_or_default()
    }

    pub fn format(&self, index: usize) -> &str {
        self.formats
            .get(index)
            .and_then(|format| self.known_formats.get(*format as usize))
            .map_or("", String::as_str)
    }

    pub fn bytes(&self, index: usize) -> u64 {
        self.sizes.get(index).copied().unwrap_or_default()
    }
}

#[derive(Default)]
struct NameCollector {
    names: Names,
    numbers: HashMap<String, u32>,
}

impl NameCollector {
    fn push(&mut self, name: &str, format: &str, bytes: u64) {
        let number = match self.numbers.get(format) {
            Some(number) => *number,
            None => self.learn_format(format),
        };
        self.names.text.push_str(name);
        self.names.ends.push(self.names.text.len() as u32);
        self.names.formats.push(number);
        self.names.sizes.push(bytes);
    }

    fn push_row(&mut self, row: &Row<'_>, column: usize) -> rusqlite::Result<()> {
        self.push(
            row.get_ref(column)?.as_str()?,
            row.get_ref(column + 1)?.as_str()?,
            row.get(column + 2)?,
        );
        Ok(())
    }

    fn learn_format(&mut self, format: &str) -> u32 {
        let number = self.names.known_formats.len() as u32;
        self.names.known_formats.push(format.to_owned());
        self.numbers.insert(format.to_owned(), number);
        number
    }

    fn finish(self) -> Names {
        let mut names = self.names;
        names.text.shrink_to_fit();
        names.ends.shrink_to_fit();
        names.formats.shrink_to_fit();
        names.sizes.shrink_to_fit();
        names
    }
}

impl Reader {
    pub fn names(&self, items: impl IntoIterator<Item = Sequence>) -> Result<Names, Error> {
        let snapshot = self.connection.unchecked_transaction()?;
        let mut search = snapshot.prepare_cached(
            "SELECT name, extension, bytes FROM item JOIN content USING (fingerprint)
             WHERE sequence = ?1",
        )?;
        let mut names = NameCollector::default();
        for sequence in items {
            let found = search
                .query_row([sequence], |row| names.push_row(row, 0))
                .optional()?;
            if found.is_none() {
                names.push("", "", 0);
            }
        }
        Ok(names.finish())
    }

    pub fn find_with_names(&self, query: &Query) -> Result<(Vec<ItemEntry>, Names), Error> {
        let sql_query = query.translate();
        let mut search = self.connection.prepare_cached(&format!(
            "SELECT item.sequence, width, height, content.color, kind, condition, name, extension,
                    bytes
             FROM item JOIN content USING (fingerprint) WHERE {} ORDER BY {}",
            sql_query.where_clause, sql_query.order_by
        ))?;
        let mut rows = search.query(params_from_iter(sql_query.values))?;
        let (mut entries, mut names) = (Vec::new(), NameCollector::default());
        while let Some(row) = rows.next()? {
            entries.push(entry_from_row(row)?);
            names.push_row(row, ENTRY_COLUMNS)?;
        }
        entries.shrink_to_fit();
        Ok((entries, names.finish()))
    }
}

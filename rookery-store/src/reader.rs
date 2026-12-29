use std::path::{Path, PathBuf};

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::colors::Tone;
use crate::connection::{UseLock, mark_in_use, open_for_reading, report_if_in_use};
use crate::database::require_database;
use crate::prepare::split_color;
use crate::session::SharedConnection;
use crate::text_folding::tidy;
use crate::watcher::Watcher;
use crate::{
    Annotation, Channel, Condition, Error, FileKind, FolderId, ItemId, LibraryId, OperationKind,
    Query, QueryId, Rating, Sequence, TagId, migration, original,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemEntry {
    pub sequence: Sequence,
    pub width: u16,
    pub height: u16,
    pub color: [u8; 3],
    pub kind: FileKind,
    pub condition: Condition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Trashed,
    Restored,
    Changed,
    Organized,
    Deleted,
    Replaced,
    RolledBack,
}

impl ChangeKind {
    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::Added => 1,
            Self::Trashed => 2,
            Self::Restored => 3,
            Self::Changed => 4,
            Self::Organized => 5,
            Self::Deleted => 6,
            Self::Replaced => 7,
            Self::RolledBack => 8,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Added),
            2 => Some(Self::Trashed),
            3 => Some(Self::Restored),
            4 => Some(Self::Changed),
            5 => Some(Self::Organized),
            6 => Some(Self::Deleted),
            7 => Some(Self::Replaced),
            8 => Some(Self::RolledBack),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub number: u64,
    pub item: Option<ItemId>,
    pub kind: ChangeKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemDetails {
    pub id: ItemId,
    pub sequence: Sequence,
    pub name: String,
    pub note: String,
    pub rating: Rating,
    pub source_url: String,
    pub kind: FileKind,
    pub format: String,
    pub condition: Condition,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub colors: Vec<Tone>,
    pub added_at: i64,
    pub added_by: String,
    pub trashed_at: Option<i64>,
    pub original: PathBuf,
    pub tags: Vec<String>,
    pub folders: Vec<FolderId>,
    pub usages: Vec<Usage>,
    pub annotations: Vec<Annotation>,
    pub versions: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub app: String,
    pub document: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: FolderId,
    pub parent: Option<FolderId>,
    pub name: String,
    pub items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
    pub items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedQuery {
    pub id: QueryId,
    pub name: String,
    pub query: Query,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub number: u64,
    pub app: String,
    pub channel: Channel,
    pub kind: OperationKind,
    pub at: i64,
    pub undone: bool,
    pub items: usize,
}

pub struct Reader {
    pub(crate) connection: SharedConnection,
    folder: PathBuf,
    use_lock: UseLock,
}

impl Reader {
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, Error> {
        let folder = folder.into();
        require_database(&folder)?;
        let use_lock = mark_in_use(&folder)?;
        let connection =
            SharedConnection::enter(&folder, open_for_reading).map_err(report_if_in_use)?;
        migration::require_current_format(&connection)?;
        Ok(Self {
            connection,
            folder,
            use_lock,
        })
    }

    pub(crate) fn with_use_lock(folder: &Path, use_lock: UseLock) -> Result<Self, Error> {
        Ok(Self {
            connection: SharedConnection::enter(folder, open_for_reading)?,
            folder: folder.to_path_buf(),
            use_lock,
        })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn id(&self) -> Result<LibraryId, Error> {
        library_id(&self.connection)
    }

    pub fn watcher(&self) -> Result<Watcher, Error> {
        Watcher::open(&self.folder, self.id()?, self.use_lock.clone())
    }

    pub fn total(&self) -> Result<usize, Error> {
        self.count(&Query::default())
    }

    pub fn count(&self, query: &Query) -> Result<usize, Error> {
        let sql_query = query.translate();
        let sql = format!(
            "SELECT count(*) FROM item JOIN content USING (fingerprint) WHERE {}",
            sql_query.where_clause
        );
        let total = self
            .connection
            .prepare_cached(&sql)?
            .query_row(params_from_iter(sql_query.values), |row| row.get(0))?;
        Ok(total)
    }

    pub fn find(&self, query: &Query) -> Result<Vec<ItemEntry>, Error> {
        let mut entries = Vec::new();
        self.for_each(query, |entry| entries.push(entry))?;
        entries.shrink_to_fit();
        Ok(entries)
    }

    pub fn for_each(&self, query: &Query, receive: impl FnMut(ItemEntry)) -> Result<(), Error> {
        let sql_query = query.translate();
        self.entries(
            &sql_query.where_clause,
            sql_query.order_by,
            sql_query.values,
            receive,
        )?;
        self.connection.execute_batch("PRAGMA shrink_memory;")?;
        Ok(())
    }

    pub fn item_ids(&self, query: &Query) -> Result<Vec<ItemId>, Error> {
        let sql_query = query.translate();
        let sql = format!(
            "SELECT item.id FROM item JOIN content USING (fingerprint) WHERE {} ORDER BY {}",
            sql_query.where_clause, sql_query.order_by
        );
        let mut search = self.connection.prepare_cached(&sql)?;
        let items = search
            .query_map(params_from_iter(sql_query.values), |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(items)
    }

    pub fn entry(&self, item: ItemId) -> Result<Option<ItemEntry>, Error> {
        let mut found = None;
        self.entries(
            "item.id = ?",
            "item.sequence",
            vec![Value::Blob(item.bytes().to_vec())],
            |entry| found = Some(entry),
        )?;
        Ok(found)
    }

    pub fn entries_for(&self, items: &[ItemId]) -> Result<Vec<(ItemId, ItemEntry)>, Error> {
        let mut present_items = Vec::with_capacity(items.len());
        for item in items {
            self.entries(
                "item.id = ? AND item.trashed_at IS NULL",
                "item.sequence",
                vec![Value::Blob(item.bytes().to_vec())],
                |entry| present_items.push((*item, entry)),
            )?;
        }
        Ok(present_items)
    }

    pub fn thumbnail(&self, sequence: Sequence) -> Result<Option<Vec<u8>>, Error> {
        let data = self
            .connection
            .prepare_cached(
                "SELECT data FROM thumbnails.thumbnail
                 WHERE fingerprint = (SELECT fingerprint FROM item WHERE sequence = ?1)",
            )?
            .query_row(params![sequence], |row| row.get(0))
            .optional()?;
        Ok(data)
    }

    pub fn item_id(&self, sequence: Sequence) -> Result<ItemId, Error> {
        self.connection
            .prepare_cached("SELECT id FROM item WHERE sequence = ?1")?
            .query_row([sequence], |row| row.get(0))
            .optional()?
            .ok_or(Error::ItemNotFound)
    }

    pub fn original_path(&self, item: ItemId) -> Result<PathBuf, Error> {
        original_path_of(&self.connection, &self.folder, item)
    }

    pub fn details(&self, item: ItemId) -> Result<ItemDetails, Error> {
        let mut details = self
            .connection
            .prepare_cached(
                "SELECT item.id, item.sequence, name, note, rating, source_url, kind, extension,
                        condition, bytes, width, height, added_at, origin, trashed_at, fingerprint,
                        (SELECT count(*) FROM item_version WHERE item = item.sequence)
                 FROM item JOIN content USING (fingerprint) WHERE id = ?1",
            )?
            .query_row([item], |row| self.read_details(row))
            .optional()?
            .ok_or(Error::ItemNotFound)?;
        details.colors = self.colors(item)?;
        details.tags = self.list(
            "SELECT tag.name FROM tag
             JOIN item_tag ON item_tag.tag = tag.id
             WHERE item_tag.item = ?1 ORDER BY key",
            details.sequence,
            |row| row.get(0),
        )?;
        details.folders = self.list(
            "SELECT folder.id FROM folder JOIN item_folder ON item_folder.folder = folder.id
             WHERE item_folder.item = ?1 AND folder.trashed_at IS NULL ORDER BY folder.name",
            details.sequence,
            |row| row.get(0),
        )?;
        details.usages = self.usages(item)?;
        details.annotations = self.annotations(item)?;
        Ok(details)
    }

    pub fn usages(&self, item: ItemId) -> Result<Vec<Usage>, Error> {
        self.list(
            "SELECT app, document FROM usage WHERE item = ?1 ORDER BY app, document",
            item,
            |row| {
                Ok(Usage {
                    app: row.get(0)?,
                    document: row.get(1)?,
                })
            },
        )
    }

    pub fn folders(&self) -> Result<Vec<Folder>, Error> {
        self.list(
            "SELECT id, parent, name,
                    (SELECT count(*) FROM item_folder JOIN item ON item.sequence = item_folder.item
                     WHERE item_folder.folder = folder.id AND item.trashed_at IS NULL)
             FROM folder WHERE trashed_at IS NULL AND ?1 ORDER BY name COLLATE alphabetical, id",
            true,
            |row| {
                Ok(Folder {
                    id: row.get(0)?,
                    parent: row.get(1)?,
                    name: row.get(2)?,
                    items: row.get(3)?,
                })
            },
        )
    }

    pub fn find_folder(
        &self,
        name: &str,
        parent: Option<FolderId>,
    ) -> Result<Option<FolderId>, Error> {
        let folder = self
            .connection
            .prepare_cached(
                "SELECT id FROM folder WHERE parent IS ?1 AND name = ?2 AND trashed_at IS NULL
                 ORDER BY created_at, id LIMIT 1",
            )?
            .query_row(params![parent, tidy(name)], |row| row.get(0))
            .optional()?;
        Ok(folder)
    }

    pub fn tags(&self) -> Result<Vec<Tag>, Error> {
        self.list(
            "SELECT id, name,
                    (SELECT count(*) FROM item_tag JOIN item ON item.sequence = item_tag.item
                     WHERE item_tag.tag = tag.id AND item.trashed_at IS NULL)
             FROM tag
             WHERE EXISTS (SELECT 1 FROM item_tag WHERE tag = tag.id) AND ?1
             ORDER BY key",
            true,
            |row| {
                Ok(Tag {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    items: row.get(2)?,
                })
            },
        )
    }

    pub fn saved_queries(&self) -> Result<Vec<SavedQuery>, Error> {
        let rows: Vec<(QueryId, String, String)> = self.list(
            "SELECT id, name, query FROM saved_query
             WHERE trashed_at IS NULL AND ?1 ORDER BY name COLLATE alphabetical, id",
            true,
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, name, json)| {
                let query = serde_json::from_str(&json).ok()?;
                Some(SavedQuery { id, name, query })
            })
            .collect())
    }

    pub fn documents_of(&self, app: &str) -> Result<Vec<String>, Error> {
        self.list(
            "SELECT DISTINCT document FROM usage WHERE app = ?1 ORDER BY document",
            app,
            |row| row.get(0),
        )
    }

    pub fn data(&self, app: &str, key: &str) -> Result<Option<Vec<u8>>, Error> {
        let value = self
            .connection
            .prepare_cached("SELECT value FROM app_data WHERE app = ?1 AND key = ?2")?
            .query_row([app, key], |row| row.get(0))
            .optional()?;
        Ok(value)
    }

    pub fn history(&self, limit: usize) -> Result<Vec<Operation>, Error> {
        let mut search = self.connection.prepare_cached(
            "SELECT number, app, channel, kind, at, undone,
                    (SELECT count(DISTINCT item) FROM change
                     WHERE operation = operation.number AND kind <> 5)
             FROM operation ORDER BY number DESC",
        )?;
        let known = search.query_map([], |row| {
            let Some(kind) = OperationKind::from_code(row.get(3)?) else {
                return Ok(None);
            };
            Ok(Some(Operation {
                number: row.get(0)?,
                app: row.get(1)?,
                channel: Channel::from_code(row.get(2)?),
                kind,
                at: row.get(4)?,
                undone: row.get::<_, u8>(5)? == 1,
                items: row.get(6)?,
            }))
        })?;
        let history = known
            .filter_map(Result::transpose)
            .take(limit)
            .collect::<Result<_, _>>()?;
        Ok(history)
    }

    pub fn changes_since(&self, number: u64) -> Result<Vec<Change>, Error> {
        let rows: Vec<(u64, ItemId, u8)> = self.list(
            "SELECT number, item, kind FROM change WHERE number > ?1 ORDER BY number",
            number,
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        Ok(rows
            .into_iter()
            .filter_map(|(number, item, code)| {
                ChangeKind::from_code(code).map(|change_kind| Change {
                    number,
                    item: (!matches!(change_kind, ChangeKind::Organized | ChangeKind::RolledBack))
                        .then_some(item),
                    kind: change_kind,
                })
            })
            .collect())
    }

    pub fn last_change(&self) -> Result<u64, Error> {
        let number =
            self.connection
                .query_row("SELECT ifnull(max(number), 0) FROM change", [], |row| {
                    row.get(0)
                })?;
        Ok(number)
    }

    pub(crate) fn entries(
        &self,
        where_clause: &str,
        order_by: &str,
        values: Vec<Value>,
        mut receive: impl FnMut(ItemEntry),
    ) -> Result<(), Error> {
        let sql = format!(
            "SELECT item.sequence, width, height, content.color, kind, condition
             FROM item JOIN content USING (fingerprint) WHERE {where_clause} ORDER BY {order_by}"
        );
        let mut search = self.connection.prepare_cached(&sql)?;
        let mut rows = search.query(params_from_iter(values))?;
        while let Some(row) = rows.next()? {
            receive(entry_from_row(row)?);
        }
        Ok(())
    }

    fn colors(&self, item: ItemId) -> Result<Vec<Tone>, Error> {
        self.list(
            "SELECT color, share FROM color
             WHERE fingerprint = (SELECT fingerprint FROM item WHERE id = ?1) ORDER BY position",
            item,
            |row| {
                Ok(Tone {
                    color: split_color(row.get(0)?),
                    share: row.get(1)?,
                })
            },
        )
    }

    fn read_details(&self, row: &Row<'_>) -> rusqlite::Result<ItemDetails> {
        let format: String = row.get(7)?;
        Ok(ItemDetails {
            id: row.get(0)?,
            sequence: row.get(1)?,
            name: row.get(2)?,
            note: row.get(3)?,
            rating: Rating::added(row.get(4)?),
            source_url: row.get(5)?,
            kind: FileKind::from_code(row.get(6)?),
            condition: Condition::from_code(row.get(8)?),
            bytes: row.get(9)?,
            width: row.get(10)?,
            height: row.get(11)?,
            added_at: row.get(12)?,
            added_by: row.get(13)?,
            trashed_at: row.get(14)?,
            original: original::path(&self.folder, row.get(15)?, &format),
            versions: row.get(16)?,
            format,
            colors: Vec::new(),
            tags: Vec::new(),
            folders: Vec::new(),
            usages: Vec::new(),
            annotations: Vec::new(),
        })
    }

    pub(crate) fn list<T>(
        &self,
        sql: &str,
        value: impl rusqlite::ToSql,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>, Error> {
        let mut search = self.connection.prepare_cached(sql)?;
        let list = search.query_map([value], read)?.collect::<Result<_, _>>()?;
        Ok(list)
    }
}

pub(crate) fn entry_from_row(row: &Row<'_>) -> rusqlite::Result<ItemEntry> {
    Ok(ItemEntry {
        sequence: row.get(0)?,
        width: to_dimension(row.get(1)?),
        height: to_dimension(row.get(2)?),
        color: split_color(row.get(3)?),
        kind: FileKind::from_code(row.get(4)?),
        condition: Condition::from_code(row.get(5)?),
    })
}

pub(crate) fn library_id(connection: &Connection) -> Result<LibraryId, Error> {
    let id = connection.query_row("SELECT id FROM library", [], |row| row.get(0))?;
    Ok(id)
}

pub(crate) fn original_path_of(
    connection: &Connection,
    folder: &Path,
    item: ItemId,
) -> Result<PathBuf, Error> {
    connection
        .prepare_cached(
            "SELECT fingerprint, extension FROM item JOIN content USING (fingerprint) WHERE id = ?1",
        )?
        .query_row([item], |row| {
            let extension: String = row.get(1)?;
            Ok(original::path(folder, row.get(0)?, &extension))
        })
        .optional()?
        .ok_or(Error::ItemNotFound)
}

fn to_dimension(pixels: u32) -> u16 {
    u16::try_from(pixels).unwrap_or(u16::MAX)
}

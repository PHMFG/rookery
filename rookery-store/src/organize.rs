use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::history::Record;
use crate::library::register_content;
use crate::reader::ChangeKind;
use crate::text_folding::{fold_text, tidy};
use crate::{Error, FolderId, ItemId, Library, OperationKind, PreparedFile, Query, QueryId, TagId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Rating(u8);

impl TryFrom<u8> for Rating {
    type Error = &'static str;

    fn try_from(stars: u8) -> Result<Self, Self::Error> {
        Self::new(stars).ok_or("the rating goes from 0 to 5")
    }
}

impl From<Rating> for u8 {
    fn from(rating: Rating) -> Self {
        rating.0
    }
}

impl Rating {
    pub const NONE: Self = Self(0);
    pub const MAX: Self = Self(5);

    pub const fn new(stars: u8) -> Option<Self> {
        if stars <= Self::MAX.0 {
            Some(Self(stars))
        } else {
            None
        }
    }

    pub const fn stars(self) -> u8 {
        self.0
    }

    pub(crate) const fn added(stars: u8) -> Self {
        match Self::new(stars) {
            Some(rating) => rating,
            None => Self::MAX,
        }
    }
}

impl Library {
    pub fn rename(&mut self, item: ItemId, name: &str) -> Result<(), Error> {
        self.rename_many(&[(item, name)])
    }

    pub fn rename_many(&mut self, names: &[(ItemId, impl AsRef<str>)]) -> Result<(), Error> {
        let names = names
            .iter()
            .map(|(item, name)| Ok((*item, clean_name(name.as_ref())?)))
            .collect::<Result<Vec<_>, Error>>()?;
        self.run_operation(OperationKind::Rename, |record| {
            names.iter().try_for_each(|(item, name)| {
                change_item(
                    record,
                    *item,
                    "UPDATE item SET nome = ?2 WHERE id = ?1",
                    name,
                )
            })
        })
    }

    pub fn set_note(&mut self, item: ItemId, note: &str) -> Result<(), Error> {
        self.run_operation(OperationKind::SetNote, |record| {
            change_item(
                record,
                item,
                "UPDATE item SET nota = ?2 WHERE id = ?1",
                note,
            )
        })
    }

    pub fn set_rating(&mut self, items: &[ItemId], rating: Rating) -> Result<(), Error> {
        self.run_operation(OperationKind::SetRating, |record| {
            let mut swap = record
                .transaction
                .prepare_cached("UPDATE item SET avaliacao = ?2 WHERE id = ?1")?;
            for item in items {
                require(swap.execute(params![item, rating.stars()])?)?;
                record.log_change(*item, ChangeKind::Changed)?;
            }
            Ok(())
        })
    }

    pub fn set_source_url(&mut self, item: ItemId, source_url: &str) -> Result<(), Error> {
        self.run_operation(OperationKind::SetNote, |record| {
            change_item(
                record,
                item,
                "UPDATE item SET endereco = ?2 WHERE id = ?1",
                source_url,
            )
        })
    }

    pub fn replace_content(&mut self, item: ItemId, new: &PreparedFile) -> Result<(), Error> {
        let folder = self.folder.clone();
        self.write_thumbnails(&[new])?;
        self.run_operation(OperationKind::ReplaceContent, |record| {
            register_content(record, &folder, new)?;
            require_item(record, item)?;
            record.transaction.execute(
                "INSERT OR IGNORE INTO item_versao (item, impressao, trocada_em)
                 SELECT ordem, impressao, ?2 FROM item WHERE id = ?1",
                params![item, record.now],
            )?;
            record.transaction.execute(
                "UPDATE item SET impressao = ?2 WHERE id = ?1",
                params![item, new.fingerprint],
            )?;
            record.log_change(item, ChangeKind::Replaced)
        })
    }

    pub fn add_tags(&mut self, items: &[ItemId], tags: &[&str]) -> Result<(), Error> {
        self.run_operation(OperationKind::AddTags, |record| {
            let tags = tags
                .iter()
                .map(|name| ensure_tag(record, name))
                .collect::<Result<Vec<_>, _>>()?;
            let mut join_conditions = record.transaction.prepare_cached(
                "INSERT OR IGNORE INTO item_etiqueta (item, etiqueta)
                 SELECT ordem, ?2 FROM item WHERE id = ?1",
            )?;
            for item in items {
                require_item(record, *item)?;
                for tag in &tags {
                    join_conditions.execute(params![item, tag])?;
                }
                record.rebuild_search_text(*item)?;
                record.log_change(*item, ChangeKind::Changed)?;
            }
            Ok(())
        })
    }

    pub fn remove_tag(&mut self, items: &[ItemId], tag: &str) -> Result<(), Error> {
        let key = tag_key(tag);
        self.run_operation(OperationKind::RemoveTag, |record| {
            let mut detach = record.transaction.prepare_cached(
                "DELETE FROM item_etiqueta
                 WHERE item = (SELECT ordem FROM item WHERE id = ?1)
                   AND etiqueta = (SELECT id FROM etiqueta WHERE chave = ?2)",
            )?;
            for item in items {
                require_item(record, *item)?;
                detach.execute(params![item, key])?;
                record.rebuild_search_text(*item)?;
                record.log_change(*item, ChangeKind::Changed)?;
            }
            delete_unused_tags(record.transaction)
        })
    }

    pub fn rename_tag(&mut self, old: &str, new: &str) -> Result<(), Error> {
        let (old, name) = (tag_key(old), clean_name(new)?);
        let key = tag_key(&name);
        self.run_operation(OperationKind::RenameTag, |record| {
            if !tag_exists(record, &old)? {
                return Err(Error::TagNotFound);
            }
            let items = items_with_tag(record, &old)?;
            if old == key || !tag_exists(record, &key)? {
                record.transaction.execute(
                    "UPDATE etiqueta SET chave = ?2, nome = ?3 WHERE chave = ?1",
                    params![old, key, name],
                )?;
            } else {
                record.transaction.execute(
                    "INSERT OR IGNORE INTO item_etiqueta (item, etiqueta)
                     SELECT item, (SELECT id FROM etiqueta WHERE chave = ?2) FROM item_etiqueta
                     WHERE etiqueta = (SELECT id FROM etiqueta WHERE chave = ?1)",
                    params![old, key],
                )?;
                record.transaction.execute(
                    "DELETE FROM item_etiqueta
                     WHERE etiqueta = (SELECT id FROM etiqueta WHERE chave = ?1)",
                    [&old],
                )?;
                delete_unused_tags(record.transaction)?;
            }
            for item in items {
                record.rebuild_search_text(item)?;
                record.log_change(item, ChangeKind::Changed)?;
            }
            Ok(())
        })
    }

    pub fn create_folder(
        &mut self,
        name: &str,
        parent: Option<FolderId>,
    ) -> Result<FolderId, Error> {
        let name = clean_name(name)?;
        self.run_operation(OperationKind::CreateFolder, |record| {
            if let Some(parent) = parent {
                require_folder(record, parent)?;
            }
            let folder = FolderId::new();
            record.transaction.execute(
                "INSERT INTO pasta (id, mae, nome, criada_em) VALUES (?1, ?2, ?3, ?4)",
                params![folder, parent, name, record.now],
            )?;
            record.log_organized()?;
            Ok(folder)
        })
    }

    pub fn rename_folder(&mut self, folder: FolderId, name: &str) -> Result<(), Error> {
        let name = clean_name(name)?;
        self.run_operation(OperationKind::EditFolder, |record| {
            require_folder(record, folder)?;
            record.transaction.execute(
                "UPDATE pasta SET nome = ?2 WHERE id = ?1",
                params![folder, name],
            )?;
            record.log_organized()
        })
    }

    pub fn move_folder(&mut self, folder: FolderId, parent: Option<FolderId>) -> Result<(), Error> {
        self.run_operation(OperationKind::EditFolder, |record| {
            require_folder(record, folder)?;
            if let Some(parent) = parent {
                require_folder(record, parent)?;
                if is_inside(record, parent, folder)? {
                    return Err(Error::FolderInsideItself);
                }
            }
            record.transaction.execute(
                "UPDATE pasta SET mae = ?2 WHERE id = ?1",
                params![folder, parent],
            )?;
            record.log_organized()
        })
    }

    pub fn delete_folder(&mut self, folder: FolderId) -> Result<(), Error> {
        self.run_operation(OperationKind::DeleteFolder, |record| {
            require_folder(record, folder)?;
            record.transaction.execute(
                "WITH RECURSIVE dentro (id) AS (
                     VALUES (?1)
                     UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                 )
                 UPDATE pasta SET lixeira_em = ?2
                 WHERE id IN (SELECT id FROM dentro) AND lixeira_em IS NULL",
                params![folder, record.now],
            )?;
            record.log_organized()
        })
    }

    pub fn restore_folder(&mut self, folder: FolderId) -> Result<(), Error> {
        self.run_operation(OperationKind::RestoreFolder, |record| {
            let when: Option<i64> = record
                .transaction
                .query_row(
                    "SELECT lixeira_em FROM pasta WHERE id = ?1 AND lixeira_em IS NOT NULL",
                    [folder],
                    |row| row.get(0),
                )
                .optional()?;
            let when = when.ok_or(Error::FolderNotFound)?;
            record.transaction.execute(
                "WITH RECURSIVE dentro (id) AS (
                     VALUES (?1)
                     UNION SELECT pasta.id FROM pasta JOIN dentro ON pasta.mae = dentro.id
                 )
                 UPDATE pasta SET lixeira_em = NULL
                 WHERE id IN (SELECT id FROM dentro) AND lixeira_em = ?2",
                params![folder, when],
            )?;
            record.transaction.execute(
                "UPDATE pasta SET mae = NULL
                 WHERE id = ?1 AND mae IN (SELECT id FROM pasta WHERE lixeira_em IS NOT NULL)",
                [folder],
            )?;
            record.log_organized()
        })
    }

    pub fn add_to_folder(&mut self, items: &[ItemId], folder: FolderId) -> Result<(), Error> {
        self.run_operation(OperationKind::AddToFolder, |record| {
            require_folder(record, folder)?;
            organize_items(
                record,
                items,
                folder,
                "INSERT OR IGNORE INTO item_pasta (item, pasta)
                 SELECT ordem, ?2 FROM item WHERE id = ?1",
            )
        })
    }

    pub fn remove_from_folder(&mut self, items: &[ItemId], folder: FolderId) -> Result<(), Error> {
        self.run_operation(OperationKind::RemoveFromFolder, |record| {
            organize_items(
                record,
                items,
                folder,
                "DELETE FROM item_pasta
                 WHERE item = (SELECT ordem FROM item WHERE id = ?1) AND pasta = ?2",
            )
        })
    }

    pub fn save_query(&mut self, name: &str, query: &Query) -> Result<QueryId, Error> {
        let name = clean_name(name)?;
        let json = serde_json::to_string(query).map_err(Error::UnreadableQuery)?;
        serde_json::from_str::<Query>(&json).map_err(Error::UnreadableQuery)?;
        self.run_operation(OperationKind::SaveQuery, |record| {
            let id = QueryId::new();
            record.transaction.execute(
                "INSERT INTO consulta_salva (id, nome, consulta) VALUES (?1, ?2, ?3)",
                params![id, name, json],
            )?;
            record.log_organized()?;
            Ok(id)
        })
    }

    pub fn delete_query(&mut self, query: QueryId) -> Result<(), Error> {
        self.run_operation(OperationKind::DeleteQuery, |record| {
            require(record.transaction.execute(
                "UPDATE consulta_salva SET lixeira_em = ?2 WHERE id = ?1 AND lixeira_em IS NULL",
                params![query, record.now],
            )?)?;
            record.log_organized()
        })
    }
}

pub(crate) fn require(rows: usize) -> Result<(), Error> {
    if rows == 0 {
        Err(Error::ItemNotFound)
    } else {
        Ok(())
    }
}

pub(crate) fn tag_key(name: &str) -> String {
    tidy(name).to_lowercase()
}

fn clean_name(name: &str) -> Result<String, Error> {
    let name = tidy(name);
    if fold_text(&name).is_empty() {
        Err(Error::EmptyName)
    } else {
        Ok(name)
    }
}

fn change_item(record: &Record<'_>, item: ItemId, sql: &str, value: &str) -> Result<(), Error> {
    let mut change = record.transaction.prepare_cached(sql)?;
    require(change.execute(params![item, value])?)?;
    record.rebuild_search_text(item)?;
    record.log_change(item, ChangeKind::Changed)
}

fn organize_items(
    record: &Record<'_>,
    items: &[ItemId],
    folder: FolderId,
    sql: &str,
) -> Result<(), Error> {
    let mut relocate = record.transaction.prepare_cached(sql)?;
    for item in items {
        require_item(record, *item)?;
        relocate.execute(params![item, folder])?;
        record.log_change(*item, ChangeKind::Changed)?;
    }
    Ok(())
}

fn require_item(record: &Record<'_>, item: ItemId) -> Result<(), Error> {
    let exists = record
        .transaction
        .prepare_cached("SELECT 1 FROM item WHERE id = ?1")?
        .exists([item])?;
    require(usize::from(exists))
}

fn require_folder(record: &Record<'_>, folder: FolderId) -> Result<(), Error> {
    let exists = record
        .transaction
        .prepare_cached("SELECT 1 FROM pasta WHERE id = ?1 AND lixeira_em IS NULL")?
        .exists([folder])?;
    if exists {
        Ok(())
    } else {
        Err(Error::FolderNotFound)
    }
}

fn is_inside(record: &Record<'_>, folder: FolderId, from: FolderId) -> Result<bool, Error> {
    let inside = record
        .transaction
        .prepare_cached(
            "WITH RECURSIVE acima (id) AS (
                 VALUES (?1)
                 UNION SELECT pasta.mae FROM pasta JOIN acima ON pasta.id = acima.id
                 WHERE pasta.mae IS NOT NULL
             )
             SELECT 1 FROM acima WHERE id = ?2",
        )?
        .exists(params![folder, from])?;
    Ok(inside)
}

fn ensure_tag(record: &Record<'_>, name: &str) -> Result<TagId, Error> {
    let name = clean_name(name)?;
    let key = tag_key(&name);
    record.transaction.execute(
        "INSERT INTO etiqueta (id, chave, nome) VALUES (?1, ?2, ?3) ON CONFLICT (chave) DO NOTHING",
        params![TagId::new(), key, name],
    )?;
    let tag =
        record
            .transaction
            .query_row("SELECT id FROM etiqueta WHERE chave = ?1", [key], |row| {
                row.get(0)
            })?;
    Ok(tag)
}

fn tag_exists(record: &Record<'_>, key: &str) -> Result<bool, Error> {
    let exists = record
        .transaction
        .prepare_cached("SELECT 1 FROM etiqueta WHERE chave = ?1")?
        .exists([key])?;
    Ok(exists)
}

fn items_with_tag(record: &Record<'_>, key: &str) -> Result<Vec<ItemId>, Error> {
    let mut query = record.transaction.prepare_cached(
        "SELECT item.id FROM item
         JOIN item_etiqueta ON item_etiqueta.item = item.ordem
         JOIN etiqueta ON etiqueta.id = item_etiqueta.etiqueta
         WHERE etiqueta.chave = ?1",
    )?;
    let items = query
        .query_map([key], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(items)
}

pub(crate) fn delete_unused_tags(connection: &Connection) -> Result<(), Error> {
    connection.execute(
        "DELETE FROM etiqueta WHERE id NOT IN (SELECT etiqueta FROM item_etiqueta)",
        [],
    )?;
    Ok(())
}

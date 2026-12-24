use std::fs;
use std::path::Path;

use crate::connection::{database_path, thumbnails_path, use_exclusively};
use crate::{Error, FileKind, Format, Reader, migration};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub format: Format,
    pub items: usize,
    pub trashed: usize,
    pub folders: usize,
    pub tags: usize,
    pub originals: usize,
    pub bytes: u64,
    pub database_bytes: u64,
    pub thumbnail_bytes: u64,
    pub by_kind: Vec<(FileKind, usize)>,
    pub apps: Vec<AppVisit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppVisit {
    pub app: String,
    pub format: u32,
    pub seen_at: i64,
    pub can_open: bool,
}

pub fn in_use(folder: &Path) -> bool {
    database_path(folder).is_file() && use_exclusively(folder).is_err()
}

impl Reader {
    pub fn summary(&self) -> Result<Summary, Error> {
        let format = migration::check(&self.connection)?;
        let number = |sql: &str| -> Result<usize, Error> {
            Ok(self.connection.query_row(sql, [], |row| row.get(0))?)
        };
        let bytes =
            self.connection
                .query_row("SELECT ifnull(sum(bytes), 0) FROM conteudo", [], |row| {
                    row.get(0)
                })?;
        Ok(Summary {
            format,
            items: number("SELECT count(*) FROM item WHERE lixeira_em IS NULL")?,
            trashed: number("SELECT count(*) FROM item WHERE lixeira_em IS NOT NULL")?,
            folders: number("SELECT count(*) FROM pasta WHERE lixeira_em IS NULL")?,
            tags: number("SELECT count(DISTINCT etiqueta) FROM item_etiqueta")?,
            originals: number("SELECT count(*) FROM conteudo")?,
            bytes,
            database_bytes: size(&database_path(self.folder())),
            thumbnail_bytes: size(&thumbnails_path(self.folder())),
            by_kind: self.list(
                "SELECT tipo, count(*) FROM item JOIN conteudo USING (impressao)
                 WHERE lixeira_em IS NULL AND ?1 GROUP BY tipo ORDER BY 2 DESC, 1",
                true,
                |row| Ok((FileKind::from_code(row.get(0)?), row.get(1)?)),
            )?,
            apps: self.list(
                "SELECT nome, formato, visto_em, formato >= (SELECT minima FROM versao)
                 FROM app WHERE ?1 ORDER BY visto_em DESC, nome",
                true,
                |row| {
                    Ok(AppVisit {
                        app: row.get(0)?,
                        format: row.get(1)?,
                        seen_at: row.get(2)?,
                        can_open: row.get(3)?,
                    })
                },
            )?,
        })
    }
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |data| data.len())
}

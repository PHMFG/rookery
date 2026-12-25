use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

use crate::Error;
use crate::connection::{database_path, has_table, open_ignoring_journal};
use crate::original::originals_folder;

const FORMAT_TABLE: &str = "versao";
const FIRST_FORMAT_IN_ENGLISH: u32 = 4;
const FILES: [&str; 2] = ["uso.lock", "miniaturas.db"];
const FOLDERS: [&str; 2] = ["originais", "copias"];

pub(crate) fn refuse(folder: &Path) -> Result<(), Error> {
    if is_old(folder) {
        Err(Error::MadeByTestVersion)
    } else {
        Ok(())
    }
}

pub(crate) fn is_old(folder: &Path) -> bool {
    is_old_database(&database_path(folder)).unwrap_or_else(|| looks_old(folder))
}

pub(crate) fn is_old_database(database: &Path) -> Option<bool> {
    let connection = open_ignoring_journal(database).ok()?;
    has_old_format(&connection).ok()?
}

pub(crate) fn has_old_format(connection: &Connection) -> rusqlite::Result<Option<bool>> {
    if !has_table(connection, FORMAT_TABLE)? {
        return Ok(None);
    }
    let format: Option<u32> = connection
        .query_row("SELECT atual FROM versao", [], |row| row.get(0))
        .optional()?;
    Ok(format.map(|format| format < FIRST_FORMAT_IN_ENGLISH))
}

fn looks_old(folder: &Path) -> bool {
    let has_file = FILES.iter().any(|name| folder.join(name).is_file());
    let has_folder = FOLDERS.iter().any(|name| folder.join(name).is_dir());
    has_file && has_folder && !originals_folder(folder).exists()
}

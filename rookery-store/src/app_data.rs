use std::fs;
use std::path::PathBuf;

use rusqlite::params;

use crate::{Error, ItemId, Library};

const CODE_LENGTH: usize = 8;

impl Library {
    pub fn set_data(&mut self, key: &str, value: &[u8]) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "INSERT INTO app_data (app, key, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT (app, key) DO UPDATE SET value = excluded.value",
                params![app, key, value],
            )?;
            Ok(())
        })
    }

    pub fn delete_data(&mut self, key: &str) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "DELETE FROM app_data WHERE app = ?1 AND key = ?2",
                [app, key],
            )?;
            Ok(())
        })
    }

    pub fn set_usages(&mut self, document: &str, items: &[ItemId]) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "DELETE FROM usage WHERE app = ?1 AND document = ?2",
                [app, document],
            )?;
            let mut insert = transaction.prepare_cached(
                "INSERT OR IGNORE INTO usage (item, app, document) VALUES (?1, ?2, ?3)",
            )?;
            for item in items {
                insert.execute(params![item, app, document])?;
            }
            Ok(())
        })
    }

    pub fn rename_document(&mut self, old: &str, new: &str) -> Result<(), Error> {
        if old == new {
            return Ok(());
        }
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "INSERT OR IGNORE INTO usage (item, app, document)
                 SELECT item, app, ?3 FROM usage WHERE app = ?1 AND document = ?2",
                [app, old, new],
            )?;
            transaction.execute(
                "DELETE FROM usage WHERE app = ?1 AND document = ?2",
                [app, old],
            )?;
            Ok(())
        })
    }

    pub fn app_folder(&self) -> Result<PathBuf, Error> {
        let folder = self.folder.join("apps").join(folder_name(&self.author.app));
        fs::create_dir_all(&folder).map_err(Error::file(&folder))?;
        Ok(folder)
    }

    fn write_app_data(
        &mut self,
        write: impl FnOnce(&rusqlite::Transaction<'_>, &str) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let transaction = self.connection.begin()?;
        write(&transaction, &self.author.app)?;
        transaction.finish(self.effect)?;
        self.notify();
        Ok(())
    }
}

fn folder_name(app: &str) -> String {
    let folded = |letter: char| {
        letter.is_ascii_lowercase() || letter.is_ascii_digit() || matches!(letter, '-' | '.')
    };
    if app.starts_with(|letter: char| letter.is_ascii_lowercase()) && app.chars().all(folded) {
        return app.to_owned();
    }
    let readable: String = app
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let code = blake3::hash(app.as_bytes()).to_hex();
    format!("{readable}_{}", &code[..CODE_LENGTH])
}

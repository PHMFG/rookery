use std::fs;
use std::path::PathBuf;

use rusqlite::{TransactionBehavior, params};

use crate::{Effect, Error, ItemId, Library, migration};

const CODE_LENGTH: usize = 8;

impl Library {
    pub fn set_data(&mut self, key: &str, value: &[u8]) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "INSERT INTO dado (app, chave, valor) VALUES (?1, ?2, ?3)
                 ON CONFLICT (app, chave) DO UPDATE SET valor = excluded.valor",
                params![app, key, value],
            )?;
            Ok(())
        })
    }

    pub fn delete_data(&mut self, key: &str) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute("DELETE FROM dado WHERE app = ?1 AND chave = ?2", [app, key])?;
            Ok(())
        })
    }

    pub fn set_usages(&mut self, document: &str, items: &[ItemId]) -> Result<(), Error> {
        self.write_app_data(|transaction, app| {
            transaction.execute(
                "DELETE FROM uso WHERE app = ?1 AND documento = ?2",
                [app, document],
            )?;
            let mut insert = transaction.prepare_cached(
                "INSERT OR IGNORE INTO uso (item, app, documento) VALUES (?1, ?2, ?3)",
            )?;
            for item in items {
                insert.execute(params![item, app, document])?;
            }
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
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        migration::check(&transaction)?;
        write(&transaction, &self.author.app)?;
        match self.effect {
            Effect::Apply => transaction.commit()?,
            Effect::DryRun => transaction.rollback()?,
        }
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

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::backup::back_up_before_upgrade;
use crate::connection::has_table;
use crate::{Error, old_library};

struct Migration {
    version: u32,
    minimum: u32,
    sql: &'static str,
}

const MIGRATIONS: [Migration; 1] = [Migration {
    version: 4,
    minimum: 4,
    sql: include_str!("migrations/4.sql"),
}];

pub(crate) const SEARCH_TRIGGERS: &str = include_str!("migrations/search-triggers.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub current: u32,
    pub minimum: u32,
}

pub(crate) fn known_format() -> u32 {
    migrations().last().map_or(0, |last| last.version)
}

pub(crate) fn has_no_format(connection: &Connection) -> Result<bool, Error> {
    Ok(format(connection)?.current == 0)
}

pub(crate) fn check(connection: &Connection) -> Result<Format, Error> {
    let format = format(connection)?;
    if format.minimum > known_format() {
        Err(Error::AppTooOld {
            library: format.current,
            app: known_format(),
        })
    } else {
        Ok(format)
    }
}

pub(crate) fn require_known_format(connection: &Connection) -> Result<(), Error> {
    let library = check(connection)?.current;
    let app = known_format();
    if library > app {
        Err(Error::AppTooOld { library, app })
    } else {
        Ok(())
    }
}

pub(crate) fn require_current_format(connection: &Connection) -> Result<Format, Error> {
    let format = check(connection)?;
    if format.current < known_format() {
        Err(Error::OutdatedFormat {
            library: format.current,
        })
    } else {
        Ok(format)
    }
}

#[cfg(not(test))]
const fn migrations() -> &'static [Migration] {
    &MIGRATIONS
}

#[cfg(test)]
fn migrations() -> &'static [Migration] {
    tests::known_migrations()
}

pub(crate) fn update(connection: &mut Connection, folder: &Path) -> Result<(), Error> {
    apply(connection, folder, migrations())
}

fn apply(
    connection: &mut Connection,
    folder: &Path,
    migrations: &[Migration],
) -> Result<(), Error> {
    let known_version = migrations.last().map_or(0, |last| last.version);
    let Format {
        current: previous,
        minimum,
    } = format(connection)?;
    if minimum > known_version {
        return Err(Error::AppTooOld {
            library: previous,
            app: known_version,
        });
    }
    if previous >= known_version {
        return Ok(());
    }
    if previous > 0 {
        back_up_before_upgrade(connection, folder, previous)?;
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let present = format(&transaction)?.current;
    for migration in migrations.iter().filter(|new| new.version > present) {
        transaction.execute_batch(migration.sql)?;
        transaction.execute("DELETE FROM version", [])?;
        transaction.execute(
            "INSERT INTO version (current, minimum) VALUES (?1, ?2)",
            [migration.version, migration.minimum],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn format(connection: &Connection) -> Result<Format, Error> {
    const NONE: Format = Format {
        current: 0,
        minimum: 0,
    };
    if !has_table(connection, "version")? {
        return if old_library::has_old_format(connection)? == Some(true) {
            Err(Error::MadeByTestVersion)
        } else {
            Ok(NONE)
        };
    }
    let format = connection
        .query_row("SELECT current, minimum FROM version", [], |row| {
            Ok(Format {
                current: row.get(0)?,
                minimum: row.get(1)?,
            })
        })
        .optional()?;
    Ok(format.unwrap_or(NONE))
}

#[cfg(test)]
mod tests;

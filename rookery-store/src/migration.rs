use std::path::Path;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

use crate::Error;
use crate::backup::back_up_before_upgrade;

struct Migration {
    version: u32,
    minimum: u32,
    sql: &'static str,
}

const MIGRATIONS: [Migration; 3] = [
    Migration {
        version: 1,
        minimum: 1,
        sql: include_str!("migrations/1.sql"),
    },
    Migration {
        version: 2,
        minimum: 2,
        sql: include_str!("migrations/2.sql"),
    },
    Migration {
        version: 3,
        minimum: 2,
        sql: include_str!("migrations/3.sql"),
    },
];

pub(crate) const SEARCH_TRIGGERS: &str = include_str!("migrations/search-triggers.sql");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub current: u32,
    pub minimum: u32,
}

pub(crate) fn known_format() -> u32 {
    MIGRATIONS.last().map_or(0, |last| last.version)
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

pub(crate) fn update(connection: &mut Connection, folder: &Path) -> Result<(), Error> {
    apply(connection, folder, &MIGRATIONS)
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
    if !connection.table_exists(Some("main"), "version")? {
        return Ok(NONE);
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
mod tests {
    use rusqlite::params;

    use super::*;
    use crate::connection::register_functions;

    const SECOND_VERSION: &str = include_str!("migrations/2.sql");

    const ADDITIVE: Migration = Migration {
        version: 4,
        minimum: 2,
        sql: "ALTER TABLE item ADD COLUMN cheiro TEXT",
    };

    const INCOMPATIBLE: Migration = Migration {
        version: 5,
        minimum: 5,
        sql: "ALTER TABLE item ADD COLUMN gosto TEXT",
    };

    const BROKEN: Migration = Migration {
        version: 4,
        minimum: 2,
        sql: "ALTER TABLE item ADD COLUMN cheiro TEXT; INSERT INTO nada VALUES (1)",
    };

    fn database(folder: &Path, migrations: &[Migration]) -> Connection {
        let mut connection = Connection::open(folder.join("rookery.db")).unwrap();
        register_functions(&connection).unwrap();
        apply(&mut connection, folder, migrations).unwrap();
        connection
    }

    fn with(new: Migration) -> Vec<Migration> {
        MIGRATIONS.into_iter().chain([new]).collect()
    }

    fn versions(connection: &Connection) -> (u32, u32) {
        let format = format(connection).unwrap();
        (format.current, format.minimum)
    }

    #[test]
    fn a_version_1_library_gets_the_new_format_without_losing_anything() {
        let folder = tempfile::tempdir().unwrap();
        let [first, ..] = MIGRATIONS;
        let mut connection = database(folder.path(), &[first]);
        for (fingerprint, extension, width) in [
            ([1_u8; 32], "png", 10),
            ([2; 32], "jpg", 0),
            ([3; 32], "mp4", 0),
        ] {
            connection
                .execute(
                    "INSERT INTO content VALUES (?1, ?2, 10, ?3, ?3, 0)",
                    params![fingerprint, extension, width],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO item (id, fingerprint, name, origin, added_at)
                     VALUES (?1, ?1, 'Pássaro.' || ?2, 'teste', 1)",
                    params![fingerprint, extension],
                )
                .unwrap();
        }
        update(&mut connection, folder.path()).unwrap();
        let mut query = connection
            .prepare("SELECT extension, kind, condition FROM content ORDER BY extension")
            .unwrap();
        let rows: Vec<(String, u8, u8)> = query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            rows,
            [
                ("jpg".to_owned(), 1, 2),
                ("mp4".to_owned(), 2, 1),
                ("png".to_owned(), 1, 0)
            ]
        );
        let matches: u32 = connection
            .query_row(
                "SELECT count(*) FROM search_index WHERE search_index MATCH '\"passaro\"'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(matches, 3);
    }

    #[test]
    fn rebuilt_triggers_are_the_same_as_the_migration_ones() {
        assert!(SECOND_VERSION.contains(SEARCH_TRIGGERS.trim()));
    }

    #[test]
    fn migrating_leaves_a_backup_of_the_previous_database() {
        let folder = tempfile::tempdir().unwrap();
        let mut connection = database(folder.path(), &MIGRATIONS);
        apply(&mut connection, folder.path(), &with(ADDITIVE)).unwrap();
        assert_eq!(versions(&connection), (4, 2));
        let backup = Connection::open(folder.path().join("backups/rookery-v3.db")).unwrap();
        assert_eq!(versions(&backup), (3, 2));
    }

    #[test]
    fn a_migration_that_fails_midway_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let mut connection = database(folder.path(), &MIGRATIONS);
        assert!(apply(&mut connection, folder.path(), &with(BROKEN)).is_err());
        assert_eq!(versions(&connection), (3, 2));
        assert!(!connection.column_exists(None, "item", "cheiro").unwrap());
    }

    #[test]
    fn a_previous_app_opens_a_newer_compatible_library() {
        let folder = tempfile::tempdir().unwrap();
        let mut connection = database(folder.path(), &with(ADDITIVE));
        assert!(update(&mut connection, folder.path()).is_ok());
        assert_eq!(versions(&connection), (4, 2));
    }

    #[test]
    fn a_previous_app_refuses_an_incompatible_library() {
        let folder = tempfile::tempdir().unwrap();
        let mut connection = database(folder.path(), &with(INCOMPATIBLE));
        for reply in [
            update(&mut connection, folder.path()),
            check(&connection).map(drop),
        ] {
            assert!(matches!(
                reply,
                Err(Error::AppTooOld { library: 5, app: 3 })
            ));
        }
    }
}

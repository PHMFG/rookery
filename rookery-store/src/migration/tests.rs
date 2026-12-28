use std::cell::Cell;
use std::fs;
use std::path::PathBuf;

use super::*;
use crate::connection::register_functions;
use crate::{
    Author, CheckDepth, Effect, ItemId, Library, Problem, Query, Reader, Rule, Spot, repair,
    restore,
};

const fn future(version: u32, minimum: u32, sql: &'static str) -> Migration {
    Migration {
        version,
        minimum,
        sql,
    }
}

const ADD_COLUMN: &str = "ALTER TABLE item ADD COLUMN scent TEXT";
const BREAK_MIDWAY: &str = "ALTER TABLE item ADD COLUMN scent TEXT; INSERT INTO nowhere VALUES (1)";

const FIRST: Migration = {
    let [first] = MIGRATIONS;
    first
};
static ADDITIVE: [Migration; 2] = [FIRST, future(5, 4, ADD_COLUMN)];
static INCOMPATIBLE: [Migration; 2] = [FIRST, future(6, 6, ADD_COLUMN)];
static BROKEN: [Migration; 2] = [FIRST, future(5, 4, BREAK_MIDWAY)];

thread_local! {
    static KNOWN: Cell<&'static [Migration]> = const { Cell::new(&MIGRATIONS) };
}

pub(super) fn known_migrations() -> &'static [Migration] {
    KNOWN.get()
}

fn update_the_app(migrations: &'static [Migration]) {
    KNOWN.set(migrations);
}

fn database(folder: &Path) -> Connection {
    let mut connection = Connection::open(folder.join("rookery.db")).unwrap();
    register_functions(&connection).unwrap();
    update(&mut connection, folder).unwrap();
    connection
}

fn versions(connection: &Connection) -> (u32, u32) {
    let format = format(connection).unwrap();
    (format.current, format.minimum)
}

fn open(folder: &Path) -> Library {
    Library::open_or_create(folder, Author::screen("test")).unwrap()
}

fn add(library: &mut Library, name: &str) -> ItemId {
    let outside = tempfile::tempdir().unwrap();
    let source = outside.path().join(name);
    fs::write(&source, name).unwrap();
    library.add(&source).unwrap().item()
}

fn backups(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder.join("backups")) else {
        return Vec::new();
    };
    entries.map(|entry| entry.unwrap().path()).collect()
}

fn items_in(database: &Path) -> u32 {
    Connection::open(database)
        .unwrap()
        .query_row("SELECT count(*) FROM item", [], |row| row.get(0))
        .unwrap()
}

fn emptied_as_another(database: &Path) {
    Connection::open(database)
        .unwrap()
        .execute_batch(
            "PRAGMA foreign_keys = OFF;
             DELETE FROM item_folder; DELETE FROM item_tag; DELETE FROM item;
             DELETE FROM folder; DELETE FROM tag; DELETE FROM saved_query;
             DELETE FROM app_data; DELETE FROM content;
             UPDATE library SET id = randomblob(16);",
        )
        .unwrap();
}

#[test]
fn a_new_library_warns_programs_made_before_the_english_names() {
    let folder = tempfile::tempdir().unwrap();
    let connection = database(folder.path());
    let warning = connection
        .query_row("SELECT atual, minima FROM versao", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    assert_eq!((versions(&connection), warning), ((4, 4), (4, 4)));
}

#[test]
fn rebuilt_triggers_are_the_same_as_the_migration_ones() {
    assert!(FIRST.sql.contains(SEARCH_TRIGGERS.trim()));
}

#[test]
fn migrating_leaves_a_backup_of_the_previous_database() {
    let folder = tempfile::tempdir().unwrap();
    drop(database(folder.path()));
    update_the_app(&ADDITIVE);
    assert_eq!(versions(&database(folder.path())), (5, 4));
    let backup = Connection::open(folder.path().join("backups/rookery-v4.db")).unwrap();
    assert_eq!(versions(&backup), (4, 4));
}

#[test]
fn a_migration_that_fails_midway_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut connection = database(folder.path());
    update_the_app(&BROKEN);
    assert!(update(&mut connection, folder.path()).is_err());
    assert_eq!(versions(&connection), (4, 4));
    assert!(!connection.column_exists(None, "item", "scent").unwrap());
}

#[test]
fn a_previous_app_opens_a_newer_compatible_library() {
    let folder = tempfile::tempdir().unwrap();
    update_the_app(&ADDITIVE);
    let mut connection = database(folder.path());
    update_the_app(&MIGRATIONS);
    assert!(update(&mut connection, folder.path()).is_ok());
    assert_eq!(versions(&connection), (5, 4));
}

#[test]
fn a_previous_app_refuses_an_incompatible_library() {
    let folder = tempfile::tempdir().unwrap();
    update_the_app(&INCOMPATIBLE);
    let mut connection = database(folder.path());
    update_the_app(&MIGRATIONS);
    for reply in [
        update(&mut connection, folder.path()),
        check(&connection).map(drop),
    ] {
        assert!(matches!(
            reply,
            Err(Error::AppTooOld { library: 6, app: 4 })
        ));
    }
}

#[test]
fn a_reader_and_a_maintenance_command_do_not_change_the_format() {
    let folder = tempfile::tempdir().unwrap();
    add(&mut open(folder.path()), "one.txt");
    update_the_app(&ADDITIVE);
    let replies = [
        Reader::open(folder.path()).map(drop),
        Library::open(folder.path(), Author::maintenance("test")).map(drop),
    ];
    for reply in replies {
        assert!(matches!(reply, Err(Error::OutdatedFormat { library: 4 })));
    }
    assert_eq!(backups(folder.path()), Vec::<PathBuf>::new());
    let database = Connection::open(folder.path().join("rookery.db")).unwrap();
    assert_eq!(versions(&database), (4, 4));
}

#[test]
fn an_older_library_migrates_and_stays_in_order() {
    let folder = tempfile::tempdir().unwrap();
    let mut library = open(folder.path());
    let bird = add(&mut library, "Pássaro blue.txt");
    add(&mut library, "cat.txt");
    library.add_tags(&[bird], &["Paraná"]).unwrap();
    library.set_note(bird, "high in the pine").unwrap();
    drop(library);
    update_the_app(&ADDITIVE);
    let mut library = open(folder.path());
    let reader = library.reader().unwrap();
    for rule in [
        Rule::Text("passaro".into()),
        Rule::Text("pine".into()),
        Rule::Tag("Paraná".into()),
    ] {
        let query = Query::default().with(rule);
        assert_eq!(reader.item_ids(&query).unwrap(), [bird]);
    }
    let middle = Spot::new(0.5, 0.5).unwrap();
    library.create_annotation(bird, middle, "nest").unwrap();
    let nest = Query::default().with(Rule::Text("nest".into()));
    assert_eq!(reader.item_ids(&nest).unwrap(), [bird]);
    drop((library, reader));
    let report = crate::check(folder.path(), CheckDepth::Full, &|_, _| {}).unwrap();
    assert_eq!((report.items, report.problems), (2, Vec::new()));
}

#[test]
fn the_backup_taken_before_migrating_has_what_the_library_had_then() {
    let folder = tempfile::tempdir().unwrap();
    add(&mut open(folder.path()), "one.txt");
    update_the_app(&BROKEN);
    for _ in 0..3 {
        assert!(Library::open(folder.path(), Author::screen("test")).is_err());
    }
    assert_eq!(
        backups(folder.path()).len(),
        1,
        "trying again does not repeat the same backup"
    );
    update_the_app(&MIGRATIONS);
    let mut library = open(folder.path());
    add(&mut library, "two.txt");
    add(&mut library, "three.txt");
    drop(library);
    update_the_app(&ADDITIVE);
    drop(open(folder.path()));
    let mut kept: Vec<u32> = backups(folder.path())
        .iter()
        .map(|backup| items_in(backup))
        .collect();
    kept.sort_unstable();
    assert_eq!(kept, [1, 3], "the backup from each attempt stays");
}

#[test]
fn the_pre_upgrade_backup_is_never_replaced_by_another() {
    let (outside, inside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = inside.path();
    add(&mut open(root), "one.txt");
    let other = outside.path().join("other.db");
    fs::copy(root.join("rookery.db"), &other).unwrap();
    emptied_as_another(&other);
    update_the_app(&ADDITIVE);
    drop(open(root));
    let first = root.join("backups/rookery-v4.db");
    let before = fs::read(&first).unwrap();
    for _ in 0..2 {
        restore(root, &other, Effect::Apply, &|_, _| {}).unwrap();
        drop(open(root));
    }
    assert!(
        fs::read(&first).unwrap() == before,
        "the backup was replaced"
    );
    let mut made = backups(root);
    made.retain(|backup| backup.to_string_lossy().contains("rookery-v4"));
    assert!(made.len() > 1, "the new one was not made");
}

#[test]
fn an_older_library_that_restarted_empty_goes_back_to_the_backup_with_content() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let mut library = open(root);
    library.create_folder("Birds", None).unwrap();
    add(&mut library, "one.txt");
    library.back_up_today().unwrap();
    drop(library);
    emptied_as_another(&root.join("rookery.db"));
    update_the_app(&ADDITIVE);
    let problems = || {
        crate::check(root, CheckDepth::Full, &|_, _| {})
            .unwrap()
            .problems
    };
    let [
        Problem::OutdatedFormat { version: 4 },
        Problem::RestartedEmpty { .. },
    ] = problems()[..]
    else {
        unreachable!("{:?}", problems());
    };
    repair(root, Author::maintenance("test"), Effect::Apply, &|_, _| {}).unwrap();
    let folders = Reader::open(root).unwrap().folders().unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(problems(), []);
}

#[test]
fn a_program_that_looked_before_the_library_was_created_sees_it_afterwards() {
    let folder = tempfile::tempdir().unwrap();
    let mut early = Connection::open(folder.path().join("rookery.db")).unwrap();
    register_functions(&early).unwrap();
    assert!(has_no_format(&early).unwrap());
    drop(database(folder.path()));
    update(&mut early, folder.path()).unwrap();
    assert_eq!(versions(&early), (4, 4));
}

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, image, open, text};
use rookery_store::{
    Author, Effect, Error, Library, Reader, Rule, ThumbnailScope, repair, restore,
};
use rusqlite::Connection;

const VERSION_1: &str = include_str!("../src/migrations/1.sql");

fn snapshot(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    files(folder)
        .into_iter()
        .filter(|path| {
            let name = path.to_string_lossy();
            !name.ends_with(".lock") && !name.ends_with("-shm") && !name.ends_with("-wal")
        })
        .map(|path| {
            (
                path.clone(),
                fs::read(path).expect("the test sets up what it needs"),
            )
        })
        .collect()
}

fn names(folder: &Path) -> Vec<PathBuf> {
    snapshot(folder).into_keys().collect()
}

fn dry_run(root: &Path) -> Library {
    open(root).with_effect(Effect::DryRun)
}

fn version_1_library(root: &Path, names: &[&str]) {
    let connection =
        Connection::open(root.join("rookery.db")).expect("the test sets up what it needs");
    if !connection
        .table_exists(None, "version")
        .expect("the test sets up what it needs")
    {
        connection
            .execute_batch(VERSION_1)
            .expect("the test sets up what it needs");
        connection
            .execute("INSERT INTO version VALUES (1, 1)", [])
            .expect("the test sets up what it needs");
        Connection::open(root.join("thumbnails.db"))
            .expect("the test sets up what it needs")
            .execute_batch(
                "CREATE TABLE thumbnail (
                     fingerprint BLOB PRIMARY KEY NOT NULL,
                     data BLOB NOT NULL
                 ) STRICT",
            )
            .expect("the test sets up what it needs");
    }
    for name in names {
        let fingerprint = *blake3::hash(name.as_bytes()).as_bytes();
        let json = blake3::hash(name.as_bytes()).to_hex().to_string();
        let subfolder = root.join("originals").join(&json[..2]);
        fs::create_dir_all(&subfolder).expect("the test sets up what it needs");
        text(&subfolder, &format!("{json}.txt"), name);
        connection
            .execute(
                "INSERT INTO content VALUES (?1, 'txt', ?2, 0, 0, 0)",
                rusqlite::params![fingerprint, name.len()],
            )
            .expect("the test sets up what it needs");
        connection
            .execute(
                "INSERT INTO item (id, fingerprint, name, origin, added_at)
                 VALUES (randomblob(16), ?1, ?2, 'antigo', 1)",
                rusqlite::params![fingerprint, name],
            )
            .expect("the test sets up what it needs");
    }
}

fn version(path: &Path) -> u32 {
    Connection::open(path)
        .expect("the test sets up what it needs")
        .query_row("SELECT current FROM version", [], |row| row.get(0))
        .expect("the test sets up what it needs")
}

#[test]
fn dry_run_of_the_daily_backup_writes_nothing() {
    let inside = folder();
    add_text(&mut open(inside.path()), "a.txt", "one");
    let library = dry_run(inside.path());
    let before = names(inside.path());
    library.back_up_today().unwrap();
    assert_eq!(names(inside.path()), before);
}

#[test]
fn dry_run_of_thumbnails_gives_the_same_number_as_rebuilding() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    library
        .add(&image(outside.path(), "good.png", [1, 2, 3]))
        .unwrap();
    library
        .add(&text(outside.path(), "broken.jpg", "not an image"))
        .unwrap();
    let plan = dry_run(inside.path())
        .rebuild_thumbnails(ThumbnailScope::All, &|_, _| {})
        .unwrap();
    let done = library
        .rebuild_thumbnails(ThumbnailScope::All, &|_, _| {})
        .unwrap();
    assert_eq!(plan, done);
}

#[test]
fn dry_run_of_add_says_the_same_when_the_duplicate_original_is_gone() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = library
        .add(&text(outside.path(), "a.jpg", "the same photo"))
        .unwrap()
        .item();
    fs::remove_file(library.original_path(item).unwrap()).unwrap();
    let other = text(outside.path(), "a.jpeg", "the same photo");
    let plan = dry_run(inside.path()).add(&other);
    let done = library.add(&other);
    assert_eq!(plan.is_ok(), done.is_ok(), "{plan:?} {done:?}");
}

#[test]
fn dry_run_of_restore_and_repair_creates_and_changes_no_file() {
    let (outside, inside) = (folder(), folder());
    let backup = outside.path().join("backup");
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "one");
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    text(&inside.path().join("originals"), "loose.txt", "lost");
    let before = snapshot(inside.path());
    restore(inside.path(), &backup, Effect::DryRun, &|_, _| {}).unwrap();
    repair(
        inside.path(),
        Author::maintenance("test"),
        Effect::DryRun,
        &|_, _| {},
    )
    .unwrap();
    assert!(snapshot(inside.path()) == before);
}

#[test]
fn dry_run_on_an_old_library_does_not_change_the_format() {
    let inside = folder();
    version_1_library(inside.path(), &["one"]);
    let reply = Library::open(inside.path(), Author::maintenance("test"))
        .map(|b| b.with_effect(Effect::DryRun));
    drop(reply);
    assert_eq!(version(&inside.path().join("rookery.db")), 1);
}

#[test]
fn version_1_migrates_keeps_a_backup_and_leaves_everything_in_order() {
    let inside = folder();
    version_1_library(inside.path(), &["Pássaro blue", "cat"]);
    assert!(matches!(
        Reader::open(inside.path()).map(drop),
        Err(Error::OutdatedFormat { library: 1 })
    ));
    let library = open(inside.path());
    let reader = library.reader().unwrap();
    let matches = reader
        .count(&rookery_store::Query::default().with(Rule::Text("passaro".into())))
        .unwrap();
    assert_eq!((reader.total().unwrap(), matches), (2, 1));
    assert_eq!(version(&inside.path().join("backups/rookery-v1.db")), 1);
    drop((library, reader));
    let report =
        rookery_store::check(inside.path(), rookery_store::CheckDepth::Full, &|_, _| {}).unwrap();
    assert!(report.is_ok(), "{:?}", report.problems);
}

#[test]
fn the_backup_taken_before_migrating_has_what_the_library_had_then() {
    let inside = folder();
    let database = inside.path().join("rookery.db");
    version_1_library(inside.path(), &["one"]);
    Connection::open(&database)
        .unwrap()
        .execute_batch("CREATE TABLE app (atrapalha)")
        .unwrap();
    for _ in 0..3 {
        assert!(Library::open(inside.path(), Author::screen("test")).is_err());
    }
    let backups = || common::files(&inside.path().join("backups"));
    assert_eq!(
        backups().len(),
        1,
        "trying again does not repeat the same backup"
    );
    assert_eq!(version(&database), 1);
    Connection::open(&database)
        .unwrap()
        .execute_batch("DROP TABLE app")
        .unwrap();
    version_1_library(inside.path(), &["two", "three"]);
    open(inside.path());
    let mut added_items: Vec<u32> = backups()
        .iter()
        .map(|backup| {
            Connection::open(backup)
                .unwrap()
                .query_row("SELECT count(*) FROM item", [], |row| row.get(0))
                .unwrap()
        })
        .collect();
    added_items.sort_unstable();
    assert_eq!(added_items, [1, 3], "the backup from each attempt stays");
}

#[test]
fn an_old_app_does_not_write_to_a_library_that_became_too_new_while_it_was_open() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let source = text(outside.path(), "b.txt", "two");
    Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .execute_batch("UPDATE version SET current = 9, minimum = 9")
        .unwrap();
    let before = names(inside.path());
    assert!(library.rename(item, "x").is_err());
    assert!(library.undo().is_err());
    assert!(library.set_data("a", b"b").is_err());
    assert!(library.empty_trash(std::time::Duration::ZERO).is_err());
    assert!(library.rebuild_text_index().is_err());
    assert!(library.add(&source).is_err());
    assert!(Library::open(inside.path(), Author::screen("test")).is_err());
    assert_eq!(names(inside.path()), before);
}

#[test]
fn reading_still_works_when_the_thumbnail_database_was_deleted() {
    let inside = folder();
    add_text(&mut open(inside.path()), "a.txt", "one");
    fs::remove_file(inside.path().join("thumbnails.db")).unwrap();
    let reply = Reader::open(inside.path()).map(|reader| reader.total().unwrap());
    assert!(matches!(reply, Ok(1)), "{reply:?}");
}

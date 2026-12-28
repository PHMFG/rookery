mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, open, text};
use rookery_store::{
    Author, CheckDepth, Effect, Error, Library, Reader, check, in_use, repair, restore,
};
use rusqlite::Connection;
use tempfile::TempDir;

const FROM_TEST_VERSIONS: [&str; 3] = ["v0.1.0", "v0.1.1", "v0.2.0"];
const LEFT_BY_THE_OLD_PROGRAM: [&str; 3] = ["uso.lock", "abertura.lock", "miniaturas.db"];

type Contents = BTreeMap<PathBuf, Vec<u8>>;

fn contents(folder: &Path) -> Contents {
    files(folder)
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).expect("the file can be read");
            (path, bytes)
        })
        .collect()
}

fn without_sidecars(mut contents: Contents) -> Contents {
    contents.retain(|path, _| {
        let name = path.to_string_lossy();
        !name.ends_with("-wal") && !name.ends_with("-shm")
    });
    contents
}

fn old_library(version: &str) -> TempDir {
    let inside = folder();
    let stored = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/libraries")
        .join(version);
    for file in files(&stored) {
        let relative = file
            .strip_prefix(&stored)
            .expect("the file is inside the sample");
        let copy = inside.path().join(relative);
        fs::create_dir_all(copy.parent().expect("the file has a folder"))
            .expect("the folder is created");
        fs::copy(&file, copy).expect("the file is copied");
    }
    inside
}

fn refusals(root: &Path) -> Vec<(&'static str, Option<Error>)> {
    let outside = folder();
    let source = text(outside.path(), "new.txt", "new");
    let backup = outside.path().join("backup");
    open(&outside.path().join("library"))
        .back_up_to(&backup, &|_, _| {})
        .expect("a new library can be backed up");
    let maintenance = || Author::maintenance("test");
    vec![
        ("open", Library::open(root, Author::screen("test")).err()),
        ("maintain", Library::open(root, maintenance()).err()),
        (
            "create",
            Library::open_or_create(root, Author::screen("test")).err(),
        ),
        ("read", Reader::open(root).err()),
        ("prepare", Library::prepare(root, &source).err()),
        ("check", check(root, CheckDepth::Full, &|_, _| {}).err()),
        (
            "plan the repair",
            repair(root, maintenance(), Effect::DryRun, &|_, _| {}).err(),
        ),
        (
            "repair",
            repair(root, maintenance(), Effect::Apply, &|_, _| {}).err(),
        ),
        (
            "replace with a backup",
            restore(root, &backup, Effect::Apply, &|_, _| {}).err(),
        ),
    ]
}

fn assert_refused_and_unchanged(root: &Path, case: &str) {
    let before = contents(root);
    for (action, error) in refusals(root) {
        assert!(
            matches!(error, Some(Error::MadeByTestVersion)),
            "{case}, {action}: {error:?}"
        );
        assert!(contents(root) == before, "{case}, {action}: files changed");
    }
    assert!(!in_use(root), "{case}");
    assert!(contents(root) == before, "{case}, in use: files changed");
}

#[test]
fn a_library_from_a_test_version_is_refused_and_stays_the_same() {
    for version in FROM_TEST_VERSIONS {
        assert_refused_and_unchanged(old_library(version).path(), version);
    }
}

#[test]
fn an_old_library_open_in_the_old_program_is_refused_and_stays_the_same() {
    for version in FROM_TEST_VERSIONS {
        let inside = old_library(version);
        let root = inside.path();
        for lock in ["uso.lock", "abertura.lock"] {
            fs::write(root.join(lock), "").unwrap();
        }
        let old_program = Connection::open(root.join("rookery.db")).unwrap();
        old_program
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA wal_autocheckpoint = 0;
                 UPDATE item SET nota = 'written by the old program';",
            )
            .unwrap();
        assert!(fs::metadata(root.join("rookery.db-wal")).unwrap().len() > 0);
        assert_refused_and_unchanged(root, version);
        let written: u32 = old_program
            .query_row(
                "SELECT count(*) FROM item WHERE nota = 'written by the old program'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(written > 0);
    }
}

#[test]
fn an_old_library_without_a_readable_database_is_refused_and_stays_the_same() {
    for version in FROM_TEST_VERSIONS {
        let inside = old_library(version);
        let database = inside.path().join("rookery.db");
        fs::write(&database, [3; 60_000]).unwrap();
        assert_refused_and_unchanged(inside.path(), "damaged database");
        fs::write(&database, "").unwrap();
        assert_refused_and_unchanged(inside.path(), "empty database");
        fs::remove_file(&database).unwrap();
        assert_refused_and_unchanged(inside.path(), "missing database");
    }
}

#[test]
fn a_new_library_does_not_go_back_to_a_backup_from_a_test_version() {
    for version in FROM_TEST_VERSIONS {
        let (old, inside) = (old_library(version), folder());
        add_text(&mut open(inside.path()), "a.txt", "one");
        let old_before = contents(old.path());
        let before = without_sidecars(contents(inside.path()));
        for backup in [old.path().to_path_buf(), old.path().join("rookery.db")] {
            for effect in [Effect::DryRun, Effect::Apply] {
                let reply = restore(inside.path(), &backup, effect, &|_, _| {});
                assert!(
                    matches!(reply, Err(Error::MadeByTestVersion)),
                    "{version}: {reply:?}"
                );
            }
        }
        assert!(contents(old.path()) == old_before);
        assert!(without_sidecars(contents(inside.path())) == before);
    }
}

#[test]
fn what_an_old_program_leaves_behind_does_not_make_a_new_library_old() {
    let inside = folder();
    let root = inside.path();
    add_text(&mut open(root), "a.txt", "one");
    for name in LEFT_BY_THE_OLD_PROGRAM {
        fs::write(root.join(name), "").unwrap();
    }
    assert_eq!(open(root).reader().unwrap().total().unwrap(), 1);
    open(root).back_up_today().unwrap();
    fs::write(root.join("rookery.db"), [3; 60_000]).unwrap();
    fs::create_dir(root.join("copias")).unwrap();
    repair(root, Author::maintenance("test"), Effect::Apply, &|_, _| {}).unwrap();
    assert_eq!(open(root).reader().unwrap().total().unwrap(), 1);
}

#[test]
fn the_refusal_says_what_happened_and_what_to_do() {
    let old = old_library("v0.2.0");
    let error = Reader::open(old.path()).map(drop).unwrap_err();
    assert_eq!(
        error.to_string(),
        "this library was made by a test version, and nothing was changed; open it with Rookery 0.2.0"
    );
}

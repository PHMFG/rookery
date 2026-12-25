mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, image, open, text};
use rookery_store::{Author, Effect, Library, Reader, ThumbnailScope, repair, restore};
use rusqlite::Connection;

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

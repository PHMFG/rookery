mod common;

use std::time::Duration;

use common::{add_text, folder, open, open_as};
use rookery_store::{Author, Effect, ItemId, Library};
use rusqlite::Connection;

const NONE: [&str; 0] = [];

fn documents(library: &Library, app: &str) -> Vec<String> {
    let reader = library.reader().expect("the library can be read");
    reader.documents_of(app).expect("the documents can be read")
}

fn used_in(library: &Library, item: ItemId) -> Vec<String> {
    let reader = library.reader().expect("the library can be read");
    let usages = reader.usages(item).expect("the usages can be read");
    usages
        .into_iter()
        .map(|usage| format!("{}: {}", usage.app, usage.document))
        .collect()
}

#[test]
fn the_documents_of_an_app_come_once_each_and_in_order() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    let drawing = add_text(&mut library, "b.txt", "two");
    let mut other = open_as(inside.path(), Author::screen("other"));
    assert_eq!(documents(&library, "test"), NONE);
    library.set_usages("Trip.md", &[photo, drawing]).unwrap();
    library.set_usages("Diary.md", &[photo]).unwrap();
    library.set_usages("Empty.md", &[]).unwrap();
    other.set_usages("Poster", &[drawing]).unwrap();
    assert_eq!(documents(&library, "test"), ["Diary.md", "Trip.md"]);
    assert_eq!(documents(&library, "other"), ["Poster"]);
    assert_eq!(documents(&library, "nobody"), NONE);
    library.set_usages("Trip.md", &[]).unwrap();
    assert_eq!(documents(&library, "test"), ["Diary.md"]);
}

#[test]
fn a_renamed_document_takes_its_items_along_and_touches_no_other() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    let drawing = add_text(&mut library, "b.txt", "two");
    let poster = add_text(&mut library, "c.txt", "three");
    let mut other = open_as(inside.path(), Author::screen("other"));
    other.set_usages("Trip.md", &[photo, poster]).unwrap();
    library.set_usages("Trip.md", &[photo, drawing]).unwrap();
    library.set_usages("Diary.md", &[photo]).unwrap();
    library.rename_document("Trip.md", "Coast.md").unwrap();
    assert_eq!(
        used_in(&library, photo),
        ["other: Trip.md", "test: Coast.md", "test: Diary.md"]
    );
    assert_eq!(used_in(&library, drawing), ["test: Coast.md"]);
    assert_eq!(used_in(&library, poster), ["other: Trip.md"]);
}

#[test]
fn a_name_that_was_taken_keeps_the_items_of_both() {
    let inside = folder();
    let mut library = open(inside.path());
    let both = add_text(&mut library, "a.txt", "one");
    let old = add_text(&mut library, "b.txt", "two");
    let new = add_text(&mut library, "c.txt", "three");
    library.set_usages("Trip.md", &[both, old]).unwrap();
    library.set_usages("Coast.md", &[both, new]).unwrap();
    library.rename_document("Trip.md", "Coast.md").unwrap();
    for item in [both, old, new] {
        assert_eq!(used_in(&library, item), ["test: Coast.md"]);
    }
}

#[test]
fn the_same_name_or_a_document_without_items_changes_nothing() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    library.set_usages("Trip.md", &[photo]).unwrap();
    library.rename_document("Trip.md", "Trip.md").unwrap();
    library.rename_document("Unknown.md", "Diary.md").unwrap();
    assert_eq!(documents(&library, "test"), ["Trip.md"]);
}

#[test]
fn a_dry_run_does_not_rename_the_document() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    library.set_usages("Trip.md", &[photo]).unwrap();
    let mut dry_run = open(inside.path()).with_effect(Effect::DryRun);
    dry_run.rename_document("Trip.md", "Coast.md").unwrap();
    assert_eq!(documents(&library, "test"), ["Trip.md"]);
}

#[test]
fn a_rename_that_fails_halfway_leaves_the_document_as_it_was() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    library.set_usages("Trip.md", &[photo]).unwrap();
    Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER halfway BEFORE DELETE ON usage
             BEGIN SELECT raise(ABORT, 'the second half fails'); END",
        )
        .unwrap();
    library.rename_document("Trip.md", "Coast.md").unwrap_err();
    assert_eq!(used_in(&library, photo), ["test: Trip.md"]);
}

#[test]
fn the_trash_spares_what_a_renamed_document_uses() {
    let inside = folder();
    let mut library = open(inside.path());
    let photo = add_text(&mut library, "a.txt", "one");
    library.set_usages("Trip.md", &[photo]).unwrap();
    library.rename_document("Trip.md", "Coast.md").unwrap();
    library.move_to_trash(&[photo]).unwrap();
    let cleanup = library.empty_trash(Duration::ZERO).unwrap();
    assert_eq!((cleanup.items, cleanup.in_use), (0, 1));
    library.set_usages("Coast.md", &[]).unwrap();
    assert_eq!(library.empty_trash(Duration::ZERO).unwrap().items, 1);
}

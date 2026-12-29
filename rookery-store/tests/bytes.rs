mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use common::{files, folder, image, open, text};
use rookery_store::{
    Added, CheckDepth, Condition, Effect, Error, FileKind, ItemDetails, ItemId, Library, Query,
    check,
};

fn total(library: &Library) -> usize {
    let reader = library.reader().expect("the library can be read");
    reader.total().expect("the items can be counted")
}

fn details(library: &Library, item: ItemId) -> ItemDetails {
    let reader = library.reader().expect("the library can be read");
    reader.details(item).expect("the item exists")
}

fn originals(root: &Path) -> usize {
    files(&root.join("originals")).len()
}

fn is_healthy(root: &Path) -> bool {
    check(root, CheckDepth::Full, &|_, _| {})
        .expect("the library can be checked")
        .is_ok()
}

#[test]
fn an_item_from_bytes_is_the_one_a_file_would_make() {
    let (outside, inside, other) = (folder(), folder(), folder());
    let photo = image(outside.path(), "Blue Jay.PNG", [30, 60, 220]);
    let content = fs::read(&photo).unwrap();
    let (mut from_bytes, mut from_file) = (open(inside.path()), open(other.path()));
    let pasted = from_bytes.add_bytes("Blue Jay.PNG", &content).unwrap();
    let added = from_file.add(&photo).unwrap();
    assert!(matches!(pasted, Added::New(_)));
    let (pasted, added) = (
        details(&from_bytes, pasted.item()),
        details(&from_file, added.item()),
    );
    assert_eq!(fs::read(&pasted.original).unwrap(), content);
    assert_eq!(
        pasted.original.strip_prefix(inside.path()).unwrap(),
        added.original.strip_prefix(other.path()).unwrap()
    );
    assert_eq!(
        pasted.original.metadata().unwrap().permissions(),
        added.original.metadata().unwrap().permissions()
    );
    let same = ItemDetails {
        id: added.id,
        added_at: added.added_at,
        original: added.original.clone(),
        ..pasted
    };
    assert_eq!(same, added);
    assert_eq!(
        (added.kind, added.condition),
        (FileKind::Image, Condition::Intact)
    );
    let thumbnails = [&from_bytes, &from_file].map(|library| {
        let reader = library.reader().unwrap();
        let entry = reader.find(&Query::default()).unwrap()[0];
        reader.thumbnail(entry.sequence).unwrap().unwrap()
    });
    assert_eq!(thumbnails[0], thumbnails[1]);
    assert!(is_healthy(inside.path()));
}

#[test]
fn the_same_content_is_kept_once_whichever_way_it_comes() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let file = text(outside.path(), "a.txt", "one");
    library.add(&file).unwrap();
    assert!(matches!(
        library.add_bytes("b.md", b"one").unwrap(),
        Added::Duplicate(_)
    ));
    library.add_bytes("c.txt", b"two").unwrap();
    let again = text(outside.path(), "d.txt", "two");
    assert!(matches!(library.add(&again).unwrap(), Added::Duplicate(_)));
    assert_eq!((total(&library), originals(inside.path())), (4, 2));
}

#[test]
fn undo_takes_out_what_came_from_bytes_and_redo_brings_it_back() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = library.add_bytes("a.txt", b"one").unwrap().item();
    library.undo().unwrap();
    assert_eq!(total(&library), 0);
    library.redo().unwrap();
    assert_eq!(total(&library), 1);
    let original = library.original_path(item).unwrap();
    assert_eq!(fs::read(original).unwrap(), b"one");
}

#[test]
fn a_dry_run_from_bytes_answers_the_same_and_writes_nothing() {
    let inside = folder();
    let mut library = open(inside.path());
    library.add_bytes("a.txt", b"one").unwrap();
    let mut dry_run = open(inside.path()).with_effect(Effect::DryRun);
    assert!(matches!(
        dry_run.add_bytes("b.txt", b"one").unwrap(),
        Added::Duplicate(_)
    ));
    assert!(matches!(
        dry_run.add_bytes("c.txt", b"two").unwrap(),
        Added::New(_)
    ));
    assert_eq!((total(&library), originals(inside.path())), (1, 1));
}

#[test]
fn bytes_that_cannot_be_written_leave_no_trace() {
    let inside = folder();
    let mut library = open(inside.path());
    library.add_bytes("a.txt", b"one").unwrap();
    let incoming = inside.path().join("originals/.incoming");
    fs::set_permissions(&incoming, Permissions::from_mode(0o555)).unwrap();
    let error = library.add_bytes("b.txt", b"two").unwrap_err();
    fs::set_permissions(&incoming, Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(error, Error::File { .. }), "{error}");
    assert_eq!((total(&library), originals(inside.path())), (1, 1));
    assert!(is_healthy(inside.path()));
}

#[test]
fn bytes_need_a_name_and_it_is_tidied_as_in_a_rename() {
    let inside = folder();
    let mut library = open(inside.path());
    for name in ["", "  "] {
        assert!(matches!(
            library.add_bytes(name, b"one"),
            Err(Error::EmptyName)
        ));
        assert!(matches!(
            Library::prepare_bytes(inside.path(), name, b"one"),
            Err(Error::EmptyName)
        ));
    }
    assert_eq!((total(&library), originals(inside.path())), (0, 0));
    let item = library.add_bytes(" my  notes.TXT ", b"one").unwrap().item();
    let details = details(&library, item);
    assert_eq!(
        (details.name.as_str(), details.format.as_str()),
        ("my notes.TXT", "txt")
    );
}

#[test]
fn a_name_with_a_path_does_not_leave_the_library() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = library
        .add_bytes("../../outside.txt", b"one")
        .unwrap()
        .item();
    let original = library.original_path(item).unwrap();
    assert!(original.starts_with(inside.path().join("originals")));
    assert!(original.is_file());
    assert!(is_healthy(inside.path()));
}

#[test]
fn the_same_bytes_put_a_missing_or_altered_original_back() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = library.add_bytes("a.txt", b"one").unwrap().item();
    let original = library.original_path(item).unwrap();
    fs::remove_file(&original).unwrap();
    library.add_bytes("b.txt", b"one").unwrap();
    assert_eq!(fs::read(&original).unwrap(), b"one");
    fs::remove_file(&original).unwrap();
    fs::write(&original, b"changed").unwrap();
    library.add_bytes("c.txt", b"one").unwrap();
    assert_eq!(fs::read(&original).unwrap(), b"one");
}

#[test]
fn prepared_bytes_are_added_together_and_replace_a_content() {
    let inside = folder();
    let mut library = open(inside.path());
    let prepared = [("a.txt", "one"), ("b.txt", "two")].map(|(name, content)| {
        Library::prepare_bytes(inside.path(), name, content.as_bytes()).unwrap()
    });
    let added = library.add_prepared(&prepared).unwrap();
    assert_eq!(total(&library), 2);
    let edited = Library::prepare_bytes(inside.path(), "a.txt", b"one, edited").unwrap();
    library.replace_content(added[0].item(), &edited).unwrap();
    let original = library.original_path(added[0].item()).unwrap();
    assert_eq!(fs::read(original).unwrap(), b"one, edited");
    library.undo().unwrap();
    let original = library.original_path(added[0].item()).unwrap();
    assert_eq!(fs::read(original).unwrap(), b"one");
}

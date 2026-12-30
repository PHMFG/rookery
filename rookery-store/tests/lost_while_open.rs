mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{add_text, files, folder, open, text};
use rookery_store::{
    Author, CheckDepth, Error, ItemId, Library, Problem, Query, Rating, Reader, Spot,
    ThumbnailScope, check,
};
use rusqlite::Connection;
use tempfile::TempDir;

type Step = fn(&mut Library);
type Write = fn(&mut Library, ItemId, &Path) -> Result<(), Error>;

const WRITES: [(&str, Write); 13] = [
    ("add", |library, _, new| library.add(new).map(drop)),
    ("move_to_trash", |library, item, _| {
        library.move_to_trash(&[item])
    }),
    ("rename", |library, item, _| library.rename(item, "new")),
    ("set_rating", |library, item, _| {
        library.set_rating(&[item], Rating::MAX)
    }),
    ("add_tags", |library, item, _| {
        library.add_tags(&[item], &["beach"])
    }),
    ("create_folder", |library, _, _| {
        library.create_folder("Trip", None).map(drop)
    }),
    ("save_query", |library, _, _| {
        library.save_query("Beach", &Query::default()).map(drop)
    }),
    ("create_annotation", |library, item, _| {
        let middle = Spot::new(0.5, 0.5).expect("it is inside the image");
        library.create_annotation(item, middle, "here").map(drop)
    }),
    ("undo", |library, _, _| library.undo().map(drop)),
    ("set_data", |library, _, _| {
        library.set_data("key", b"value")
    }),
    ("empty_trash", |library, _, _| {
        library.empty_trash(Duration::ZERO).map(drop)
    }),
    ("rebuild_text_index", |library, _, _| {
        library.rebuild_text_index().map(drop)
    }),
    ("rebuild_thumbnails", |library, _, _| {
        library
            .rebuild_thumbnails(ThumbnailScope::All, &|_, _| {})
            .map(drop)
    }),
];

struct Opened {
    inside: TempDir,
    library: Library,
    item: ItemId,
}

fn opened() -> Opened {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    library.set_note(item, "before").expect("it is in place");
    Opened {
        inside,
        library,
        item,
    }
}

fn delete_database(root: &Path) {
    for name in ["rookery.db", "rookery.db-shm", "rookery.db-wal"] {
        fs::remove_file(root.join(name)).expect("the library is open");
    }
}

fn delete_journal(root: &Path) {
    fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
}

fn replace_database(root: &Path) {
    let other = folder();
    drop(open(other.path()));
    fs::rename(other.path().join("rookery.db"), root.join("rookery.db"))
        .expect("both are in the temporary folder");
}

fn wrong_replies(lose: fn(&Path), is_expected: fn(&Error) -> bool) -> Vec<String> {
    WRITES
        .iter()
        .filter_map(|(name, write)| {
            let mut opened = opened();
            let outside = folder();
            let new = text(outside.path(), "new.txt", "two");
            lose(opened.inside.path());
            let reply = write(&mut opened.library, opened.item, &new);
            let expected = reply.as_ref().is_err_and(is_expected);
            (!expected).then(|| format!("{name}: {reply:?}"))
        })
        .collect()
}

#[test]
fn no_write_is_reported_as_saved_after_the_database_is_deleted() {
    let wrong = wrong_replies(delete_database, |error| {
        matches!(error, Error::LostDatabase { .. })
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn no_write_is_reported_as_saved_after_the_journal_is_deleted() {
    let wrong = wrong_replies(delete_journal, |error| {
        matches!(error, Error::LostJournal { .. })
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn no_write_is_reported_as_saved_after_the_database_is_replaced() {
    let wrong = wrong_replies(replace_database, |error| {
        matches!(error, Error::ReplacedDatabase { .. })
    });
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn no_write_is_reported_as_saved_after_the_whole_folder_is_moved() {
    let wrong = wrong_replies(
        |root| fs::rename(root, root.with_extension("moved")).expect("it is a temporary folder"),
        |error| matches!(error, Error::LibraryNotFound { .. }),
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_file_added_after_the_database_is_deleted_leaves_no_copy_behind() {
    let mut opened = opened();
    let root = opened.inside.path();
    let new = text(root, "new.txt", "two");
    delete_database(root);
    let before = files(root);
    assert!(opened.library.add(&new).is_err());
    assert!(matches!(
        Library::prepare(root, &new),
        Err(Error::LostDatabase { .. })
    ));
    assert_eq!(files(root), before);
}

#[test]
fn a_file_added_after_the_database_is_replaced_leaves_no_copy_behind() {
    let mut opened = opened();
    let root = opened.inside.path().to_path_buf();
    let new = text(&root, "new.txt", "two");
    replace_database(&root);
    let before = files(&root);
    assert!(opened.library.add(&new).is_err());
    let prepared = Library::prepare(&root, &new);
    assert!(
        matches!(prepared, Err(Error::ReplacedDatabase { .. })),
        "{prepared:?}"
    );
    assert_eq!(files(&root), before);
}

#[test]
fn a_database_put_in_place_of_the_open_one_is_not_changed() {
    let mut opened = opened();
    let root = opened.inside.path().to_path_buf();
    replace_database(&root);
    let before = fs::read(root.join("rookery.db")).expect("it was just put there");
    assert!(opened.library.rename(opened.item, "new").is_err());
    assert_eq!(
        fs::read(root.join("rookery.db")).expect("it is still there"),
        before
    );
}

#[test]
fn originals_stay_when_the_trash_is_emptied_with_another_database_in_place() {
    let mut opened = opened();
    let original = opened
        .library
        .original_path(opened.item)
        .expect("it exists");
    opened
        .library
        .move_to_trash(&[opened.item])
        .expect("it is in place");
    replace_database(opened.inside.path());
    assert!(opened.library.empty_trash(Duration::ZERO).is_err());
    assert!(original.is_file());
}

#[test]
fn a_library_in_place_keeps_writing_while_others_open_and_close_it() {
    let mut opened = opened();
    for number in 0..5 {
        drop(open(opened.inside.path()));
        drop(Reader::open(opened.inside.path()).expect("it is in place"));
        opened
            .library
            .rename(opened.item, &number.to_string())
            .expect("the database is the same one");
    }
}

#[test]
fn a_checkpoint_or_another_program_closing_the_library_is_not_a_false_alarm() {
    let mut opened = opened();
    let root = opened.inside.path().to_path_buf();
    let large = vec![7; 9_000_000];
    for round in 0..3 {
        for mode in ["PASSIVE", "FULL", "RESTART", "TRUNCATE"] {
            let other = Connection::open(root.join("rookery.db")).expect("it is in place");
            other
                .query_row(&format!("PRAGMA wal_checkpoint({mode})"), [], |_| Ok(()))
                .expect("nobody is writing");
            drop(other);
            let name = format!("{mode} {round}");
            let reply = opened.library.rename(opened.item, &name);
            assert!(reply.is_ok(), "{name}: {reply:?}");
        }
        let reply = opened.library.set_data("larger than the journal", &large);
        assert!(reply.is_ok(), "{round}: {reply:?}");
        drop(open(&root));
        drop(Reader::open(&root).expect("it is in place"));
        let reply = opened.library.rename(opened.item, "after the others");
        assert!(reply.is_ok(), "{round}: {reply:?}");
    }
}

fn fill(library: &mut Library, prefix: &str, count: usize) {
    let outside = folder();
    for number in 0..count {
        let name = format!("{prefix}{number}.txt");
        let item = library
            .add(&text(outside.path(), &name, &name))
            .expect("it is in place")
            .item();
        library
            .set_note(item, &prefix.repeat(300))
            .expect("it is in place");
    }
}

fn put_a_healthy_database_in_place(root: &Path, items: usize) {
    let other = folder();
    let mut library = open(other.path());
    fill(&mut library, "new", items);
    drop(library);
    fs::rename(other.path().join("rookery.db"), root.join("rookery.db"))
        .expect("both are in the temporary folder");
}

fn list_backups(root: &Path) -> Vec<String> {
    files(&root.join("backups"))
        .iter()
        .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

#[test]
fn a_database_put_in_place_of_the_open_one_stays_healthy_whatever_comes_next() {
    let next_steps: [(&str, Step); 5] = [
        ("nothing", |_| {}),
        ("write", |library| {
            assert!(library.create_folder("Trip", None).is_err());
        }),
        ("read from the library", |library| {
            assert!(library.reader().is_err());
        }),
        ("read from the folder", |library| {
            let reply = Reader::open(library.folder());
            assert!(matches!(reply, Err(Error::ReplacedDatabase { .. })));
        }),
        ("open again before closing", |library| {
            let reply = Library::open(library.folder(), Author::screen("test"));
            assert!(matches!(reply, Err(Error::ReplacedDatabase { .. })));
        }),
    ];
    for (name, next) in next_steps {
        let inside = folder();
        let root = inside.path();
        let mut library = open(root);
        fill(&mut library, "old", 80);
        put_a_healthy_database_in_place(root, 60);
        next(&mut library);
        drop(library);
        let reopened = open(root).reader().expect("the new database is healthy");
        assert_eq!(reopened.total().expect("it reads"), 60, "{name}");
        drop(reopened);
        let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert_eq!(report.items, 60, "{name}");
        assert!(
            !report.problems.contains(&Problem::DamagedDatabase),
            "{name}: {:?}",
            report.problems.first()
        );
        let kept = list_backups(root);
        assert!(
            kept.iter().any(|name| name.starts_with("replaced-")),
            "{name}: {kept:?}"
        );
    }
}

#[test]
fn a_database_put_in_place_stays_healthy_after_another_program_empties_the_journal() {
    let writes: [(&str, Step); 2] = [
        ("one write", |library| {
            fill(library, "newest", 1);
        }),
        ("many writes", |library| {
            fill(library, "newest", 60);
        }),
    ];
    for (name, write) in writes {
        let inside = folder();
        let root = inside.path();
        let mut library = open(root);
        fill(&mut library, "old", 80);
        empty_journal(root);
        write(&mut library);
        put_a_healthy_database_in_place(root, 40);
        let new = text(root, "new.txt", "two");
        let prepared = Library::prepare(root, &new);
        assert!(
            matches!(prepared, Err(Error::ReplacedDatabase { .. })),
            "{name}: {prepared:?}"
        );
        drop(library);
        drop(open(root));
        let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert_eq!(report.items, 40, "{name}: {:?}", report.problems.first());
        assert!(
            !report.problems.contains(&Problem::DamagedDatabase),
            "{name}"
        );
    }
}

fn empty_journal(root: &Path) {
    let other = Connection::open(root.join("rookery.db")).expect("it is in place");
    other
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .expect("nobody is writing");
}

#[test]
fn a_journal_deleted_and_created_again_by_a_reader_is_still_noticed() {
    let readers: [(&str, Step); 2] = [
        ("of the library", |library| drop(library.reader())),
        ("of the folder", |library| {
            drop(Reader::open(library.folder()))
        }),
    ];
    for (name, read) in readers {
        for opened_before_today in [false, true] {
            let mut opened = opened();
            if opened_before_today {
                let root = opened.inside.path().to_path_buf();
                drop(opened.library);
                opened.library = open(&root);
            }
            delete_journal(opened.inside.path());
            read(&mut opened.library);
            let reply = opened.library.rename(opened.item, "new");
            assert!(
                matches!(reply, Err(Error::LostJournal { .. })),
                "{name}: {reply:?}"
            );
        }
    }
}

#[test]
fn a_copy_of_the_folder_made_with_the_library_open_keeps_the_newest_changes() {
    let mut opened = opened();
    opened
        .library
        .rename(opened.item, "newest")
        .expect("it is in place");
    let copy = folder();
    for path in files(opened.inside.path()) {
        let inside = path
            .strip_prefix(opened.inside.path())
            .expect("it is inside the folder");
        let destination = copy.path().join(inside);
        fs::create_dir_all(destination.parent().expect("it has a folder"))
            .expect("the temporary folder accepts writes");
        fs::copy(&path, destination).expect("the temporary folder accepts writes");
    }
    let details = Reader::open(copy.path())
        .and_then(|reader| reader.details(opened.item))
        .expect("the copy opens");
    assert_eq!(details.name, "newest");
    let kept = list_backups(copy.path());
    assert!(
        kept.len() == 1 && kept[0].starts_with("damaged-") && kept[0].ends_with(".db"),
        "{kept:?}"
    );
}

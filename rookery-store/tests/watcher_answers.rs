mod common;

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use common::{folder, open};
use rookery_store::{Author, Error, Library, Reader, Watcher};
use rusqlite::Connection;

const CHILD_FOLDER: &str = "ROOKERY_CHILD_THAT_VISITS";
const LONG: Duration = Duration::from_secs(8);
const SOON: Duration = Duration::from_secs(5);
const VISITORS: usize = 3;
const VISITS: usize = 40;

type Lose = fn(&Path);
type IsExpected = fn(&Error) -> bool;

const LOSSES: [(&str, Lose, IsExpected); 6] = [
    ("another database in its place", replace, |error| {
        matches!(error, Error::ReplacedDatabase { .. })
    }),
    (
        "another database, and the journal deleted",
        |root| {
            delete(root, &["rookery.db-wal", "rookery.db-shm"]);
            replace(root);
        },
        |error| matches!(error, Error::ReplacedDatabase { .. }),
    ),
    (
        "the database deleted",
        |root| delete(root, &["rookery.db"]),
        |error| matches!(error, Error::LostDatabase { .. }),
    ),
    (
        "the database, the journal and the index deleted",
        |root| delete(root, &["rookery.db", "rookery.db-wal", "rookery.db-shm"]),
        |error| matches!(error, Error::LostDatabase { .. }),
    ),
    (
        "the journal deleted",
        |root| delete(root, &["rookery.db-wal"]),
        |error| matches!(error, Error::LostJournal { .. }),
    ),
    (
        "the folder moved",
        |root| fs::rename(root, root.with_extension("moved")).expect("it is a temporary folder"),
        |error| matches!(error, Error::LibraryNotFound { .. }),
    ),
];

fn delete(root: &Path, names: &[&str]) {
    for name in names {
        fs::remove_file(root.join(name)).expect("the library is open");
    }
}

fn replace(root: &Path) {
    let other = folder();
    drop(open(other.path()));
    fs::rename(other.path().join("rookery.db"), root.join("rookery.db"))
        .expect("both are in the temporary folder");
}

fn watcher(root: &Path) -> Watcher {
    Reader::open(root)
        .and_then(|reader| reader.watcher())
        .expect("the library is in place")
}

#[test]
fn a_waiting_watcher_says_what_happened_to_the_library_without_anyone_writing() {
    let wrong: Vec<_> = LOSSES
        .into_iter()
        .filter_map(|(name, lose, is_expected)| {
            let inside = folder();
            let root = inside.path().join("library");
            fs::create_dir(&root).expect("it is a temporary folder");
            drop(open(&root));
            let mut watcher = watcher(&root);
            lose(&root);
            let start = Instant::now();
            let replies = [watcher.wait(LONG), watcher.wait(LONG)];
            let is_right = replies
                .iter()
                .all(|reply| reply.as_ref().is_err_and(is_expected));
            (!is_right || start.elapsed() > SOON).then(|| format!("{name}: {replies:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn child_that_opens_writes_and_closes() {
    let Some(root) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let root = Path::new(&root);
    for number in 0..VISITS {
        let name = format!("{} {number}", std::process::id());
        Library::open(root, Author::screen("visitor"))
            .and_then(|mut library| library.create_folder(&name, None))
            .expect("the library is in place");
        Connection::open(root.join("rookery.db"))
            .and_then(|other| other.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())))
            .expect("the database is in place");
    }
}

fn visitor(root: &Path) -> Child {
    Command::new(env::current_exe().expect("the test is running"))
        .args(["child_that_opens_writes_and_closes", "--exact"])
        .env(CHILD_FOLDER, root)
        .spawn()
        .expect("the test runs itself")
}

#[test]
fn other_programs_opening_writing_and_closing_are_not_a_false_alarm() {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let mut watcher = watcher(root);
    let mut visitors: Vec<_> = (0..VISITORS).map(|_| visitor(root)).collect();
    while visitors
        .iter_mut()
        .any(|visitor| visitor.try_wait().is_ok_and(|status| status.is_none()))
    {
        watcher
            .wait(Duration::from_millis(1))
            .expect("the library is in place");
    }
    for mut visitor in visitors {
        assert!(visitor.wait().expect("it ran").success());
    }
    let folders = Reader::open(root).and_then(|reader| reader.folders());
    assert_eq!(folders.expect("it reads").len(), VISITORS * VISITS);
}

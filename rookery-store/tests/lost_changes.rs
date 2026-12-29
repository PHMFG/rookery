mod common;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::{folder, open};
use rookery_store::{Author, Error, Library, Reader};

const CHILD_FOLDER: &str = "ROOKERY_CHILD_THAT_LOSES";
const CHILD_CASE: &str = "ROOKERY_CHILD_CASE";
const LONG: Duration = Duration::from_secs(60);
const WRITES: usize = 8;

const KEPT_LIBRARY: &str = "one library";
const LIBRARY_PER_WRITE: &str = "a library for each write";

const CASES: [(&str, &str); 6] = [
    (KEPT_LIBRARY, "nothing"),
    (KEPT_LIBRARY, "reader"),
    (KEPT_LIBRARY, "watcher"),
    (KEPT_LIBRARY, "reader and watcher"),
    (LIBRARY_PER_WRITE, "watcher"),
    (LIBRARY_PER_WRITE, "reader and watcher"),
];

fn reader(root: &Path) -> Reader {
    Reader::open(root).expect("the library is in place")
}

fn library(root: &Path) -> Result<Library, Error> {
    Library::open(root, Author::screen("test"))
}

#[test]
fn child_that_writes_loses_the_journal_and_does_not_close() {
    let (Some(root), Ok(case)) = (env::var_os(CHILD_FOLDER), env::var(CHILD_CASE)) else {
        return;
    };
    let root = Path::new(&root);
    let mut kept = case
        .starts_with(KEPT_LIBRARY)
        .then(|| library(root).expect("the library is in place"));
    let _held = case.contains("reader").then(|| reader(root));
    if case.contains("watcher") {
        let mut watcher = reader(root).watcher().expect("the library is in place");
        thread::spawn(move || while watcher.wait(LONG).is_ok() {});
    }
    let mut write = |name: &str| match &mut kept {
        Some(library) => library.create_folder(name, None),
        None => library(root)?.create_folder(name, None),
    };
    for number in 0..WRITES {
        write(&format!("before {number}")).expect("the library is in place");
    }
    fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
    match write("after") {
        Ok(_) => println!("\nsaved"),
        Err(Error::LostJournal { .. }) => println!("\nrefused"),
        Err(other) => println!("\nunexpected {other:?}"),
    }
    thread::sleep(LONG);
}

fn folders_lost_after_being_killed(case: &str) -> usize {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let mut child = Command::new(env::current_exe().expect("the test is running"))
        .args(["child_that_writes_loses_the_journal_and_does_not_close"])
        .args(["--exact", "--nocapture"])
        .env(CHILD_FOLDER, root)
        .env(CHILD_CASE, case)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the test runs itself");
    let output = BufReader::new(child.stdout.take().expect("it was asked for"));
    let answer = output
        .lines()
        .map_while(Result::ok)
        .find(|line| ["saved", "refused"].contains(&line.as_str()) || line.starts_with("unexp"));
    child.kill().expect("it is still running");
    child.wait().expect("it was killed");
    let is_alone = case.starts_with(LIBRARY_PER_WRITE) && !case.contains("reader");
    let expected = if is_alone { "saved" } else { "refused" };
    assert_eq!(answer.as_deref(), Some(expected), "{case}");
    let folders = reader(root).folders().expect("it reads").len();
    WRITES + usize::from(is_alone) - folders
}

#[test]
fn what_was_written_before_the_journal_was_deleted_stays_even_if_the_program_is_killed() {
    let missing: Vec<_> = CASES
        .into_iter()
        .filter_map(|(writer, held)| {
            let case = format!("{writer}, {held}");
            let lost = folders_lost_after_being_killed(&case);
            (lost > 0).then(|| format!("{case}: {lost} folders lost"))
        })
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn a_watcher_answers_that_the_journal_is_gone_without_anyone_writing() {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let mut watcher = reader(root).watcher().expect("the library is in place");
    fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
    let start = Instant::now();
    let reply = watcher.wait(LONG);
    assert!(matches!(reply, Err(Error::LostJournal { .. })), "{reply:?}");
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_waiting_watcher_stops_when_asked() {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let mut watcher = reader(root).watcher().expect("the library is in place");
    let stopper = watcher.stopper();
    let start = Instant::now();
    let reply = thread::scope(|scope| {
        let waiting = scope.spawn(|| watcher.wait(LONG));
        thread::sleep(Duration::from_millis(100));
        assert!(!stopper.is_stopped());
        stopper.stop();
        waiting.join().expect("it only waits")
    });
    assert!(matches!(reply, Ok(false)), "{reply:?}");
    assert!(stopper.is_stopped());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(matches!(watcher.wait(LONG), Ok(false)));
}

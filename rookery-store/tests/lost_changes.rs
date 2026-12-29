mod common;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::{folder, open};
use rookery_store::{Author, CheckDepth, Error, Library, Problem, Reader, check};
use rusqlite::Connection;

const CHILD_FOLDER: &str = "ROOKERY_CHILD_THAT_LOSES";
const CHILD_CASE: &str = "ROOKERY_CHILD_CASE";
const CHILD_READING: &str = "ROOKERY_CHILD_IN_A_LONG_READ";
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

#[test]
fn child_in_the_middle_of_a_long_read() {
    let Some(root) = env::var_os(CHILD_READING) else {
        return;
    };
    let other = Connection::open(Path::new(&root).join("rookery.db")).expect("it is in place");
    other
        .execute_batch("BEGIN; SELECT count(*) FROM folder")
        .expect("it reads");
    println!("\nreading");
    thread::sleep(LONG);
}

fn long_read(root: &Path) -> Child {
    let mut child = Command::new(env::current_exe().expect("the test is running"))
        .args(["child_in_the_middle_of_a_long_read", "--exact"])
        .arg("--nocapture")
        .env(CHILD_READING, root)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the test runs itself");
    let output = BufReader::new(child.stdout.take().expect("it was asked for"));
    let is_reading = output
        .lines()
        .map_while(Result::ok)
        .any(|line| line == "reading");
    assert!(is_reading);
    child
}

fn problem_after_a_loss_during_a_long_read(before: usize, during: usize) -> Option<String> {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let mut watcher = reader(root).watcher().expect("the library is in place");
    let write = |name: String| library(root)?.create_folder(&name, None);
    for number in 0..before {
        write(format!("before {number}")).expect("the library is in place");
    }
    let mut reading = long_read(root);
    for number in 0..during {
        write(format!("during {number}")).expect("the library is in place");
    }
    fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
    let reply = watcher.wait(LONG).and_then(|_| watcher.wait(LONG));
    assert!(matches!(reply, Err(Error::LostJournal { .. })), "{reply:?}");
    drop(watcher);
    reading.kill().expect("it is still running");
    reading.wait().expect("it was killed");
    let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
    if report.problems.contains(&Problem::DamagedDatabase) {
        return Some(format!("{before} and {during}: damaged"));
    }
    let folders = reader(root).folders().expect("it reads").len();
    (folders != before + during).then(|| format!("{before} and {during}: {folders} folders"))
}

#[test]
fn a_program_in_the_middle_of_a_read_does_not_leave_the_database_half_saved() {
    let problems: Vec<_> = [
        (8, 1),
        (30, 5),
        (60, 2),
        (90, 3),
        (120, 1),
        (125, 5),
        (140, 20),
    ]
    .into_iter()
    .filter_map(|(before, during)| problem_after_a_loss_during_a_long_read(before, during))
    .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

fn library_with_its_journal_put_back(root: &Path) {
    drop(open(root));
    let mut watcher = reader(root).watcher().expect("the library is in place");
    for number in 0..WRITES {
        library(root)
            .and_then(|mut library| library.create_folder(&number.to_string(), None))
            .expect("the library is in place");
    }
    let database = root.join("rookery.db");
    let before = fs::read(&database).expect("it is in place");
    fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
    let reply = watcher.wait(LONG).and_then(|_| watcher.wait(LONG));
    assert!(matches!(reply, Err(Error::LostJournal { .. })), "{reply:?}");
    drop(watcher);
    assert!(fs::read(&database).expect("it is in place") == before);
}

#[test]
fn saving_the_changes_does_not_write_over_the_database() {
    let inside = folder();
    library_with_its_journal_put_back(inside.path());
    let folders = reader(inside.path()).folders().expect("it reads");
    assert_eq!(folders.len(), WRITES);
}

#[test]
fn the_saved_changes_do_not_go_into_a_database_put_in_place_later() {
    let (inside, other) = (folder(), folder());
    let root = inside.path();
    library_with_its_journal_put_back(root);
    drop(open(other.path()));
    fs::rename(other.path().join("rookery.db"), root.join("rookery.db"))
        .expect("both are in the temporary folder");
    assert!(reader(root).folders().expect("it reads").is_empty());
    let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
    assert!(!report.problems.contains(&Problem::DamagedDatabase));
}

#[test]
fn a_library_copied_after_a_loss_has_every_change_too() {
    for copier in ["ditto", "cp -Rp"] {
        let (inside, other) = (folder(), folder());
        let root = inside.path();
        library_with_its_journal_put_back(root);
        let copy = other.path().join("copy");
        let mut words = copier.split(' ');
        let copied = Command::new(words.next().unwrap())
            .args(words)
            .args([root, &copy])
            .status()
            .unwrap();
        assert!(copied.success());
        for place in [&copy, root] {
            let folders = reader(place).folders().unwrap().len();
            assert_eq!(folders, WRITES, "{copier}: {}", place.display());
        }
    }
}

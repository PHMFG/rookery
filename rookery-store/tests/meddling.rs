mod common;

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use common::{folder, open};
use rookery_store::{Author, CheckDepth, Error, Library, Problem, Reader, check};
use rusqlite::Connection;

const CHILD_FOLDER: &str = "ROOKERY_CHILD_MEDDLED_WITH";
const MEDDLINGS: &str = "ROOKERY_MEDDLINGS";
const DEFAULT_MEDDLINGS: usize = 60;
const LIBRARIES: usize = 6;
const WRITES: usize = 400;
const WAIT_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meddling {
    EmptyJournal,
    DeleteJournal,
    DeleteJournalAndIndex,
    ReplaceDatabase,
    DeleteDatabase,
}

const ALL: [Meddling; 5] = [
    Meddling::EmptyJournal,
    Meddling::DeleteJournal,
    Meddling::DeleteJournalAndIndex,
    Meddling::ReplaceDatabase,
    Meddling::DeleteDatabase,
];

impl Meddling {
    fn run(self, library: &Path, spare: &Path) {
        match self {
            Self::EmptyJournal => {
                let _it_may_be_busy = Connection::open(library.join("rookery.db"))
                    .and_then(|other| other.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)"));
            }
            Self::DeleteJournal => delete(&library.join("rookery.db-wal")),
            Self::DeleteJournalAndIndex => {
                delete(&library.join("rookery.db-wal"));
                delete(&library.join("rookery.db-shm"));
            }
            Self::DeleteDatabase => {
                for name in ["rookery.db", "rookery.db-wal", "rookery.db-shm"] {
                    delete(&library.join(name));
                }
            }
            Self::ReplaceDatabase => {
                drop(open(spare));
                fs::rename(spare.join("rookery.db"), library.join("rookery.db"))
                    .expect("both are in the temporary folder");
            }
        }
    }
}

fn delete(path: &Path) {
    let is_gone = |cause: &std::io::Error| cause.kind() == ErrorKind::NotFound;
    let deleted = fs::remove_file(path);
    assert!(deleted.is_ok() || deleted.is_err_and(|cause| is_gone(&cause)));
}

fn is_expected(error: &Error) -> bool {
    matches!(
        error,
        Error::LostJournal { .. }
            | Error::LostDatabase { .. }
            | Error::ReplacedDatabase { .. }
            | Error::LibraryNotFound { .. }
    )
}

#[test]
fn child_that_reads_watches_and_writes() {
    let Some(root) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let root = Path::new(&root);
    let reader = Reader::open(root).expect("nobody else is in the library");
    let mut watcher = reader.watcher().expect("nobody else is in the library");
    thread::spawn(move || while watcher.wait(WAIT_LIMIT).is_ok() {});
    for number in 0..WRITES {
        let name = format!("{} {number}", std::process::id());
        let written = Library::open(root, Author::screen("child"))
            .and_then(|mut library| library.create_folder(&name, None));
        match written {
            Ok(_) => println!("\nsaved {name}"),
            Err(error) if is_expected(&error) => break,
            Err(error) => {
                println!("\nunexpected {error:?}");
                break;
            }
        }
        if let Err(error) = reader.folders() {
            println!("\nunexpected {error:?}");
            break;
        }
    }
    std::process::exit(0);
}

fn run_child(library: &Path, meddle: impl FnOnce(), after: Duration) -> Vec<String> {
    let mut child = Command::new(env::current_exe().expect("the test is running"))
        .args(["--exact", "child_that_reads_watches_and_writes"])
        .arg("--nocapture")
        .env(CHILD_FOLDER, library)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the test runs itself");
    let output = BufReader::new(child.stdout.take().expect("it was asked for"));
    let (count, reports) = channel();
    let read = thread::spawn(move || {
        output
            .lines()
            .map_while(Result::ok)
            .try_for_each(|line| count.send(line))
    });
    let mut lines = Vec::new();
    while !lines
        .last()
        .is_some_and(|line: &String| line.starts_with("saved") || line.starts_with("unexpected"))
    {
        let line = reports.recv_timeout(WAIT_LIMIT);
        lines.push(line.expect("the library opens after each round"));
    }
    thread::sleep(after);
    meddle();
    lines.extend(reports);
    read.join()
        .expect("it only reads")
        .expect("the test is listening");
    assert!(child.wait().expect("it runs").success(), "{lines:?}");
    lines
}

fn meddle_repeatedly(rounds: usize, seed: usize) -> usize {
    let root = folder();
    let library = root.path().join("library");
    drop(open(&library));
    let mut saved = HashSet::new();
    let mut total = 0;
    for round in 0..rounds {
        let meddling = ALL[(round * 7 + seed) % ALL.len()];
        let spare = root.path().join(format!("spare {round}"));
        let after = Duration::from_micros(((round * 7_919 + seed * 104_729) % 90_000) as u64);
        for line in run_child(&library, || meddling.run(&library, &spare), after) {
            assert!(!line.starts_with("unexpected"), "{meddling:?}: {line}");
            if let Some(name) = line.strip_prefix("saved ") {
                saved.insert(name.to_owned());
                total += 1;
            }
        }
        if meddling == Meddling::DeleteDatabase {
            let is_back = library.join("rookery.db").exists();
            assert!(!is_back, "another database was created after {after:?}");
            fs::remove_dir_all(&library).expect("it is a temporary folder");
            drop(open(&library));
            saved.clear();
            continue;
        }
        let report = check(&library, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert!(
            !report.problems.contains(&Problem::DamagedDatabase),
            "{meddling:?}"
        );
        let present: HashSet<String> = Reader::open(&library)
            .and_then(|reader| reader.folders())
            .expect("the library opens after each round")
            .into_iter()
            .map(|folder| folder.name)
            .collect();
        if meddling == Meddling::ReplaceDatabase {
            saved = present;
        } else {
            let lost: Vec<_> = saved.difference(&present).collect();
            assert!(lost.is_empty(), "{meddling:?} after {after:?}: {lost:?}");
        }
    }
    println!("{rounds} meddlings, {total} writes");
    total
}

#[test]
fn another_program_changing_the_files_neither_damages_nor_loses_what_was_saved() {
    let rounds = env::var(MEDDLINGS)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(DEFAULT_MEDDLINGS);
    thread::scope(|scope| {
        let tasks: Vec<_> = (0..LIBRARIES)
            .map(|number| scope.spawn(move || meddle_repeatedly(rounds / LIBRARIES, number)))
            .collect();
        let total: usize = tasks
            .into_iter()
            .map(|task| task.join().expect("no library was lost"))
            .sum();
        assert!(total >= rounds, "only {total} writes in {rounds} rounds");
    });
}

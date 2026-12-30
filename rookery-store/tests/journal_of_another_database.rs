mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{folder, open};
use rookery_store::{Author, CheckDepth, Effect, Problem, Reader, check, repair};
use rusqlite::{Connection, OpenFlags};

const OLD: usize = 60;
const NEW: usize = 300;

fn library_with(root: &Path, folders: usize) {
    let mut library = open(root);
    for number in 0..folders {
        library
            .create_folder(&format!("folder {number}"), None)
            .expect("the library is in place");
    }
}

fn open_with_a_journal(root: &Path) -> Reader {
    library_with(root, 0);
    fs::create_dir_all(root.join("originals")).expect("the folder accepts writes");
    let reader = Reader::open(root).expect("the library is in place");
    library_with(root, OLD);
    reader
}

fn with_a_journal_put_back(root: &Path) {
    let reader = open_with_a_journal(root);
    let journal = root.join("rookery.db-wal");
    fs::remove_file(&journal).expect("the library is open");
    drop(reader);
    if !journal.exists() {
        println!("the journal didn't come back");
        assert_eq!(folders(root), OLD);
    }
}

fn copy(root: &Path, command: &[&str]) -> PathBuf {
    let copy = root.with_extension("copy");
    let copied = Command::new(command[0])
        .args(&command[1..])
        .args([root, &copy])
        .status();
    assert!(copied.expect("macOS has it").success());
    copy
}

fn put_another_database_in_place(root: &Path) {
    let other = folder();
    library_with(other.path(), NEW);
    let new = root.join("new.db");
    fs::copy(other.path().join("rookery.db"), &new).expect("the folder accepts writes");
    fs::rename(new, root.join("rookery.db")).expect("the folder accepts writes");
}

fn folders(root: &Path) -> usize {
    let reader = Reader::open(root).expect("the library is in place");
    reader.folders().expect("it reads").len()
}

fn folders_in_backups(root: &Path) -> Vec<usize> {
    let backups = fs::read_dir(root.join("backups"));
    let databases = backups
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    databases
        .filter(|path| path.extension().is_some_and(|extension| extension == "db"))
        .filter_map(|path| {
            let database = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
            let count = |row: &rusqlite::Row<'_>| row.get(0);
            database
                .and_then(|database| database.query_row("SELECT count(*) FROM folder", [], count))
                .ok()
        })
        .collect()
}

const WAYS_TO_COPY: [&[&str]; 3] = [&["ditto"], &["cp", "-Rp"], &["cp", "-R"]];

#[test]
fn a_database_put_in_a_copy_before_it_is_opened_is_not_lost() {
    for put_back in [false, true] {
        for command in WAYS_TO_COPY {
            let place = folder();
            let root = place.path().join("library");
            let _open = if put_back {
                with_a_journal_put_back(&root);
                None
            } else {
                Some(open_with_a_journal(&root))
            };
            let copy = copy(&root, command);
            put_another_database_in_place(&copy);
            let kept = folders(&copy) == NEW || folders_in_backups(&copy).contains(&NEW);
            assert!(kept, "put back {put_back}, {command:?}");
        }
    }
}

#[test]
fn a_deleted_journal_loses_nothing_when_the_last_reader_closes() {
    for _ in 0..12 {
        let place = folder();
        let root = place.path().join("library");
        with_a_journal_put_back(&root);
        assert_eq!(folders(&root), OLD);
        let report = check(&root, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert!(report.problems.is_empty(), "{:?}", report.problems);
    }
}

#[test]
fn a_database_put_in_place_after_the_journal_became_a_new_file_is_not_lost() {
    let place = folder();
    let root = place.path().join("library");
    with_a_journal_put_back(&root);
    let journal = root.join("rookery.db-wal");
    fs::copy(&journal, root.join("journal")).expect("the folder accepts writes");
    fs::rename(root.join("journal"), &journal).expect("the folder accepts writes");
    put_another_database_in_place(&root);
    assert!(folders(&root) == NEW || folders_in_backups(&root).contains(&NEW));
}

#[test]
fn a_check_and_a_repair_do_not_lose_a_database_put_in_a_copy() {
    let place = folder();
    let root = place.path().join("library");
    let _open = open_with_a_journal(&root);
    let copy = copy(&root, &["cp", "-R"]);
    put_another_database_in_place(&copy);
    let report = check(&copy, CheckDepth::Full, &|_, _| {}).expect("it checks");
    assert!(!report.problems.contains(&Problem::DamagedDatabase));
    fs::write(copy.join("originals/loose.txt"), "loose").expect("the folder accepts writes");
    let author = Author::maintenance("test");
    repair(&copy, author, Effect::Apply, &|_, _| {}).expect("nobody else is in the library");
    assert!(folders(&copy) == NEW || folders_in_backups(&copy).contains(&NEW));
}

#[test]
fn a_library_that_was_only_copied_has_every_change_and_one_backup_at_most() {
    for command in WAYS_TO_COPY {
        let place = folder();
        let root = place.path().join("library");
        let _open = open_with_a_journal(&root);
        let copy = copy(&root, command);
        for _ in 0..3 {
            assert_eq!(folders(&copy), OLD, "{command:?}");
        }
        assert!(folders_in_backups(&copy).len() <= 1, "{command:?}");
        assert_eq!(folders(&root), OLD, "{command:?}");
        assert!(!root.join("backups").exists(), "{command:?}");
    }
}

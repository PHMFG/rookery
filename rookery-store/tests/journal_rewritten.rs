mod common;

use std::fs;
use std::path::Path;

use common::{folder, open};
use rookery_store::{CheckDepth, Reader, check};
use rusqlite::Connection;

const OLD: usize = 60;
const NEW: usize = 40;

fn library_with(root: &Path, folders: usize) {
    let mut library = open(root);
    for number in 0..folders {
        library
            .create_folder(&format!("folder {number}"), None)
            .expect("the library is in place");
    }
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

#[test]
fn a_database_put_in_place_stays_healthy_after_another_program_rewrites_the_journal() {
    for closes in [true, false] {
        let inside = folder();
        let root = inside.path();
        library_with(root, OLD);
        let library = open(root);
        let program = Connection::open(root.join("rookery.db")).expect("it is in place");
        program
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
            .expect("nobody is writing");
        program
            .execute_batch("CREATE TABLE other (a); INSERT INTO other VALUES (1);")
            .expect("nobody is writing");
        if closes {
            drop(program);
        } else {
            std::mem::forget(program);
        }
        put_another_database_in_place(root);
        drop(library);
        assert_eq!(folders(root), NEW, "closes {closes}");
        let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
        assert!(
            report.problems.is_empty(),
            "closes {closes}: {:?}",
            report.problems
        );
    }
}

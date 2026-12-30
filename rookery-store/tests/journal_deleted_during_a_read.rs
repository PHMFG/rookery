mod common;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use common::{folder, open};
use rookery_store::{Author, CheckDepth, Library, Problem, Reader, check};
use rusqlite::Connection;

const LIBRARIES: usize = 16;

fn program(part: &str, root: &Path, folders: usize) -> (Child, BufReader<ChildStdout>) {
    let mut child = Command::new(env::current_exe().expect("the test is running"))
        .args(["--exact", "one_program", "--nocapture"])
        .env("PART", part)
        .env("ROOT", root)
        .env("FOLDERS", folders.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the test runs itself");
    let mut output = BufReader::new(child.stdout.take().expect("it was asked for"));
    let is_ready = output
        .by_ref()
        .lines()
        .map_while(Result::ok)
        .any(|line| line == "ready");
    assert!(is_ready, "{part}");
    (child, output)
}

#[test]
fn one_program() {
    let (Ok(part), Some(root)) = (env::var("PART"), env::var_os("ROOT")) else {
        return;
    };
    let root = Path::new(&root);
    let folders: usize = env::var("FOLDERS").unwrap().parse().unwrap();
    let _reader = Reader::open(root).unwrap();
    let long_read = Connection::open(root.join("rookery.db")).unwrap();
    if part == "reading" {
        long_read
            .execute_batch("BEGIN; SELECT count(*) FROM folder")
            .unwrap();
    }
    for number in 0..folders {
        Library::open(root, Author::screen("app"))
            .unwrap()
            .create_folder(&format!("{part} {number}"), None)
            .unwrap();
    }
    println!("\nready");
    let _told_to_close = std::io::stdin().read_line(&mut String::new());
}

fn problems_when(end: fn(&mut Child)) -> Vec<String> {
    (0..LIBRARIES)
        .filter_map(|round| {
            let inside = folder();
            let root = inside.path();
            drop(open(root));
            let (before, during) = (40 + round * 30, 40 + round * 7);
            let programs = [
                program("writing", root, before),
                program("reading", root, 0),
                program("writing-more", root, during),
            ];
            fs::remove_file(root.join("rookery.db-wal")).expect("the library is open");
            for (mut program, _output) in programs {
                end(&mut program);
                program.wait().expect("it is a child of this one");
            }
            let folders = Reader::open(root).and_then(|reader| reader.folders());
            let report = check(root, CheckDepth::Full, &|_, _| {});
            let is_healthy =
                report.is_ok_and(|report| !report.problems.contains(&Problem::DamagedDatabase));
            let found = folders.map(|folders| folders.len());
            let is_whole = matches!(&found, Ok(count) if *count == before + during);
            (!is_whole || !is_healthy).then(|| format!("{before} and {during}: {found:?}"))
        })
        .collect()
}

#[test]
fn everything_is_there_if_every_program_ends_by_force_after_the_journal_is_deleted() {
    let problems = problems_when(|program| program.kill().expect("it is still running"));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn everything_is_there_if_every_program_closes_after_the_journal_is_deleted() {
    let problems = problems_when(|program| drop(program.stdin.take()));
    assert!(problems.is_empty(), "{problems:#?}");
}

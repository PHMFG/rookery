use std::env;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use rookery_files::{Error, Expected, History, read};

const PROGRAMS: usize = 6;
const EDITS: usize = 10;
const TIMES_ENDED: u64 = 40;

fn open(folder: &Path) -> History {
    History::open(folder, folder.join(".history")).expect("the history opens")
}

fn program(part: &str, folder: &Path, number: usize) -> Child {
    Command::new(env::current_exe().expect("the test knows where it is"))
        .args(["--exact", "one_program"])
        .env("PART", part)
        .env("FOLDER", folder)
        .env("NUMBER", number.to_string())
        .stdout(Stdio::null())
        .spawn()
        .expect("the program starts")
}

fn add_a_line(history: &mut History, folder: &Path, line: &str) {
    loop {
        let page = read(folder.join("page.md")).expect("the page is there");
        let text = [&page.bytes[..], line.as_bytes()].concat();
        let expected = Expected::Revision(page.revision);
        match history.write("page.md", &text, expected, line) {
            Err(Error::Changed { .. }) => {}
            answer => {
                answer.expect("the write is accepted");
                return;
            }
        }
    }
}

#[test]
fn one_program() {
    let (Ok(part), Some(folder)) = (env::var("PART"), env::var_os("FOLDER")) else {
        return;
    };
    let folder = Path::new(&folder);
    let number = env::var("NUMBER").unwrap();
    let mut history = open(folder);
    if part == "edits" {
        for turn in 0..EDITS {
            add_a_line(&mut history, folder, &format!("{number}.{turn}\n"));
        }
        return;
    }
    loop {
        add_a_line(&mut history, folder, "x");
        let trashed = history.move_to_trash("page.md", "program").unwrap();
        history.restore(trashed.id, "program").unwrap();
    }
}

#[test]
fn programs_that_write_together_are_all_in_the_history() {
    let folder = tempfile::tempdir().unwrap();
    let mut history = open(folder.path());
    history
        .write("page.md", b"", Expected::Absent, "start")
        .unwrap();
    let programs: Vec<_> = (0..PROGRAMS)
        .map(|number| program("edits", folder.path(), number))
        .collect();
    for mut child in programs {
        assert!(child.wait().unwrap().success());
    }
    let text = fs::read_to_string(folder.path().join("page.md")).unwrap();
    let authors: Vec<_> = history.versions("page.md").unwrap();
    let authors: String = authors
        .into_iter()
        .rev()
        .skip(1)
        .filter_map(|change| change.author)
        .collect();
    assert_eq!(text.lines().count(), PROGRAMS * EDITS);
    assert_eq!(authors, text);
}

#[test]
fn a_program_ended_by_force_loses_neither_the_file_nor_the_history() {
    let folder = tempfile::tempdir().unwrap();
    let mut history = open(folder.path());
    history
        .write("page.md", b"start", Expected::Absent, "start")
        .unwrap();
    let mut length = 0;
    for round in 0..TIMES_ENDED {
        let mut child = program("trash", folder.path(), 0);
        sleep(Duration::from_micros(15_000 + round * 1_730));
        child.kill().unwrap();
        child.wait().unwrap();
        for trashed in history.trash().unwrap() {
            history.restore(trashed.id, "test").unwrap();
        }
        history.notice("page.md").unwrap();
        let text = read(folder.path().join("page.md")).unwrap().bytes;
        assert!(text.starts_with(b"start") && text.len() >= length);
        length = text.len();
        let past = history.versions("page.md").unwrap();
        assert_eq!(past.last().unwrap().author.as_deref(), Some("start"));
    }
    assert!(length > "start".len());
}

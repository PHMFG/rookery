use std::env;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use rookery_files::{Contents, Error, Expected, read, write};

const PROGRAMS: usize = 10;
const EDITS: usize = 10;
const LONG: usize = 400_000;
const TIMES_ENDED: u64 = 40;
const TIMES_ENDED_BESIDE_AN_EDITOR: u64 = 80;

fn program(part: &str, path: &Path, number: usize) -> Child {
    Command::new(env::current_exe().expect("the test folder answers"))
        .args(["--exact", "one_program"])
        .env("PART", part)
        .env("FILE", path)
        .env("NUMBER", number.to_string())
        .stdout(Stdio::null())
        .spawn()
        .expect("the test folder answers")
}

fn edit(path: &Path, change: impl Fn(&str) -> String) {
    loop {
        let Contents { bytes, revision } = read(path).expect("the test folder answers");
        let text = change(std::str::from_utf8(&bytes).expect("the test folder answers"));
        match write(path, text.as_bytes(), Expected::Revision(revision)) {
            Err(Error::Changed { .. }) => {}
            answer => {
                answer.expect("the test folder answers");
                return;
            }
        }
    }
}

#[test]
fn one_program() {
    let (Ok(part), Some(path)) = (env::var("PART"), env::var_os("FILE")) else {
        return;
    };
    let path = Path::new(&path);
    let number: usize = env::var("NUMBER").unwrap().parse().unwrap();
    if part == "edits" {
        for turn in 0..EDITS {
            let place = format!("place {number}:");
            edit(path, |text| {
                text.replace(&place, &format!("{place} {turn}"))
            });
        }
        return;
    }
    if part == "one write" {
        let contents = read(path).unwrap();
        fs::write(path.with_extension("ready"), "").unwrap();
        while !path.with_extension("go").exists() {}
        let _answer = write(path, b"ours", Expected::Revision(contents.revision));
        sleep(Duration::from_secs(60));
    }
    loop {
        edit(path, |text| match text.starts_with('a') {
            true => "b".repeat(LONG),
            false => "a".repeat(LONG),
        });
    }
}

#[test]
fn a_hundred_edits_from_ten_programs_lose_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page.md");
    let places: String = (0..PROGRAMS).map(|n| format!("place {n}:\n")).collect();
    write(&path, places.as_bytes(), Expected::Absent).unwrap();
    let programs: Vec<_> = (0..PROGRAMS).map(|n| program("edits", &path, n)).collect();
    for mut child in programs {
        assert!(child.wait().unwrap().success());
    }
    let every_turn = " 9 8 7 6 5 4 3 2 1 0";
    let expected: String = (0..PROGRAMS)
        .map(|n| format!("place {n}:{every_turn}\n"))
        .collect();
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_program_ended_by_force_never_leaves_part_of_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page.md");
    write(&path, "a".repeat(LONG).as_bytes(), Expected::Absent).unwrap();
    for round in 0..TIMES_ENDED {
        let mut child = program("replaces", &path, 0);
        sleep(Duration::from_micros(20_000 + round * 1_370));
        child.kill().unwrap();
        child.wait().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.len(), LONG, "round {round}");
        assert!(text == "a".repeat(LONG) || text == "b".repeat(LONG));
    }
    edit(&path, |_| "end".to_owned());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn what_an_editor_saved_survives_a_program_ended_in_the_middle_of_a_write() {
    for round in 0..TIMES_ENDED_BESIDE_AN_EDITOR {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("page.md");
        let aside = path.with_extension("editor");
        fs::write(&path, "start").unwrap();
        fs::write(&aside, "the editor").unwrap();
        let mut child = program("one write", &path, 0);
        while !path.with_extension("ready").exists() {
            sleep(Duration::from_micros(200));
        }
        fs::write(path.with_extension("go"), "").unwrap();
        sleep(Duration::from_micros(round * 7 % 700));
        fs::rename(&aside, &path).unwrap();
        sleep(Duration::from_micros(500 + round * 97 % 5_000));
        child.kill().unwrap();
        child.wait().unwrap();
        let next = read(&path).unwrap();
        let _answer = write(&path, b"the next one", Expected::Revision(next.revision));
        let is_still_there = fs::read(&path).unwrap() == b"the editor";
        assert!(
            next.bytes == b"the editor" || is_still_there,
            "round {round}"
        );
    }
}

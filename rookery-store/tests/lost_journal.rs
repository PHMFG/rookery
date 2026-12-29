mod common;

use std::env;
use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::Duration;

use common::{folder, open, text};
use rookery_store::{Author, CheckDepth, Error, Library, Problem, Reader, check};
use rusqlite::Connection;

const JOURNAL: &str = "rookery.db-wal";
const INDEX: &str = "rookery.db-shm";
const NOTE: &str = "use.lock";
const CHILD_FOLDER: &str = "ROOKERY_CHILD_THAT_READS";
const AROUND_A_FULL_JOURNAL: [usize; 14] = [
    1, 60, 136, 139, 142, 145, 148, 151, 154, 200, 277, 280, 283, 289,
];

type Hold = fn(&Path) -> Held;
type Held = Box<dyn Send>;

const HOLDS: [(&str, Hold); 3] = [
    ("a reader", |root| Box::new(reader(root))),
    ("a watcher", |root| {
        Box::new(reader(root).watcher().expect("the library is in place"))
    }),
    ("a reader in another program", |root| {
        Box::new(OtherProgram::reading(root))
    }),
];

struct OtherProgram {
    child: Child,
    _output: BufReader<ChildStdout>,
}

impl OtherProgram {
    fn reading(root: &Path) -> Self {
        let mut child = Command::new(env::current_exe().expect("the test is running"))
            .args(["child_that_reads_until_told", "--exact", "--nocapture"])
            .env(CHILD_FOLDER, root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the test runs itself");
        let output = child.stdout.take().expect("it was asked for");
        let mut output = BufReader::new(output);
        let ready = output
            .by_ref()
            .lines()
            .map_while(Result::ok)
            .any(|line| line.ends_with("reading"));
        assert!(ready);
        Self {
            child,
            _output: output,
        }
    }
}

impl Drop for OtherProgram {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _the_test_checks_the_library = self.child.wait();
    }
}

#[test]
fn child_that_reads_until_told() {
    let Some(root) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let _held = reader(Path::new(&root));
    println!("\nreading");
    std::io::stdout().flush().expect("the parent is listening");
    let _told = std::io::stdin().read_line(&mut String::new());
}

fn reader(root: &Path) -> Reader {
    Reader::open(root).expect("the library is in place")
}

fn write(root: &Path, name: &str) -> Result<(), Error> {
    Library::open(root, Author::screen("test"))?
        .create_folder(name, None)
        .map(drop)
}

fn delete(root: &Path, names: &[&str]) {
    for name in names {
        fs::remove_file(root.join(name)).expect("the library is open");
    }
}

fn is_healthy(root: &Path) -> bool {
    let report = check(root, CheckDepth::Full, &|_, _| {}).expect("it checks");
    !report.problems.contains(&Problem::DamagedDatabase)
}

fn is_lost<T>(reply: &Result<T, Error>) -> bool {
    matches!(reply, Err(Error::LostJournal { .. }))
}

fn problem_after_deleting(names: &[&str], before: usize, hold: Hold) -> Option<String> {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let held = hold(root);
    for number in 0..before {
        write(root, &format!("before {number}")).expect("the library is in place");
    }
    delete(root, names);
    let is_expected_to_be_lost = names != [NOTE];
    for reply in [write(root, "after"), Reader::open(root).map(drop)] {
        if is_lost(&reply) != is_expected_to_be_lost {
            return Some(format!("opening answered {reply:?}"));
        }
    }
    drop(held);
    if !is_healthy(root) {
        return Some("the database is damaged".to_owned());
    }
    write(root, "with nobody else in it").expect("the library is in place again");
    let folders = reader(root).folders().expect("it reads").len();
    let expected = before + 1 + usize::from(!is_expected_to_be_lost);
    (folders != expected).then(|| format!("{folders} folders"))
}

fn problems_after_deleting(names: &[&str], amounts: &[usize]) -> Vec<String> {
    thread::scope(|scope| {
        let tasks: Vec<_> = HOLDS
            .into_iter()
            .map(|(name, hold)| {
                scope.spawn(move || {
                    amounts
                        .iter()
                        .filter_map(|before| {
                            let problem = problem_after_deleting(names, *before, hold)?;
                            Some(format!("{names:?}, {name}, {before} writes: {problem}"))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        tasks
            .into_iter()
            .flat_map(|task| task.join().expect("the library is in place"))
            .collect()
    })
}

#[test]
fn a_deleted_journal_never_damages_the_database_nor_loses_what_was_written_before() {
    let problems = problems_after_deleting(&[JOURNAL], &AROUND_A_FULL_JOURNAL);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn deleting_what_says_that_the_journal_is_gone_does_not_hide_it() {
    let problems: Vec<_> = [
        vec![INDEX],
        vec![NOTE],
        vec![JOURNAL, INDEX],
        vec![JOURNAL, NOTE],
        vec![INDEX, NOTE],
        vec![JOURNAL, INDEX, NOTE, "opening.lock"],
    ]
    .iter()
    .flat_map(|names| problems_after_deleting(names, &[1, 145]))
    .collect();
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_program_that_does_not_know_the_journal_was_deleted_does_not_make_the_database_unreadable() {
    let mut damaged = Vec::new();
    for before in AROUND_A_FULL_JOURNAL {
        let inside = folder();
        let root = inside.path();
        drop(open(root));
        let held = reader(root);
        for number in 0..before {
            write(root, &format!("before {number}")).expect("the library is in place");
        }
        delete(root, &[JOURNAL]);
        let other = Connection::open(root.join("rookery.db")).expect("it is in place");
        for number in 0..20 {
            let _it_may_answer_an_error = other.execute(
                "INSERT INTO app_data VALUES ('other', ?1, x'00')",
                [number.to_string()],
            );
        }
        drop(other);
        drop(held);
        if !is_healthy(root) {
            damaged.push(before);
        }
    }
    assert!(damaged.is_empty(), "{damaged:?}");
}

#[test]
fn a_library_left_without_its_journal_by_a_program_that_ended_still_opens() {
    for names in [
        vec![],
        vec![JOURNAL],
        vec![JOURNAL, INDEX],
        vec![INDEX, NOTE],
    ] {
        let inside = folder();
        let root = inside.path();
        drop(open(root));
        write(root, "before").expect("the library is in place");
        let mut other = OtherProgram::reading(root);
        write(root, "with the other open").expect("the library is in place");
        other.child.kill().expect("it is running");
        other.child.wait().expect("it was killed");
        delete(root, &names);
        write(root, "after").expect("nobody else is in the library");
        assert!(reader(root).folders().is_ok(), "{names:?}");
        assert!(is_healthy(root), "{names:?}");
    }
}

#[test]
fn many_programs_opening_and_closing_the_library_is_not_a_false_alarm() {
    let (inside, outside) = (folder(), folder());
    let root = inside.path();
    drop(open(root));
    thread::scope(|scope| {
        for task in 0..4 {
            let source = text(outside.path(), &format!("{task}.txt"), &task.to_string());
            scope.spawn(move || {
                for number in 0..40 {
                    write(root, &format!("{task} {number}")).expect("the journal is in place");
                    drop(reader(root));
                    let prepared = Library::prepare(root, &source);
                    assert!(prepared.is_ok(), "{prepared:?}");
                    let mut watcher = reader(root).watcher().expect("the journal is in place");
                    watcher.wait(Duration::ZERO).expect("it is in place");
                }
            });
        }
    });
    assert_eq!(reader(root).folders().expect("it reads").len(), 160);
}

#[test]
fn a_new_database_opens_after_whoever_has_the_old_one_closes_it() {
    for (name, hold) in HOLDS {
        let (inside, other) = (folder(), folder());
        let root = inside.path();
        drop(open(root));
        let held = hold(root);
        write(root, "old").expect("the library is in place");
        drop(open(other.path()));
        fs::rename(other.path().join("rookery.db"), root.join("rookery.db"))
            .expect("both are in the temporary folder");
        for reply in [write(root, "new"), Reader::open(root).map(drop)] {
            assert!(
                matches!(reply, Err(Error::ReplacedDatabase { .. })),
                "{name}: {reply:?}"
            );
        }
        drop(held);
        write(root, "new").expect("the new database is in place");
        assert_eq!(reader(root).folders().expect("it reads").len(), 1, "{name}");
        assert!(is_healthy(root), "{name}");
    }
}

#[test]
fn a_reader_opens_in_a_read_only_folder_while_another_program_has_the_library_open() {
    let inside = folder();
    let root = inside.path();
    drop(open(root));
    let _other = OtherProgram::reading(root);
    write(root, "before").expect("the library is in place");
    fs::set_permissions(root, Permissions::from_mode(0o555)).expect("it is a temporary folder");
    let folders = Reader::open(root).and_then(|reader| reader.folders());
    let watched = Reader::open(root).and_then(|reader| reader.watcher()?.wait(Duration::ZERO));
    fs::set_permissions(root, Permissions::from_mode(0o755)).expect("it is a temporary folder");
    assert_eq!(folders.expect("it opens").len(), 1);
    assert!(watched.is_ok(), "{watched:?}");
}

mod common;

use std::collections::HashSet;
use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use common::{folder, open_as, text};
use rookery_store::{Author, CheckDepth, ItemId, Problem, Reader, check};

const CHILD_FOLDER: &str = "ROOKERY_CHILD_FOLDER";
const CRASHES: &str = "ROOKERY_CRASHES";
const DEFAULT_CRASHES: usize = 100;
const LIBRARIES: usize = 8;
const WAIT_LIMIT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy)]
enum Moment {
    Opening,
    Writing,
}

impl Moment {
    fn for_crash(number: usize) -> Self {
        if number.is_multiple_of(2) {
            Self::Opening
        } else {
            Self::Writing
        }
    }

    fn signal(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::Writing => "added",
        }
    }
}

#[test]
fn child_that_writes_until_killed() {
    let Some(root) = env::var_os(CHILD_FOLDER) else {
        return;
    };
    let root = Path::new(&root);
    let mut output = std::io::stdout();
    writeln!(output, "\nopening").unwrap();
    let mut library = open_as(&root.join("library"), Author::screen("child"));
    for number in 0..u64::MAX {
        let content = format!("{}-{number}", std::process::id()).repeat(20_000);
        let added = if number.is_multiple_of(2) {
            library.add(&text(root, "source.txt", &content))
        } else {
            library.add_bytes("pasted.txt", content.as_bytes())
        };
        let item = added.unwrap().item();
        writeln!(output, "\nadded {item}").unwrap();
        library.add_tags(&[item], &["child", "crash"]).unwrap();
        writeln!(output, "\ntagged {item}").unwrap();
    }
}

#[test]
fn force_quitting_during_a_write_neither_loses_nor_leaves_it_half_done() {
    let crashes = env::var(CRASHES)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(DEFAULT_CRASHES);
    let added_items: usize = thread::scope(|scope| {
        let tasks: Vec<_> = (0..LIBRARIES)
            .map(|number| {
                let share = crashes / LIBRARIES + usize::from(number < crashes % LIBRARIES);
                scope.spawn(move || crash_repeatedly(share, number))
            })
            .collect();
        tasks
            .into_iter()
            .map(|task| task.join().expect("no library was lost"))
            .sum()
    });
    assert!(
        added_items >= crashes / 2,
        "only {added_items} writes in {crashes} crashes"
    );
}

fn crash_repeatedly(crashes: usize, seed: usize) -> usize {
    let root = folder();
    let library = root.path().join("library");
    let (mut added_items, mut tagged) = (HashSet::new(), HashSet::new());
    for crash in 0..crashes {
        let time = Duration::from_micros(((crash * 7_919 + seed * 104_729) % 40_000) as u64);
        for line in run_until_killed(root.path(), Moment::for_crash(crash + seed), time) {
            match line.split_once(' ') {
                Some(("added", item)) => added_items.insert(
                    item.parse::<ItemId>()
                        .expect("the test sets up what it needs"),
                ),
                Some(("tagged", item)) => {
                    tagged.insert(item.parse().expect("the test sets up what it needs"))
                }
                _ => false,
            };
        }
        check_library(&library, &added_items, &tagged);
    }
    let report =
        check(&library, CheckDepth::Full, &|_, _| {}).expect("the test sets up what it needs");
    assert!(
        report.problems.iter().all(|problem| matches!(
            problem,
            Problem::AbandonedImport { .. } | Problem::UnregisteredFile { .. }
        )),
        "{:?}",
        report.problems
    );
    println!(
        "{crashes} crashes, {} writes, {} cut off midway",
        added_items.len(),
        report.problems.len()
    );
    added_items.len()
}

fn run_until_killed(root: &Path, moment: Moment, after: Duration) -> Vec<String> {
    let mut child = Command::new(env::current_exe().expect("the test sets up what it needs"))
        .args(["--exact", "child_that_writes_until_killed", "--nocapture"])
        .env(CHILD_FOLDER, root)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the test sets up what it needs");
    let output = BufReader::new(child.stdout.take().expect("the test sets up what it needs"));
    let (count, reports) = channel();
    let read = thread::spawn(move || {
        output
            .lines()
            .map_while(Result::ok)
            .try_for_each(|line| count.send(line))
    });
    let mut scope = Vec::new();
    while !scope
        .last()
        .is_some_and(|line: &String| line.starts_with(moment.signal()))
    {
        let line = reports
            .recv_timeout(WAIT_LIMIT)
            .expect("the library opens again after each crash");
        scope.push(line);
    }
    thread::sleep(after);
    let ended = child.try_wait().expect("the test sets up what it needs");
    assert_eq!(ended, None, "the child works until it is killed");
    child.kill().expect("the test sets up what it needs");
    child.wait().expect("the test sets up what it needs");
    scope.extend(reports);
    read.join()
        .expect("the test sets up what it needs")
        .expect("the test sets up what it needs");
    scope
}

fn check_library(library: &Path, added_items: &HashSet<ItemId>, tagged: &HashSet<ItemId>) {
    if added_items.is_empty() {
        return;
    }
    let reader = Reader::open(library).expect("the test sets up what it needs");
    let present_items: HashSet<ItemId> = reader
        .item_ids(&Default::default())
        .expect("the test sets up what it needs")
        .into_iter()
        .collect();
    assert!(added_items.is_subset(&present_items));
    for item in present_items {
        let details = reader
            .details(item)
            .expect("the test sets up what it needs");
        assert_eq!(
            details
                .original
                .metadata()
                .expect("the test sets up what it needs")
                .len(),
            details.bytes
        );
        assert!(!tagged.contains(&item) || details.tags.len() == 2);
        assert!(details.tags.is_empty() || details.tags.len() == 2);
    }
}

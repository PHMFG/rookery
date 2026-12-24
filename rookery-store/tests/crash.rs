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

const CHILD_FOLDER: &str = "ROOKERY_PASTA_DO_FILHO";
const CRASHES: &str = "ROOKERY_QUEDAS";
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
            Self::Opening => "abrindo",
            Self::Writing => "guardou",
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
    writeln!(output, "\nabrindo").unwrap();
    let mut library = open_as(&root.join("biblioteca"), Author::screen("filho"));
    for number in 0..u64::MAX {
        let content = format!("{}-{number}", std::process::id()).repeat(20_000);
        let source = text(root, "origem.txt", &content);
        let item = library.add(&source).unwrap().item();
        writeln!(output, "\nguardou {item}").unwrap();
        library.add_tags(&[item], &["filho", "queda"]).unwrap();
        writeln!(output, "\netiquetou {item}").unwrap();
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
            .map(|task| task.join().expect("nenhuma biblioteca se perdeu"))
            .sum()
    });
    assert!(
        added_items >= crashes / 2,
        "só {added_items} gravações em {crashes} quedas"
    );
}

fn crash_repeatedly(crashes: usize, seed: usize) -> usize {
    let root = folder();
    let library = root.path().join("biblioteca");
    let (mut added_items, mut tagged) = (HashSet::new(), HashSet::new());
    for crash in 0..crashes {
        let time = Duration::from_micros(((crash * 7_919 + seed * 104_729) % 40_000) as u64);
        for line in run_until_killed(root.path(), Moment::for_crash(crash + seed), time) {
            match line.split_once(' ') {
                Some(("guardou", item)) => added_items.insert(
                    item.parse::<ItemId>()
                        .expect("o teste prepara o que precisa"),
                ),
                Some(("etiquetou", item)) => {
                    tagged.insert(item.parse().expect("o teste prepara o que precisa"))
                }
                _ => false,
            };
        }
        check_library(&library, &added_items, &tagged);
    }
    let report =
        check(&library, CheckDepth::Full, &|_, _| {}).expect("o teste prepara o que precisa");
    assert!(
        report.problems.iter().all(|problem| matches!(
            problem,
            Problem::AbandonedImport { .. } | Problem::UnregisteredFile { .. }
        )),
        "{:?}",
        report.problems
    );
    println!(
        "{crashes} quedas, {} gravações, {} cortadas no meio",
        added_items.len(),
        report.problems.len()
    );
    added_items.len()
}

fn run_until_killed(root: &Path, moment: Moment, after: Duration) -> Vec<String> {
    let mut child = Command::new(env::current_exe().expect("o teste prepara o que precisa"))
        .args(["--exact", "filho_que_grava_ate_ser_fechado", "--nocapture"])
        .env(CHILD_FOLDER, root)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("o teste prepara o que precisa");
    let output = BufReader::new(child.stdout.take().expect("o teste prepara o que precisa"));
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
            .expect("a biblioteca abre de novo depois de cada queda");
        scope.push(line);
    }
    thread::sleep(after);
    child.kill().expect("o teste prepara o que precisa");
    child.wait().expect("o teste prepara o que precisa");
    scope.extend(reports);
    read.join()
        .expect("o teste prepara o que precisa")
        .expect("o teste prepara o que precisa");
    scope
}

fn check_library(library: &Path, added_items: &HashSet<ItemId>, tagged: &HashSet<ItemId>) {
    if added_items.is_empty() {
        return;
    }
    let reader = Reader::open(library).expect("o teste prepara o que precisa");
    let present_items: HashSet<ItemId> = reader
        .item_ids(&Default::default())
        .expect("o teste prepara o que precisa")
        .into_iter()
        .collect();
    assert!(added_items.is_subset(&present_items));
    for item in present_items {
        let details = reader.details(item).expect("o teste prepara o que precisa");
        assert_eq!(
            details
                .original
                .metadata()
                .expect("o teste prepara o que precisa")
                .len(),
            details.bytes
        );
        assert!(!tagged.contains(&item) || details.tags.len() == 2);
        assert!(details.tags.is_empty() || details.tags.len() == 2);
    }
}

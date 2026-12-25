mod common;

use std::thread;
use std::time::{Duration, Instant};

use common::{add_text, folder, open_as, text};
use rookery_store::{Author, CheckDepth, Effect, Error, Library, Reader, check};

const APPS: usize = 3;
const PER_APP: usize = 1_000;

#[test]
fn three_programs_write_a_thousand_items_each_and_all_three_thousand_are_there() {
    let (outside, inside) = (folder(), folder());
    thread::scope(|scope| {
        for app in 0..APPS {
            let (outside, inside) = (outside.path(), inside.path());
            scope.spawn(move || {
                let mut library = open_as(inside, Author::screen(format!("app {app}")));
                for number in 0..PER_APP {
                    let name = format!("{app}-{number}.txt");
                    let source = text(outside, &name, &name);
                    library
                        .add(&source)
                        .expect("whoever arrives later waits their turn");
                }
            });
        }
    });
    let reader = Reader::open(inside.path()).unwrap();
    assert_eq!(reader.total().unwrap(), APPS * PER_APP);
    assert_eq!(reader.changes_since(0).unwrap().len(), APPS * PER_APP);
    drop(reader);
    let report = check(inside.path(), CheckDepth::Full, &|_, _| {}).unwrap();
    assert!(report.is_ok(), "{:?}", report.problems);
}

#[test]
fn a_file_added_by_one_app_shows_up_in_the_other_in_under_100_ms() {
    let inside = folder();
    let mut one = open_as(inside.path(), Author::screen("one"));
    let other = Reader::open(inside.path()).unwrap();
    let mut watcher = other.watcher().unwrap();
    assert!(!watcher.wait(Duration::from_millis(20)).unwrap());
    let mut worst_times = Vec::new();
    for number in 0..20 {
        let seen = thread::scope(|scope| {
            let waiter = scope.spawn(|| {
                assert!(watcher.wait(Duration::from_secs(5)).unwrap());
                (Instant::now(), count_in_other(inside.path()))
            });
            thread::sleep(Duration::from_millis(15));
            add_text(&mut one, &format!("{number}.txt"), &number.to_string());
            let written_at = Instant::now();
            let (woke_at, total) = waiter.join().unwrap();
            assert_eq!(total, number + 1);
            woke_at.saturating_duration_since(written_at)
        });
        worst_times.push(seen);
    }
    let worst = worst_times.into_iter().max().unwrap();
    assert!(worst < Duration::from_millis(100), "{worst:?}");
}

fn count_in_other(folder: &std::path::Path) -> usize {
    Reader::open(folder)
        .expect("the test sets up what it needs")
        .total()
        .expect("the test sets up what it needs")
}

#[test]
fn one_app_does_not_change_anothers_data() {
    let inside = folder();
    let mut one = open_as(inside.path(), Author::screen("one"));
    let mut two = open_as(inside.path(), Author::screen("two"));
    one.set_data("theme", b"dark").unwrap();
    two.set_data("theme", b"light").unwrap();
    two.delete_data("theme").unwrap();
    let reader = one.reader().unwrap();
    assert_eq!(reader.data("one", "theme").unwrap().unwrap(), b"dark");
    assert_eq!(reader.data("two", "theme").unwrap(), None);
    assert_ne!(one.app_folder().unwrap(), two.app_folder().unwrap());
}

#[test]
fn reading_goes_on_during_a_long_write() {
    let (outside, inside) = (folder(), folder());
    let mut library = open_as(inside.path(), Author::screen("one"));
    let reader = library.reader().unwrap();
    let source = text(outside.path(), "a.txt", "one");
    let prepared = Library::prepare(inside.path(), &source).unwrap();
    let (worst, reads, writing_for) = thread::scope(|scope| {
        let began = Instant::now();
        let write = scope.spawn(|| {
            let many = std::iter::repeat_n(&prepared, 20_000);
            library.add_prepared(many).unwrap();
        });
        let (mut worst, mut reads) = (Duration::ZERO, 0);
        while !write.is_finished() {
            let start = Instant::now();
            let seen = reader.total().unwrap();
            worst = worst.max(start.elapsed());
            reads += 1;
            assert!(seen == 0 || seen == 20_000);
        }
        (worst, reads, began.elapsed())
    });
    assert!(reads > 20, "only {reads} reads in {writing_for:?}");
    assert!(
        worst < writing_for / 4,
        "a read waited {worst:?} out of {writing_for:?}"
    );
}

#[test]
fn a_dry_run_replies_the_same_and_writes_nothing() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "a.txt", "one");
    let mut dry_run = open_as(inside.path(), Author::terminal("one")).with_effect(Effect::DryRun);
    assert!(dry_run.add(&source).is_ok());
    assert!(dry_run.create_folder("New", None).is_ok());
    assert!(dry_run.set_data("a", b"b").is_ok());
    assert!(matches!(
        dry_run.create_folder(" ", None),
        Err(Error::EmptyName)
    ));
    let reader = Reader::open(inside.path()).unwrap();
    assert_eq!(reader.total().unwrap(), 0);
    assert!(reader.folders().unwrap().is_empty());
    assert!(reader.history(9).unwrap().is_empty());
    assert_eq!(reader.data("one", "a").unwrap(), None);
    assert!(common::files(&inside.path().join("originais")).is_empty());
}

#[test]
fn apps_creating_the_library_at_the_same_time_all_get_in() {
    for _ in 0..150 {
        let inside = folder();
        let replies: Vec<_> = thread::scope(|scope| {
            let tasks: Vec<_> = (0..6)
                .map(|number| {
                    let root = inside.path();
                    scope.spawn(move || {
                        thread::sleep(Duration::from_micros(number * 150));
                        Library::open_or_create(root, Author::screen(format!("app {number}")))
                            .map(drop)
                    })
                })
                .collect();
            tasks.into_iter().map(|task| task.join().unwrap()).collect()
        });
        assert!(replies.iter().all(Result::is_ok), "{replies:?}");
    }
}

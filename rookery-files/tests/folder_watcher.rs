use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::{sleep, spawn};
use std::time::{Duration, Instant};

use rookery_files::{Changes, Error, Expected, FolderWatcher, read, write};
use tempfile::TempDir;

const LIMIT: Duration = Duration::from_secs(20);
const BEFORE_IT_STARTS: Duration = Duration::from_millis(300);
const STORM: usize = 5_000;

fn watched() -> (TempDir, FolderWatcher) {
    let folder = tempfile::tempdir().expect("the test folder answers");
    fs::write(folder.path().join("page.md"), "one").expect("the test folder answers");
    let mut watcher = FolderWatcher::open(folder.path()).expect("the test folder answers");
    while watcher
        .wait(BEFORE_IT_STARTS)
        .expect("the test folder answers")
        .is_some()
    {}
    (folder, watcher)
}

fn hears(watcher: &mut FolderWatcher, path: &Path) -> Duration {
    let started = Instant::now();
    while started.elapsed() < LIMIT {
        match watcher.wait(LIMIT).expect("the folder is there") {
            Some(Changes::Paths(paths)) if !paths.iter().any(|it| it == path) => {}
            _ => return started.elapsed(),
        }
    }
    LIMIT
}

#[test]
fn every_kind_of_change_arrives_with_the_path_the_app_knows() {
    let (folder, mut watcher) = watched();
    let page = folder.path().join("page.md");
    let new = folder.path().join("new.md");
    let moved = folder.path().join("moved.md");
    let contents = read(&page).unwrap();
    write(&page, b"two", Expected::Revision(contents.revision)).unwrap();
    assert!(hears(&mut watcher, &page) < LIMIT, "written by us");
    let shell = format!("echo three > '{}'", page.display());
    assert!(
        Command::new("sh")
            .args(["-c", &shell])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        hears(&mut watcher, &page) < LIMIT,
        "written by another program"
    );
    fs::write(&new, "new").unwrap();
    assert!(hears(&mut watcher, &new) < LIMIT, "created");
    fs::rename(&new, &moved).unwrap();
    assert!(hears(&mut watcher, &moved) < LIMIT, "renamed");
    fs::remove_file(&moved).unwrap();
    assert!(hears(&mut watcher, &moved) < LIMIT, "deleted");
}

#[test]
fn a_draft_is_never_mentioned() {
    let (folder, mut watcher) = watched();
    let page = folder.path().join("page.md");
    let mut revision = read(&page).unwrap().revision;
    for turn in 0..20 {
        let text = format!("turn {turn}");
        revision = write(&page, text.as_bytes(), Expected::Revision(revision)).unwrap();
        sleep(Duration::from_millis(10));
    }
    while let Some(changes) = watcher.wait(BEFORE_IT_STARTS).unwrap() {
        if let Changes::Paths(paths) = changes {
            assert_eq!(paths, std::slice::from_ref(&page));
        }
    }
}

#[test]
fn a_folder_moved_inside_is_heard_as_the_folder() {
    let (folder, mut watcher) = watched();
    let outside = tempfile::tempdir().unwrap();
    let pages = outside.path().join("pages");
    fs::create_dir(&pages).unwrap();
    fs::write(pages.join("page.md"), "one").unwrap();
    let inside = folder.path().join("pages");
    fs::rename(&pages, &inside).unwrap();
    assert!(hears(&mut watcher, &inside) < LIMIT);
}

#[test]
fn in_a_storm_every_file_arrives_or_the_whole_folder_has_to_be_looked_at() {
    let (folder, mut watcher) = watched();
    let root = folder.path().to_owned();
    let expected: HashSet<PathBuf> = (0..STORM)
        .map(|n| root.join(format!("storm {n}.md")))
        .collect();
    let files = expected.clone();
    let writing = spawn(move || {
        for file in files {
            fs::write(file, "storm").unwrap();
        }
    });
    let mut heard = HashSet::new();
    let started = Instant::now();
    while !expected.is_subset(&heard) {
        assert!(started.elapsed() < LIMIT * 3, "heard {}", heard.len());
        match watcher.wait(LIMIT).unwrap() {
            Some(Changes::Paths(paths)) => heard.extend(paths),
            Some(Changes::WholeFolder) => break,
            None => {}
        }
    }
    writing.join().unwrap();
}

#[test]
fn a_wait_ends_when_asked_and_when_the_time_is_over() {
    let (_folder, mut watcher) = watched();
    assert_eq!(watcher.wait(Duration::from_millis(30)).unwrap(), None);
    let stopper = watcher.stopper();
    let started = Instant::now();
    let waiting = spawn(move || {
        watcher
            .wait(Duration::MAX)
            .map(|changes| (changes, watcher))
    });
    sleep(Duration::from_millis(100));
    stopper.stop();
    let (changes, mut watcher) = waiting.join().unwrap().unwrap();
    assert_eq!(changes, None);
    assert_eq!(watcher.wait(Duration::MAX).unwrap(), None);
    assert!(stopper.is_stopped());
    assert!(started.elapsed() < LIMIT);
}

#[test]
fn a_folder_that_is_moved_or_replaced_is_not_followed_in_silence() {
    for replaced in [false, true] {
        let parent = tempfile::tempdir().unwrap();
        let folder = parent.path().join("pages");
        fs::create_dir(&folder).unwrap();
        let mut watcher = FolderWatcher::open(&folder).unwrap();
        fs::rename(&folder, parent.path().join("elsewhere")).unwrap();
        if replaced {
            fs::create_dir(&folder).unwrap();
        }
        let answer = loop {
            match watcher.wait(LIMIT) {
                Ok(Some(_)) => {}
                answer => break answer,
            }
        };
        assert!(matches!(answer, Err(Error::FolderGone { .. })));
    }
}

#[test]
fn a_folder_opened_through_the_data_volume_is_heard_too() {
    let folder = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(folder.path()).unwrap();
    let inside_the_volume = real.strip_prefix("/").unwrap();
    let through_the_volume = Path::new("/System/Volumes/Data").join(inside_the_volume);
    let mut watcher = FolderWatcher::open(&through_the_volume).unwrap();
    let page = through_the_volume.join("page.md");
    fs::write(&page, "one").unwrap();
    assert!(hears(&mut watcher, &page) < LIMIT);
}

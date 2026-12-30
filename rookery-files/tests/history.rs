use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use rookery_files::{Change, ChangeKind, Error, Expected, History, Revision, read};
use tempfile::TempDir;

struct Pages {
    folder: TempDir,
    history: History,
}

impl Pages {
    fn new() -> Self {
        let folder = tempfile::tempdir().expect("the test folder answers");
        let history = open(folder.path());
        Self { folder, history }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    fn text(&self, path: &str) -> String {
        fs::read_to_string(self.at(path)).expect("the file is there")
    }

    fn write(&mut self, path: &str, text: &str, author: &str) -> Change {
        let expected = read(self.at(path)).map_or(Expected::Absent, |contents| {
            Expected::Revision(contents.revision)
        });
        self.history
            .write(path, text.as_bytes(), expected, author)
            .expect("the write is accepted")
            .expect("the content is new")
    }

    fn saved(&mut self, path: &str) -> Vec<(Option<String>, String)> {
        let versions = self.history.versions(path).expect("the history answers");
        versions
            .into_iter()
            .filter_map(|change| match change.kind {
                ChangeKind::Created { after } | ChangeKind::Written { after, .. } => {
                    let bytes = self.history.read_version(after).ok()?;
                    Some((change.author, String::from_utf8(bytes).ok()?))
                }
                _ => None,
            })
            .collect()
    }
}

fn open(folder: &Path) -> History {
    History::open(folder, folder.join(".history")).expect("the history opens")
}

fn by(author: &str, text: &str) -> (Option<String>, String) {
    (Some(author.to_owned()), text.to_owned())
}

fn refused(answer: &Result<Change, Error>) -> bool {
    matches!(answer, Err(Error::Changed { .. }))
}

#[test]
fn every_write_keeps_the_version_before_and_who_made_it() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    pages.write("page.md", "two", "terminal");
    fs::write(pages.at("page.md"), "three").unwrap();
    pages.write("page.md", "four", "screen");
    let expected = [
        by("screen", "four"),
        (None, "three".to_owned()),
        by("terminal", "two"),
        by("screen", "one"),
    ];
    assert_eq!(pages.saved("page.md"), expected);
    pages.history = open(pages.folder.path());
    assert_eq!(pages.saved("page.md"), expected);
}

#[test]
fn a_refused_write_leaves_nothing_behind() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    let answer = pages
        .history
        .write("page.md", b"new", Expected::Absent, "screen");
    assert!(matches!(answer, Err(Error::Changed { .. })));
    assert!(pages.history.read_version(Revision::of(b"new")).is_err());
    assert_eq!(pages.history.changes().unwrap().len(), 1);
}

#[test]
fn a_file_renamed_or_moved_keeps_its_versions() {
    let mut pages = Pages::new();
    fs::create_dir(pages.at("ideas")).unwrap();
    pages.write("page.md", "one", "screen");
    pages
        .history
        .rename("page.md", "ideas/page.md", "screen")
        .unwrap();
    pages.write("ideas/page.md", "two", "screen");
    pages.history.rename("ideas", "plans", "screen").unwrap();
    pages.write("page.md", "another one", "screen");
    let expected = [by("screen", "two"), by("screen", "one")];
    assert_eq!(pages.saved("plans/page.md"), expected);
    assert_eq!(pages.saved("page.md"), [by("screen", "another one")]);
    assert!(refused(&pages.history.rename(
        "plans/page.md",
        "page.md",
        "screen"
    )));
    pages
        .history
        .rename("page.md", "PAGE.md", "screen")
        .unwrap();
    assert_eq!(pages.saved("PAGE.md"), [by("screen", "another one")]);
}

#[test]
fn undoing_one_author_never_covers_the_work_of_another() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    let theirs = pages.write("page.md", "two", "terminal");
    pages.write("page.md", "three", "screen");
    assert!(refused(&pages.history.undo(theirs.id, "screen")));
    assert_eq!(pages.text("page.md"), "three");
    let theirs = pages.write("page.md", "four", "terminal");
    fs::write(pages.at("page.md"), "from another program").unwrap();
    assert!(refused(&pages.history.undo(theirs.id, "screen")));
    assert_eq!(pages.text("page.md"), "from another program");
}

#[test]
fn the_changes_of_an_author_are_undone_one_by_one_and_can_be_done_again() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    pages.write("page.md", "two", "terminal");
    pages.write("page.md", "three", "terminal");
    let mut last_undo = None;
    for expected in ["two", "one"] {
        let last = pages.history.last_to_undo("terminal").unwrap().unwrap();
        last_undo = Some(pages.history.undo(last.id, "screen").unwrap());
        assert_eq!(pages.text("page.md"), expected);
        assert!(refused(&pages.history.undo(last.id, "screen")));
    }
    assert_eq!(pages.history.last_to_undo("terminal").unwrap(), None);
    pages.history.undo(last_undo.unwrap().id, "screen").unwrap();
    assert_eq!(pages.text("page.md"), "two");
}

#[test]
fn creating_renaming_and_deleting_can_be_undone() {
    let mut pages = Pages::new();
    let created = pages.write("page.md", "one", "terminal");
    let renamed = pages
        .history
        .rename("page.md", "new.md", "terminal")
        .unwrap();
    let trashed = pages.history.move_to_trash("new.md", "terminal").unwrap();
    pages.history.undo(trashed.id, "screen").unwrap();
    assert_eq!(pages.text("new.md"), "one");
    pages.history.undo(renamed.id, "screen").unwrap();
    assert_eq!(pages.text("page.md"), "one");
    pages.history.undo(created.id, "screen").unwrap();
    assert!(!pages.at("page.md").exists());
    assert_eq!(pages.history.trash().unwrap().len(), 1);
}

#[test]
fn a_file_comes_back_from_the_trash_the_same() {
    let mut pages = Pages::new();
    fs::create_dir(pages.at("ideas")).unwrap();
    pages.write("ideas/page.md", "one", "screen");
    let page = pages.at("ideas/page.md");
    let tagged = Command::new("xattr")
        .args(["-w", "com.apple.metadata:_kMDItemUserTags", "red"])
        .arg(&page)
        .status()
        .unwrap();
    assert!(tagged.success());
    let before = fs::metadata(&page).unwrap();
    let trashed = pages
        .history
        .move_to_trash("ideas/page.md", "screen")
        .unwrap();
    assert!(!page.exists());
    fs::remove_dir(pages.at("ideas")).unwrap();
    assert_eq!(
        pages.history.trash().unwrap(),
        std::slice::from_ref(&trashed)
    );
    pages.history.restore(trashed.id, "screen").unwrap();
    let after = fs::metadata(&page).unwrap();
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(before.created().unwrap(), after.created().unwrap());
    let tags = Command::new("xattr").arg(&page).output().unwrap();
    assert!(String::from_utf8_lossy(&tags.stdout).contains("UserTags"));
    pages.write("ideas/page.md", "two", "screen");
    let expected = [by("screen", "two"), by("screen", "one")];
    assert_eq!(pages.saved("ideas/page.md"), expected);
    assert!(pages.history.trash().unwrap().is_empty());
}

#[test]
fn nothing_comes_back_over_a_file_with_the_same_name() {
    let mut pages = Pages::new();
    pages.write("page.md", "old", "screen");
    let trashed = pages.history.move_to_trash("page.md", "screen").unwrap();
    pages.write("page.md", "new", "screen");
    assert!(refused(&pages.history.restore(trashed.id, "screen")));
    assert_eq!(pages.text("page.md"), "new");
    assert_eq!(pages.saved("page.md"), [by("screen", "new")]);
    assert_eq!(pages.history.trash().unwrap().len(), 1);
}

#[test]
fn emptying_the_trash_says_what_it_deleted_and_leaves_the_rest() {
    let mut pages = Pages::new();
    fs::create_dir(pages.at("ideas")).unwrap();
    pages.write("page.md", "shared", "screen");
    pages.write("ideas/page.md", "secret draft", "screen");
    pages.write("ideas/page.md", "shared", "screen");
    let trashed = pages.history.move_to_trash("ideas", "screen").unwrap();
    let month = Duration::from_secs(30 * 24 * 60 * 60);
    assert!(pages.history.empty_trash(month).unwrap().is_empty());
    let deleted = pages.history.empty_trash(Duration::ZERO).unwrap();
    assert_eq!(deleted, std::slice::from_ref(&trashed));
    assert!(pages.history.trash().unwrap().is_empty());
    let secret = Revision::of(b"secret draft");
    assert!(pages.history.read_version(secret).is_err());
    assert_eq!(pages.saved("page.md"), [by("screen", "shared")]);
    let gone = pages.history.restore(trashed.id, "screen");
    assert!(matches!(gone, Err(Error::ChangeNotFound)));
}

#[test]
fn writes_of_the_same_moment_can_become_one_change() {
    let mut pages = Pages::new();
    pages.write("page.md", "start", "screen");
    let typing = pages.write("page.md", "a", "screen");
    for text in ["ab", "abc"] {
        pages.history.amend(typing.id, text.as_bytes()).unwrap();
    }
    assert_eq!(
        pages.saved("page.md"),
        [by("screen", "abc"), by("screen", "start")]
    );
    assert!(pages.history.read_version(Revision::of(b"ab")).is_err());
    pages.write("page.md", "from the terminal", "terminal");
    assert!(refused(&pages.history.amend(typing.id, b"abcd")));
    assert_eq!(pages.text("page.md"), "from the terminal");
}

#[test]
fn a_file_another_program_deleted_can_be_brought_back() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    fs::remove_file(pages.at("page.md")).unwrap();
    let deleted = pages.history.notice("page.md").unwrap().unwrap();
    assert_eq!(deleted.author, None);
    assert_eq!(pages.history.notice("page.md").unwrap(), None);
    pages.history.undo(deleted.id, "screen").unwrap();
    assert_eq!(pages.text("page.md"), "one");
    fs::remove_file(pages.at("page.md")).unwrap();
    pages.history.notice("page.md").unwrap();
    fs::write(pages.at("page.md"), "it came back").unwrap();
    pages.write("page.md", "two", "screen");
    assert_eq!(
        pages.saved("page.md"),
        [by("screen", "two"), by("screen", "one")]
    );
}

#[test]
fn only_what_is_inside_the_folder_is_touched() {
    let mut pages = Pages::new();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("private.md"), "private").unwrap();
    symlink(outside.path(), pages.at("link")).unwrap();
    symlink(outside.path().join("private.md"), pages.at("link.md")).unwrap();
    pages.write("page.md", "one", "screen");
    let absolute = outside.path().join("private.md");
    let outside_paths = [
        "../private.md",
        "link/private.md",
        "link/new.md",
        "link.md",
        ".history/changes.jsonl",
        ".history",
        "missing/../../private.md",
        ".",
        absolute.to_str().unwrap(),
    ];
    for path in outside_paths {
        let expected = Expected::Revision(Revision::of(b"private"));
        let answer = pages.history.write(path, b"new", expected, "screen");
        assert!(matches!(answer, Err(Error::OutsideFolder { .. })), "{path}");
        let answer = pages.history.rename("page.md", path, "screen");
        let onto_the_link_itself = path == "link.md" && refused(&answer);
        assert!(
            onto_the_link_itself || matches!(answer, Err(Error::OutsideFolder { .. })),
            "{path}"
        );
    }
    for path in ["link/private.md", ".history", "../x", "."] {
        let answer = pages.history.move_to_trash(path, "screen");
        assert!(matches!(answer, Err(Error::OutsideFolder { .. })), "{path}");
    }
    pages.history.move_to_trash("link.md", "screen").unwrap();
    assert_eq!(fs::read(&absolute).unwrap(), b"private");
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
}

#[test]
fn a_line_cut_in_the_middle_and_one_from_a_newer_version_do_not_hide_the_rest() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    let log = pages.at(".history/changes.jsonl");
    let mut text = fs::read(&log).unwrap();
    text.extend(b"{\"id\":\"new kind\"}\n{\"id\":\"cut in the");
    fs::write(&log, &text).unwrap();
    pages.write("page.md", "two", "screen");
    let expected = [by("screen", "two"), by("screen", "one")];
    assert_eq!(pages.saved("page.md"), expected);
    pages.history = open(pages.folder.path());
    assert_eq!(pages.saved("page.md"), expected);
}

fn add_a_line(pages: &Pages, line: &str) {
    let log = pages.at(".history/changes.jsonl");
    let mut text = fs::read_to_string(&log).expect("the history is there");
    text.push_str(line);
    fs::write(&log, text).expect("the history is there");
}

#[test]
fn a_version_that_only_a_newer_program_uses_is_never_deleted() {
    let precious = Revision::of(b"precious");
    for kind in [
        format!(r#"{{"pinned":{{"content":"{precious}"}}}}"#),
        format!(
            r#"{{"created":{{"after":"{}","with":"{precious}"}}}}"#,
            Revision::of(b"x")
        ),
    ] {
        let mut pages = Pages::new();
        pages.write("page.md", "start", "screen");
        let typing = pages.write("page.md", "precious", "screen");
        let id = "019b6d0e-7c1f-7a41-9b52-6a6f0f3f1a11";
        let line = format!(
            "{{\"id\":\"{id}\",\"at\":1,\"author\":null,\"path\":\"b.md\",\"kind\":{kind}}}\n"
        );
        add_a_line(&pages, &line);
        pages.history.amend(typing.id, b"corrected").unwrap();
        assert!(pages.history.read_version(precious).is_ok(), "{kind}");
        let refused = pages
            .history
            .write("page.md", b"precious", Expected::Absent, "screen");
        assert!(refused.is_err());
        assert!(pages.history.read_version(precious).is_ok(), "{kind}");
    }
}

#[test]
fn a_change_that_a_newer_program_completed_is_not_amended() {
    let mut pages = Pages::new();
    let typing = pages.write("page.md", "one", "screen");
    let log = fs::read_to_string(pages.at(".history/changes.jsonl")).unwrap();
    let completed = log.trim().replacen('{', r#"{"pinned":true,"#, 1);
    add_a_line(&pages, &format!("{completed}\n"));
    assert!(refused(&pages.history.amend(typing.id, b"two")));
    assert_eq!(pages.text("page.md"), "one");
    pages.write("page.md", "two", "screen");
    let expected = [by("screen", "two"), by("screen", "one")];
    assert_eq!(pages.saved("page.md"), expected);
}

#[test]
fn nobody_else_on_the_mac_can_read_the_history() {
    let mut pages = Pages::new();
    let private = pages.write("page.md", "secret", "screen");
    let ChangeKind::Created { after } = private.kind else {
        unreachable!("the file is new");
    };
    let version = format!(".history/versions/{after}");
    for place in [".history", ".history/changes.jsonl", &version] {
        let mode = fs::metadata(pages.at(place)).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{place}");
    }
}

#[test]
fn a_history_deleted_while_it_is_open_begins_again() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    fs::remove_dir_all(pages.at(".history")).unwrap();
    pages.write("page.md", "two", "screen");
    let expected = [by("screen", "two"), (None, "one".to_owned())];
    assert_eq!(pages.saved("page.md"), expected);
}

#[test]
fn the_trash_is_not_emptied_if_a_newer_program_used_it() {
    for is_in_the_trash in [false, true] {
        let mut pages = Pages::new();
        pages.write("page.md", "one", "screen");
        let trashed = pages.history.move_to_trash("page.md", "screen").unwrap();
        let line = fs::read_to_string(pages.at(".history/changes.jsonl")).unwrap();
        let line = line.lines().last().unwrap();
        let newer = line.replacen('{', r#"{"pinned":true,"#, 1);
        if is_in_the_trash {
            let entry = format!(".history/trash/{}/entry.json", trashed.id);
            fs::write(pages.at(&entry), &newer).unwrap();
        } else {
            add_a_line(&pages, &format!("{newer}\n"));
        }
        let answer = pages.history.empty_trash(Duration::ZERO);
        assert!(matches!(answer, Err(Error::UsedByNewerVersion)));
        pages.history.restore(trashed.id, "screen").unwrap();
        assert_eq!(pages.text("page.md"), "one");
    }
}

#[test]
fn what_a_newer_program_kept_with_a_deleted_file_stays_after_it_comes_back() {
    let mut pages = Pages::new();
    pages.write("page.md", "one", "screen");
    let trashed = pages.history.move_to_trash("page.md", "screen").unwrap();
    let place = pages.at(&format!(".history/trash/{}", trashed.id));
    fs::write(place.join("notes"), "precious").unwrap();
    pages.history.restore(trashed.id, "screen").unwrap();
    assert_eq!(fs::read(place.join("notes")).unwrap(), b"precious");
    assert!(pages.history.trash().unwrap().is_empty());
}

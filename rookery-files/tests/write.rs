use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

use rookery_files::{Error, Expected, read, write};
use tempfile::TempDir;

fn page(text: &str) -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().expect("the test folder answers");
    let path = folder.path().join("page.md");
    write(&path, text.as_bytes(), Expected::Absent).expect("the test folder answers");
    (folder, path)
}

fn names(folder: &TempDir) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder.path())
        .expect("the test folder answers")
        .map(|entry| {
            entry
                .expect("the test folder answers")
                .file_name()
                .into_string()
                .expect("the test folder answers")
        })
        .collect();
    names.sort();
    names
}

fn run(program: &str, arguments: &[&str], path: &Path) -> String {
    let answer = Command::new(program)
        .args(arguments)
        .arg(path)
        .output()
        .expect("the test folder answers");
    assert!(answer.status.success(), "{program} {arguments:?}");
    String::from_utf8(answer.stdout).expect("the test folder answers")
}

#[test]
fn a_file_is_written_only_over_what_was_read() {
    let (folder, path) = page("one");
    let first = read(&path).unwrap();
    let second = write(&path, b"two", Expected::Revision(first.revision)).unwrap();
    assert_eq!(read(&path).unwrap().revision, second);
    assert!(matches!(
        write(&path, b"three", Expected::Revision(first.revision)),
        Err(Error::Changed { .. })
    ));
    assert_eq!(fs::read(&path).unwrap(), b"two");
    assert_eq!(names(&folder), ["page.md"]);
}

#[test]
fn a_new_file_never_takes_the_place_of_another() {
    let (folder, path) = page("old");
    assert!(matches!(
        write(&path, b"new", Expected::Absent),
        Err(Error::Changed { .. })
    ));
    let link = folder.path().join("link.md");
    symlink("nowhere.md", &link).unwrap();
    assert!(matches!(
        write(&link, b"new", Expected::Absent),
        Err(Error::Changed { .. })
    ));
    assert_eq!(fs::read(&path).unwrap(), b"old");
    assert_eq!(names(&folder), ["link.md", "page.md"]);
}

#[test]
fn a_file_deleted_after_it_was_read_is_not_created_again() {
    let (folder, path) = page("one");
    let revision = read(&path).unwrap().revision;
    fs::remove_file(&path).unwrap();
    assert!(matches!(
        write(&path, b"two", Expected::Revision(revision)),
        Err(Error::Changed { .. })
    ));
    assert!(names(&folder).is_empty());
}

#[test]
fn writing_the_same_content_does_not_touch_the_file() {
    let (_folder, path) = page("one");
    let before = fs::metadata(&path).unwrap();
    let revision = read(&path).unwrap().revision;
    write(&path, b"one", Expected::Revision(revision)).unwrap();
    let after = fs::metadata(&path).unwrap();
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    assert_eq!(
        std::os::unix::fs::MetadataExt::ino(&before),
        std::os::unix::fs::MetadataExt::ino(&after)
    );
}

#[test]
fn permissions_tags_and_the_creation_date_stay() {
    let (_folder, path) = page("one");
    let tag = "com.apple.metadata:_kMDItemUserTags";
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    run("xattr", &["-w", tag, "red"], &path);
    let before = fs::metadata(&path).unwrap();
    let revision = read(&path).unwrap().revision;
    write(&path, b"two", Expected::Revision(revision)).unwrap();
    let after = fs::metadata(&path).unwrap();
    assert_eq!(after.permissions().mode() & 0o777, 0o640);
    assert_eq!(before.created().unwrap(), after.created().unwrap());
    assert_eq!(run("xattr", &["-p", tag], &path).trim(), "red");
}

#[test]
fn a_locked_file_is_refused_and_stays_as_it_was() {
    let (folder, path) = page("one");
    let revision = read(&path).unwrap().revision;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    let read_only = write(&path, b"two", Expected::Revision(revision));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    run("chflags", &["uchg"], &path);
    let locked = write(&path, b"two", Expected::Revision(revision));
    run("chflags", &["nouchg"], &path);
    assert!(matches!(read_only, Err(Error::File { .. })));
    assert!(matches!(locked, Err(Error::File { .. })));
    assert_eq!(fs::read(&path).unwrap(), b"one");
    assert_eq!(names(&folder), ["page.md"]);
}

#[test]
fn a_link_stays_a_link_and_the_file_it_points_to_is_written() {
    let (folder, path) = page("one");
    let link = folder.path().join("link.md");
    symlink("page.md", &link).unwrap();
    let revision = read(&link).unwrap().revision;
    write(&link, b"two", Expected::Revision(revision)).unwrap();
    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(fs::read(&path).unwrap(), b"two");
}

#[test]
fn a_draft_left_by_a_program_that_ended_does_not_get_in_the_way() {
    let (folder, path) = page("one");
    let name = &blake3::hash(b"page.md").to_hex()[..16];
    fs::write(folder.path().join(format!(".{name}.rookery-draft")), "tw").unwrap();
    let revision = read(&path).unwrap().revision;
    write(&path, b"two", Expected::Revision(revision)).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"two");
    assert_eq!(names(&folder), ["page.md"]);
}

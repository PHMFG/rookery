use std::os::unix::fs::FileExt;
use std::path::Path;
use std::process::Command;

use rookery_store::{Author, Library, UserSettings};
use rusqlite::Connection;

fn rookery(home: &Path, cwd: &Path, arguments: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rookery"))
        .args(arguments)
        .current_dir(cwd)
        .env("HOME", home)
        .env_remove("ROOKERY_LIBRARY")
        .output()
        .expect("the test sets up what it needs");
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.code(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

#[test]
fn dry_run_does_not_upgrade_the_library_format() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("library");
    drop(Library::open_or_create(&root, Author::screen("gallery")).unwrap());
    let database = Connection::open(root.join("rookery.db")).unwrap();
    database
        .execute("UPDATE version SET current = 3, minimum = 3", [])
        .unwrap();
    let folder = root.to_string_lossy().into_owned();
    let destination = home.path().join("backup").to_string_lossy().into_owned();
    let version = || -> u32 {
        database
            .query_row("SELECT current FROM version", [], |row| row.get(0))
            .unwrap()
    };
    for arguments in [
        vec!["rebuild", "--dry-run", "--library", &folder],
        vec!["backup", &destination, "--dry-run", "--library", &folder],
    ] {
        let reply = rookery(home.path(), home.path(), &arguments);
        assert_eq!(version(), 3, "{arguments:?}: {reply:?}");
        assert_eq!(reply.0, Some(5), "{arguments:?}: {reply:?}");
    }
}

#[test]
fn sample_does_not_write_inside_the_persons_library_even_with_a_relative_path() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("library");
    let library = Library::open_or_create(&root, Author::screen("gallery")).unwrap();
    UserSettings::at(home.path().join("Library/Application Support/Rookery"))
        .remember(library.id(), library.folder())
        .unwrap();
    let absolute = root.canonicalize().unwrap().join("test");
    let absolute = absolute.to_string_lossy().into_owned();
    let refused = rookery(home.path(), &root, &["sample", &absolute, "--items", "2"]);
    assert_eq!(refused.0, Some(10), "{refused:?}");
    let reply = rookery(home.path(), &root, &["sample", "test", "--items", "2"]);
    assert_eq!(reply.0, Some(10), "{reply:?}");
}

#[test]
fn a_library_from_a_test_version_is_refused_with_its_own_code() {
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("library");
    std::fs::create_dir(&old).unwrap();
    let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/libraries/v0.2.0/rookery.db");
    let database = old.join("rookery.db");
    std::fs::copy(stored, &database).unwrap();
    let before = std::fs::read(&database).unwrap();
    let folder = old.to_string_lossy().into_owned();
    for command in ["status", "check", "repair", "rebuild"] {
        let reply = rookery(home.path(), home.path(), &[command, "--library", &folder]);
        assert_eq!(reply.0, Some(11), "{command}: {reply:?}");
        assert!(reply.1.contains("Rookery 0.2.0"), "{command}: {reply:?}");
    }
    assert_eq!(std::fs::read_dir(&old).unwrap().count(), 1);
    assert!(std::fs::read(&database).unwrap() == before);
}

#[test]
fn restore_refuses_a_library_from_a_newer_version_with_the_code_of_opening_it() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("library");
    let destination = home.path().join("backup");
    let library = Library::open_or_create(&root, Author::screen("gallery")).unwrap();
    library.back_up_to(&destination, &|_, _| {}).unwrap();
    drop(library);
    let path = root.join("rookery.db");
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE version SET current = 99, minimum = 99", [])
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    let [folder, backup] = [&root, &destination].map(|path| path.to_string_lossy().into_owned());
    let opening = rookery(home.path(), home.path(), &["status", "--library", &folder]);
    assert_eq!(opening.0, Some(5), "{opening:?}");
    for options in [&["--dry-run"][..], &[]] {
        let arguments = [&["restore", &backup, "--library", &folder], options].concat();
        let reply = rookery(home.path(), home.path(), &arguments);
        assert_eq!(reply, opening, "{arguments:?}");
        assert!(std::fs::read(&path).unwrap() == before, "{arguments:?}");
    }
    assert!(!root.join("backups").exists());
}

#[test]
fn repair_refuses_a_damaged_library_from_a_newer_version_with_the_code_of_opening_it() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("library");
    let library = Library::open_or_create(&root, Author::screen("gallery")).unwrap();
    library.back_up_today().unwrap();
    drop(library);
    let path = root.join("rookery.db");
    let database = Connection::open(&path).unwrap();
    database
        .execute("UPDATE version SET current = 99, minimum = 99", [])
        .unwrap();
    let (page, size): (u64, usize) = database
        .query_row(
            "SELECT rootpage, (SELECT page_size FROM pragma_page_size)
             FROM sqlite_schema WHERE name = 'item'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(database);
    let folder = root.to_string_lossy().into_owned();
    let opening = rookery(home.path(), home.path(), &["status", "--library", &folder]);
    assert_eq!(opening.0, Some(5), "{opening:?}");
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .write_all_at(&vec![7; size], (page - 1) * size as u64)
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    for options in [&["--dry-run"][..], &[]] {
        let arguments = [&["repair", "--library", &folder], options].concat();
        let reply = rookery(home.path(), home.path(), &arguments);
        assert_eq!(reply, opening, "{arguments:?}");
        assert!(std::fs::read(&path).unwrap() == before, "{arguments:?}");
    }
    assert_eq!(std::fs::read_dir(root.join("backups")).unwrap().count(), 1);
}

#[test]
fn rebuild_refuses_a_library_from_a_newer_version_and_changes_no_file() {
    for minimum in [4, 99] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("library");
        drop(Library::open_or_create(&root, Author::screen("gallery")).unwrap());
        Connection::open(root.join("rookery.db"))
            .unwrap()
            .execute("UPDATE version SET current = 99, minimum = ?1", [minimum])
            .unwrap();
        let contents = || {
            ["rookery.db", "thumbnails.db", "use.lock"]
                .map(|name| std::fs::read(root.join(name)).unwrap())
        };
        let before = contents();
        let folder = root.to_string_lossy().into_owned();
        for part in [&["thumbnails"][..], &["index"], &[]] {
            for options in [&["--dry-run"][..], &[]] {
                let arguments = [&["rebuild"], part, &["--library", &folder], options].concat();
                let reply = rookery(home.path(), home.path(), &arguments);
                assert_eq!(reply.0, Some(5), "{arguments:?}: {reply:?}");
                assert!(
                    reply.1.contains("the library is at version 99"),
                    "{reply:?}"
                );
                assert!(contents() == before, "{arguments:?}");
            }
        }
    }
}

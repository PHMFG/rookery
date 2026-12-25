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
        .expect("o teste prepara o que precisa");
    let text = [output.stdout, output.stderr].concat();
    (
        output.status.code(),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

#[test]
fn dry_run_does_not_upgrade_the_library_format() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("biblioteca");
    std::fs::create_dir(&root).unwrap();
    let database = Connection::open(root.join("rookery.db")).unwrap();
    database
        .execute_batch(include_str!("../../rookery-store/src/migrations/1.sql"))
        .unwrap();
    database
        .execute("INSERT INTO versao VALUES (1, 1)", [])
        .unwrap();
    let folder = root.to_string_lossy().into_owned();
    let destination = home.path().join("copia").to_string_lossy().into_owned();
    let version = || -> u32 {
        database
            .query_row("SELECT atual FROM versao", [], |row| row.get(0))
            .unwrap()
    };
    for arguments in [
        vec!["rebuild", "--dry-run", "--library", &folder],
        vec!["backup", &destination, "--dry-run", "--library", &folder],
    ] {
        let reply = rookery(home.path(), home.path(), &arguments);
        assert_eq!(version(), 1, "{arguments:?}: {reply:?}");
    }
}

#[test]
fn sample_does_not_write_inside_the_persons_library_even_with_a_relative_path() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("biblioteca");
    let library = Library::open_or_create(&root, Author::screen("galeria")).unwrap();
    UserSettings::at(home.path().join("Library/Application Support/Rookery"))
        .remember(library.id(), library.folder())
        .unwrap();
    let absolute = root.canonicalize().unwrap().join("teste");
    let absolute = absolute.to_string_lossy().into_owned();
    let refused = rookery(home.path(), &root, &["sample", &absolute, "--items", "2"]);
    assert_eq!(refused.0, Some(10), "{refused:?}");
    let reply = rookery(home.path(), &root, &["sample", "teste", "--items", "2"]);
    assert_eq!(reply.0, Some(10), "{reply:?}");
}

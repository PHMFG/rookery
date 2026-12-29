use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use rookery_store::{Author, Library, Query, Reader};
use rusqlite::Connection;
use serde_json::Value;
use tempfile::TempDir;

struct Home {
    root: TempDir,
}

impl Home {
    fn fresh() -> Self {
        let root = tempfile::tempdir().expect("the test folder is created");
        let home = Self { root };
        let source = home.root.path().join("secret letter.txt");
        fs::write(&source, "dear diary").expect("the test file is written");
        let mut library = Library::open_or_create(home.library(), Author::screen("gallery"))
            .expect("the library is created");
        let item = library.add(&source).expect("the file is added").item();
        library
            .add_tags(&[item], &["forbidden love"])
            .expect("the tag is added");
        home
    }

    fn library(&self) -> std::path::PathBuf {
        self.root.path().join("library")
    }

    fn run(&self, arguments: &[&str]) -> Output {
        rookery(self.root.path(), arguments)
            .env("ROOKERY_LIBRARY", self.library())
            .output()
            .expect("the program runs")
    }

    fn json(&self, arguments: &[&str]) -> (i32, Value) {
        let output = self.run(&[arguments, &["--json"]].concat());
        read_json(&output)
    }
}

fn rookery(home: &Path, arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rookery"));
    command
        .args(arguments)
        .env("HOME", home)
        .env_remove("ROOKERY_LIBRARY");
    command
}

fn read_json(output: &Output) -> (i32, Value) {
    assert!(output.stderr.is_empty(), "{}", text(&output.stderr));
    let code = output.status.code().expect("the program exits on its own");
    let parsed = serde_json::from_slice(&output.stdout).expect("the reply is JSON");
    (code, parsed)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn check_warns_of_a_backup_from_another_library_without_calling_it_a_problem() {
    let home = Home::fresh();
    let open = |folder: &Path| Library::open_or_create(folder, Author::screen("gallery")).unwrap();
    let backup = open(&home.library()).back_up_today().unwrap().unwrap();
    let (_, before) = home.json(&["check"]);
    assert_eq!(before["data"]["other_library_copy"], Value::Null);

    let fresh = Home::fresh();
    drop(open(&fresh.library()));
    fs::copy(
        fresh.library().join("rookery.db"),
        home.library().join("rookery.db"),
    )
    .unwrap();
    let (code, report) = home.json(&["check"]);
    assert_eq!((code, &report["data"]["healthy"]), (0, &Value::Bool(true)));
    let warning = &report["data"]["other_library_copy"];
    assert_eq!(warning["path"], backup.to_str().unwrap());
    assert_eq!(warning["items"], 1);
    let day = warning["date"].as_str().unwrap();
    assert!(backup.ends_with(format!("day-{day}.db")), "{day}");

    let output = text(&home.run(&["check"]).stdout);
    for snippet in ["All good", day, "1 item", "rookery restore"] {
        assert!(output.contains(snippet), "missing {snippet}: {output}");
    }

    let empty = home.root.path().join("empty");
    drop(open(&empty));
    fs::copy(empty.join("rookery.db"), home.library().join("rookery.db")).unwrap();
    let output = text(&home.run(&["check"]).stdout);
    assert!(output.contains("rookery repair"), "{output}");
    assert!(!output.contains("rookery restore"), "{output}");
}

#[test]
fn check_says_all_is_well_and_finds_what_went_missing() {
    let home = Home::fresh();
    let (code, healthy) = home.json(&["check"]);
    assert_eq!((code, &healthy["ok"]), (0, &Value::Bool(true)));
    assert_eq!(healthy["format"], 1);
    assert_eq!(healthy["data"]["items"], 1);
    fs::remove_dir_all(home.library().join("originals")).unwrap();
    let (code, missing) = home.json(&["check", "--quick"]);
    assert_eq!((code, &missing["code"]), (1, &"problems_found".into()));
    assert_eq!(missing["data"]["problems"][0]["code"], "file_missing");
    let readable = home.run(&["check"]);
    assert!(text(&readable.stdout).contains("1 file is missing"));
}

#[test]
fn repair_does_a_dry_run_fixes_and_keeps_a_backup() {
    let home = Home::fresh();
    let database = Connection::open(home.library().join("rookery.db")).unwrap();
    database
        .execute(
            "INSERT INTO search_index (search_index) VALUES ('delete-all')",
            [],
        )
        .unwrap();
    drop(database);
    let (code, plan) = home.json(&["repair", "--dry-run"]);
    assert_eq!(code, 0);
    assert_eq!(plan["data"]["applied"], false);
    assert_eq!(plan["data"]["changes"][0]["code"], "index_outdated");
    assert_eq!(home.json(&["check"]).0, 1);
    let (code, done) = home.json(&["repair"]);
    assert_eq!((code, &done["data"]["applied"]), (0, &Value::Bool(true)));
    let backup = done["data"]["backup"].as_str().unwrap();
    assert!(Path::new(backup).is_file());
    assert_eq!(home.json(&["check"]).0, 0);
}

#[test]
fn repair_says_which_backup_was_restored_and_when_nothing_comes_back() {
    let home = Home::fresh();
    let database = home.library().join("rookery.db");
    let backup = Library::open(home.library(), Author::screen("gallery"))
        .and_then(|library| library.back_up_today())
        .unwrap()
        .unwrap();
    fs::remove_file(&database).unwrap();
    let output = |arguments: &[&str]| text(&home.run(arguments).stdout);
    assert!(output(&["check"]).contains("wait for it to finish"));
    assert!(
        output(&["repair", "--dry-run"])
            .contains("The database would go back to the backup from 20")
    );
    let done = output(&["repair"]);
    let day = backup.file_stem().unwrap().to_str().unwrap();
    let day = day.trim_start_matches("day-");
    let phrase = format!("The database went back to the backup from {day}, with 1 item:");
    assert!(done.contains(&phrase), "{done}");
    assert_eq!(home.json(&["repair"]).1["data"]["restored"], Value::Null);

    fs::remove_file(&database).unwrap();
    fs::write(home.library().join("thumbnails.db"), [9; 20_000]).unwrap();
    let (_, report) = home.json(&["repair"]);
    let thumbnails = report["data"]["thumbnails_backup"].as_str().unwrap();
    assert_eq!(fs::read(thumbnails).unwrap(), [9; 20_000]);

    Connection::open(home.library().join("thumbnails.db"))
        .and_then(|connection| {
            let insert_orphan = "INSERT INTO thumbnail VALUES (zeroblob(32), x'FFD8FF')";
            connection.execute(insert_orphan, [])
        })
        .unwrap();
    let done = output(&["repair"]);
    let phrase = "1 thumbnail without an original was kept";
    assert!(done.contains(phrase), "{done}");

    fs::remove_file(&database).unwrap();
    let (_, report) = home.json(&["repair", "--dry-run"]);
    let recovery = &report["data"]["restored"];
    assert_eq!(
        (&recovery["from"], &recovery["items"]),
        (&"copy".into(), &1.into())
    );
    fs::remove_dir_all(home.library().join("backups")).unwrap();
    let done = output(&["repair"]);
    assert!(done.contains("No backup can be opened"), "{done}");
}

#[test]
fn repair_refuses_an_open_library_and_check_does_not() {
    let home = Home::fresh();
    let _open = Library::open(home.library(), Author::screen("gallery")).unwrap();
    assert_eq!(home.json(&["check"]).0, 0);
    assert_eq!(home.json(&["status"]).1["data"]["in_use"], true);
    let (code, refusal) = home.json(&["repair"]);
    assert_eq!((code, &refusal["code"]), (4, &"library_in_use".into()));
    assert!(!refusal["error"]["next"].as_str().unwrap().is_empty());
}

#[test]
fn backup_and_restore_bring_the_lost_file_back() {
    let home = Home::fresh();
    let backup = home.root.path().join("backup");
    let destination = backup.to_str().unwrap();
    let (_, plan) = home.json(&["backup", destination, "--dry-run"]);
    assert_eq!(plan["data"]["files"], 1);
    assert!(!backup.exists());
    assert_eq!(home.json(&["backup", destination]).0, 0);
    let (code, occupied) = home.json(&["backup", destination]);
    assert_eq!((code, &occupied["code"]), (10, &"conflict".into()));
    fs::remove_dir_all(home.library().join("originals")).unwrap();
    let (_, plan) = home.json(&["restore", destination, "--dry-run"]);
    assert_eq!(plan["data"]["files"], 1);
    assert_eq!(home.json(&["check"]).0, 1);
    assert_eq!(home.json(&["restore", destination]).0, 0);
    assert_eq!(home.json(&["check"]).0, 0);
}

#[test]
fn rebuild_redoes_one_part_or_everything() {
    let home = Home::fresh();
    let (_, all) = home.json(&["rebuild"]);
    assert_eq!(all["data"]["indexed_items"], 1);
    assert_eq!(all["data"]["thumbnails"], 0);
    let (_, index) = home.json(&["rebuild", "index"]);
    assert_eq!(index["data"]["thumbnails"], Value::Null);
    assert_eq!(home.json(&["rebuild", "everything"]).0, 2);
}

#[test]
fn diagnose_reveals_nothing_about_the_person() {
    let home = Home::fresh();
    for arguments in [&["diagnose"][..], &["diagnose", "--json"]] {
        let output = text(&home.run(arguments).stdout);
        for secret in [
            "letter",
            "secret",
            "love",
            "diary",
            home.root.path().to_str().unwrap(),
        ] {
            assert!(!output.contains(secret), "{secret}: {output}");
        }
        assert!(output.contains("macOS") || output.contains("macos"));
    }
}

#[test]
fn diagnose_works_even_with_a_broken_database() {
    let home = Home::fresh();
    fs::write(home.library().join("rookery.db"), [7; 9000]).unwrap();
    let (code, report) = home.json(&["diagnose"]);
    assert_eq!(code, 0);
    assert_eq!(report["data"]["library"], Value::Null);
    assert_eq!(report["data"]["problems"][0]["code"], "database_damaged");
}

#[test]
fn sample_never_writes_over_anything() {
    let home = Home::fresh();
    let fresh = home.root.path().join("sample");
    let destination = fresh.to_str().unwrap();
    let (_, plan) = home.json(&["sample", destination, "--items", "30", "--dry-run"]);
    assert_eq!(
        (&plan["data"]["applied"], fresh.exists()),
        (&false.into(), false)
    );
    assert_eq!(home.json(&["sample", destination, "--items", "30"]).0, 0);
    let (_, status) = home.json(&["status", "--library", destination]);
    assert_eq!(status["data"]["items"], 30);
    assert_eq!(home.json(&["check", "--library", destination]).0, 0);
    assert_eq!(home.json(&["sample", destination]).0, 10);
    let own_library = home.library();
    assert_eq!(home.json(&["sample", own_library.to_str().unwrap()]).0, 10);
}

#[test]
fn without_a_library_the_failure_says_what_to_do() {
    let home = Home::fresh();
    let output = rookery(home.root.path(), &["status", "--json"])
        .output()
        .unwrap();
    let (code, failure) = read_json(&output);
    assert_eq!((code, &failure["code"]), (3, &"library_not_found".into()));
    let empty = home.root.path().join("nothing");
    let (code, _) = home.json(&["status", "--library", empty.to_str().unwrap()]);
    assert_eq!(code, 3);
    assert!(!empty.exists());
}

#[test]
fn wrong_usage_explains_without_touching_anything() {
    let home = Home::fresh();
    for wrong in [
        &["fly"][..],
        &["check", "--fast"],
        &["check", "extra"],
        &["backup"],
        &["sample", "/tmp/x", "--items", "many"],
        &["check", "--library"],
    ] {
        let output = home.run(wrong);
        assert_eq!(output.status.code(), Some(2), "{wrong:?}");
        assert!(output.stdout.is_empty(), "{wrong:?}");
        assert_eq!(text(&output.stderr).lines().count(), 2, "{wrong:?}");
    }
}

#[test]
fn every_help_has_an_example() {
    let home = Home::fresh();
    let general_help = text(&home.run(&["--help"]).stdout);
    for command in [
        "check", "status", "repair", "rebuild", "backup", "restore", "diagnose", "sample",
    ] {
        assert!(general_help.contains(command), "{command}");
        let help = home.run(&[command, "--help"]);
        assert_eq!(help.status.code(), Some(0));
        assert!(text(&help.stdout).contains(&format!("rookery {command}")));
        assert!(text(&help.stdout).contains("Examples"));
    }
}

#[test]
fn check_and_repair_say_why_a_file_could_not_be_read() {
    let home = Home::fresh();
    let reader = Reader::open(home.library()).unwrap();
    let item = reader.item_ids(&Query::default()).unwrap()[0];
    let original = reader.original_path(item).unwrap();
    drop(reader);
    fs::set_permissions(&original, Permissions::from_mode(0o000)).unwrap();
    let (code, checked) = home.json(&["check"]);
    let readable = text(&home.run(&["check"]).stdout);
    let (repair_code, repaired) = home.json(&["repair"]);
    let readable_repair = text(&home.run(&["repair"]).stdout);
    fs::set_permissions(&original, Permissions::from_mode(0o444)).unwrap();

    let problem = &checked["data"]["problems"][0];
    assert_eq!((code, &problem["code"]), (1, &"file_unreadable".into()));
    assert_eq!(problem["repairable"], false);
    assert_eq!(
        (repair_code, &repaired["data"]["applied"]),
        (1, &false.into())
    );
    assert_eq!(&repaired["data"]["unreadable"][0], problem);
    for output in [readable, readable_repair] {
        assert!(output.contains("Permission denied"), "{output}");
        assert!(!output.contains("rookery restore"), "{output}");
    }
    assert_eq!(home.json(&["check"]).0, 0);
}

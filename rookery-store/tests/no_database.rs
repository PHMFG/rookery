mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use common::{add_text, files, folder, open, text};
use rookery_store::{
    Author, CheckDepth, CheckReport, Effect, Error, Library, Problem, Reader, Recovery,
    RepairReport, check, repair, restore,
};
use rusqlite::Connection;
use tempfile::TempDir;

const SIGNS: [&str; 4] = ["arquivo", "copia", "documento", "miniaturas"];

fn report(root: &Path) -> Result<CheckReport, Error> {
    check(root, CheckDepth::Full, &|_, _| {})
}

fn run_repair(root: &Path) -> RepairReport {
    repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
    .expect("o conserto termina")
}

fn empty_out(root: &Path) {
    fs::write(root.join("rookery.db"), []).expect("o teste prepara o que precisa");
    fs::write(root.join("rookery.db-wal"), [7; 4_000]).expect("o teste prepara o que precisa");
}

fn delete(root: &Path) {
    fs::remove_file(root.join("rookery.db")).expect("o teste prepara o que precisa");
}

fn with_only(sign: &str) -> TempDir {
    let inside = folder();
    let root = inside.path();
    let mut library = open(root);
    library
        .create_folder("Viagem", None)
        .expect("o teste prepara o que precisa");
    match sign {
        "arquivo" => {
            add_text(&mut library, "a.txt", "um");
        }
        "copia" => {
            library
                .back_up_today()
                .expect("o teste prepara o que precisa");
        }
        "documento" => {
            let by_app = library.app_folder().expect("o teste prepara o que precisa");
            text(&by_app, "pagina.md", "texto");
        }
        _ => {}
    }
    drop(library);
    if sign != "miniaturas" {
        fs::remove_file(root.join("miniaturas.db")).expect("o teste prepara o que precisa");
    }
    inside
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut list: Vec<_> = files(root)
        .into_iter()
        .map(|path| {
            let content = fs::read(&path).expect("o teste prepara o que precisa");
            (path, content)
        })
        .collect();
    list.sort();
    list
}

#[test]
fn without_the_database_nothing_opens_or_writes_and_the_check_reports_it() {
    let mut failures = Vec::new();
    for (mode, lose) in [("vazio", empty_out as fn(&Path)), ("apagado", delete)] {
        for sign in SIGNS {
            let inside = with_only(sign);
            let root = inside.path();
            lose(root);
            let before = snapshot(root);
            let author = || Author::screen("teste");
            let replies = [
                ("abrir", Library::open(root, author()).err()),
                (
                    "abrir_ou_criar",
                    Library::open_or_create(root, author()).err(),
                ),
                ("leitor", Reader::open(root).err()),
            ];
            for (who, reply) in replies {
                if !matches!(reply, Some(Error::LostDatabase { .. })) {
                    failures.push(format!("{who}, {mode}, {sign}: {reply:?}"));
                }
            }
            let found = report(root).map(|report| report.problems);
            if !matches!(found.as_deref(), Ok([Problem::DamagedDatabase])) {
                failures.push(format!("exame, {mode}, {sign}: {found:?}"));
            }
            if snapshot(root) != before {
                failures.push(format!("escreveu, {mode}, {sign}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn an_unreadable_database_does_not_open_and_the_journal_stays_in_place() {
    let (inside, crash) = (folder(), folder());
    let root = crash.path();
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "um");
    for name in ["rookery.db-wal", "miniaturas.db"] {
        fs::copy(inside.path().join(name), root.join(name)).unwrap();
    }
    fs::write(root.join("rookery.db"), [3; 60_000]).unwrap();
    let before = snapshot(root);
    let author = || Author::screen("teste");
    let attempts = [
        ("leitor", Reader::open(root).is_ok()),
        ("abrir", Library::open(root, author()).is_ok()),
        (
            "abrir_ou_criar",
            Library::open_or_create(root, author()).is_ok(),
        ),
        ("exame", report(root).unwrap().is_ok()),
    ];
    assert!(attempts.iter().all(|(_, opened)| !opened), "{attempts:?}");
    let after = snapshot(root);
    for original in &before {
        assert!(after.contains(original), "mudou {}", original.0.display());
    }
}

#[test]
fn a_deleted_database_comes_back_from_the_backup_or_from_the_files() {
    for (sign, expected) in [("copia", "Viagem"), ("arquivo", "Recuperados")] {
        let inside = with_only(sign);
        delete(inside.path());
        let done = run_repair(inside.path());
        assert_eq!(done.backup, None, "não havia banco para guardar");
        let folders = Reader::open(inside.path()).unwrap().folders().unwrap();
        assert_eq!(folders[0].name, expected);
        assert!(report(inside.path()).unwrap().is_ok());
    }
}

#[test]
fn a_folder_that_was_never_a_library_does_not_become_a_lost_one() {
    let foreign = folder();
    let root = foreign.path();
    fs::create_dir(root.join("originais")).unwrap();
    text(&root.join("originais"), "casamento.txt", "importante");
    let before = snapshot(root);
    let author = || Author::screen("teste");
    assert!(matches!(
        Library::open(root, author()),
        Err(Error::LibraryNotFound { .. })
    ));
    assert!(matches!(
        Library::open_or_create(root, author()),
        Err(Error::FolderNotEmpty { .. })
    ));
    assert!(matches!(report(root), Err(Error::LibraryNotFound { .. })));
    let maintenance = Author::maintenance("teste");
    assert!(matches!(
        repair(root, maintenance, Effect::Apply, &|_, _| {}),
        Err(Error::LibraryNotFound { .. })
    ));
    assert_eq!(snapshot(root), before);
}

fn make_daily_backup(library: &Library, day: &str) -> PathBuf {
    let made = library
        .back_up_today()
        .expect("o teste prepara o que precisa")
        .expect("ainda não havia cópia de hoje");
    let destination = made.with_file_name(format!("dia-{day}.db"));
    fs::rename(made, &destination).expect("o teste prepara o que precisa");
    destination
}

fn restarted_empty() -> (TempDir, PathBuf) {
    let (inside, new) = (with_only("nenhum"), folder());
    let backup = make_daily_backup(&open(inside.path()), "2026-11-30");
    drop(open(new.path()));
    fs::copy(
        new.path().join("rookery.db"),
        inside.path().join("rookery.db"),
    )
    .expect("o teste prepara o que precisa");
    (inside, backup)
}

#[test]
fn the_daily_backup_of_a_new_database_does_not_delete_the_old_library_backups() {
    let (inside, old) = restarted_empty();
    let library = open(inside.path());
    for day in 1..=9 {
        make_daily_backup(&library, &format!("2026-12-0{day}"));
    }
    library.back_up_today().unwrap();
    assert!(old.is_file(), "a cópia com a organização foi apagada");
    let from_new_database = files(&inside.path().join("copias")).len() - 1;
    assert_eq!(from_new_database, 7);
}

#[test]
fn the_check_warns_that_the_library_restarted_empty_and_repair_brings_the_old_one_back() {
    let (inside, old) = restarted_empty();
    let root = inside.path();
    open(root).back_up_today().unwrap();
    let matches = report(root).unwrap().problems;
    let [Problem::RestartedEmpty { backup }] = &matches[..] else {
        panic!("{matches:?}");
    };
    assert_eq!((&backup.path, backup.items), (&old, 0));
    let done = run_repair(root);
    assert_eq!(done.recovery, Some(Recovery::CopyOutcome(backup.clone())));
    assert!(
        done.backup.unwrap().is_file(),
        "o banco vazio fica guardado"
    );
    assert!(report(root).unwrap().is_ok());
    let folders = Reader::open(root).unwrap().folders().unwrap();
    assert_eq!(folders[0].name, "Viagem");
}

#[test]
fn emptying_on_purpose_or_starting_over_with_new_things_raises_no_warning() {
    let emptied = with_only("nenhum");
    let mut library = open(emptied.path());
    make_daily_backup(&library, "2026-11-30");
    let trip = library.reader().unwrap().folders().unwrap()[0].id;
    library.delete_folder(trip).unwrap();
    drop(library);
    assert!(report(emptied.path()).unwrap().is_ok());

    let (inside, _) = restarted_empty();
    open(inside.path()).create_folder("Nova", None).unwrap();
    assert!(report(inside.path()).unwrap().is_ok());
}

#[test]
fn a_full_backup_restores_into_a_library_with_no_database() {
    let (inside, outside) = (with_only("arquivo"), folder());
    let backup = outside.path().join("copia");
    open(inside.path()).back_up_to(&backup, &|_, _| {}).unwrap();
    delete(inside.path());
    restore(inside.path(), &backup, Effect::Apply, &|_, _| {}).unwrap();
    let reader = Reader::open(inside.path()).unwrap();
    assert_eq!(reader.total().unwrap(), 1);
    assert_eq!(reader.folders().unwrap()[0].name, "Viagem");
}

#[test]
fn a_backup_of_another_library_is_found_even_with_new_things_in_the_database() {
    let (inside, old) = restarted_empty();
    let mut library = open(inside.path());
    add_text(&mut library, "novo.txt", "novo");
    make_daily_backup(&library, "2026-12-01");
    let reader = library.reader().unwrap();
    let found = reader.backup_from_another_library().unwrap().unwrap();
    assert_eq!((found.path, found.items), (old.clone(), 0));

    let created_at = fs::metadata(&old).unwrap().modified().unwrap();
    let since = created_at.duration_since(UNIX_EPOCH).unwrap();
    assert_eq!(u128::try_from(found.created_at).unwrap(), since.as_millis());

    fs::write(&old, [3; 60_000]).unwrap();
    assert_eq!(reader.backup_from_another_library().unwrap(), None);
}

fn folder_names(root: &Path) -> Vec<String> {
    let folders = Reader::open(root).and_then(|reader| reader.folders());
    let folders = folders.expect("a biblioteca abre");
    folders.into_iter().map(|folder| folder.name).collect()
}

#[test]
fn repair_skips_empty_backups_and_goes_back_to_the_one_with_content() {
    let (has_backup_of_empty, good) = restarted_empty();
    open(has_backup_of_empty.path()).back_up_today().unwrap();
    let (already_repaired, other_good) = restarted_empty();
    run_repair(already_repaired.path());
    for (lost, good) in [(has_backup_of_empty, good), (already_repaired, other_good)] {
        empty_out(lost.path());
        let recovery = run_repair(lost.path()).recovery;
        let Some(Recovery::CopyOutcome(backup)) = recovery else {
            panic!("{recovery:?}");
        };
        assert_eq!(backup.path, good);
        assert_eq!(folder_names(lost.path()), ["Viagem"]);
        assert!(report(lost.path()).unwrap().is_ok());
    }
}

#[test]
fn a_repair_with_no_backup_with_content_says_the_organization_did_not_come_back() {
    let inside = folder();
    let mut library = open(inside.path());
    let empty = library.back_up_today().unwrap().unwrap();
    add_text(&mut library, "a.txt", "um");
    drop(library);
    delete(inside.path());
    let done = run_repair(inside.path());
    assert_eq!(done.recovery, Some(Recovery::EmptyBackup(empty)));
    assert_eq!(folder_names(inside.path()), ["Recuperados"]);

    let without_backup = with_only("arquivo");
    delete(without_backup.path());
    assert_eq!(
        run_repair(without_backup.path()).recovery,
        Some(Recovery::NewDatabase)
    );
}

#[test]
fn app_data_is_content_in_the_database_and_in_the_backup() {
    let (inside, _) = restarted_empty();
    let mut library = open(inside.path());
    library.set_data("paginas", b"escrito hoje").unwrap();
    drop(library);
    assert!(report(inside.path()).unwrap().is_ok());

    let (old, new) = (folder(), folder());
    let mut library = open(old.path());
    library.set_data("paginas", b"antigo").unwrap();
    library.back_up_today().unwrap();
    drop((library, open(new.path())));
    let database = |root: &TempDir| root.path().join("rookery.db");
    fs::copy(database(&new), database(&old)).unwrap();
    assert!(!report(old.path()).unwrap().is_ok());
}

#[test]
fn daily_backup_keeps_the_last_one_with_content_when_the_new_ones_are_empty() {
    let inside = with_only("nenhum");
    let mut library = open(inside.path());
    let full = make_daily_backup(&library, "2026-11-30");
    let trip = library.reader().unwrap().folders().unwrap()[0].id;
    library.delete_folder(trip).unwrap();
    drop(library);
    let database = Connection::open(inside.path().join("rookery.db")).unwrap();
    database.execute("DELETE FROM pasta", []).unwrap();
    let library = open(inside.path());
    for day in 1..=9 {
        make_daily_backup(&library, &format!("2026-12-0{day}"));
    }
    library.back_up_today().unwrap();
    assert!(full.is_file(), "a última cópia com conteúdo foi apagada");
    assert_eq!(files(&inside.path().join("copias")).len(), 8);
}

#[test]
fn a_database_busy_for_a_few_seconds_opens_when_the_other_releases_it() {
    let inside = with_only("arquivo");
    let path = inside.path().join("rookery.db");
    let (notify, ready) = mpsc::channel();
    let other_program = thread::spawn(move || {
        let connection = Connection::open(path).unwrap();
        connection
            .execute_batch(
                "PRAGMA locking_mode = EXCLUSIVE; BEGIN IMMEDIATE;
                 CREATE TABLE passageira (a); ROLLBACK; BEGIN EXCLUSIVE;",
            )
            .unwrap();
        notify.send(()).unwrap();
        thread::sleep(Duration::from_secs(4));
    });
    ready.recv().unwrap();
    let reply = Library::open(inside.path(), Author::screen("teste")).map(drop);
    other_program.join().unwrap();
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn restore_keeps_the_unreadable_database_and_journal_as_they_were() {
    let (old, inside, outside) = (with_only("arquivo"), folder(), folder());
    let (root, backup) = (inside.path(), outside.path().join("copia"));
    let mut library = open(old.path());
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    add_text(&mut library, "b.txt", "dois");
    for name in ["rookery.db-wal", "miniaturas.db"] {
        fs::copy(old.path().join(name), root.join(name)).unwrap();
    }
    let journal = fs::read(root.join("rookery.db-wal")).unwrap();
    let unreadable = vec![3; 60_000];
    fs::write(root.join("rookery.db"), &unreadable).unwrap();
    restore(root, &backup, Effect::Apply, &|_, _| {}).unwrap();
    let kept_files: Vec<Vec<u8>> = files(&root.join("copias"))
        .iter()
        .map(|path| fs::read(path).unwrap())
        .collect();
    assert!(
        kept_files.contains(&unreadable),
        "o banco não ficou guardado"
    );
    assert!(kept_files.contains(&journal), "o diário não ficou guardado");
}

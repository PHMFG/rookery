mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use common::{add_text, files, folder, image, open, text};
use rookery_store::{
    Author, CheckDepth, Effect, Error, ItemId, Library, Problem, Reader, RepairReport, check,
    in_use, repair, restore,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn run_repair(root: &Path) -> Result<RepairReport, Error> {
    repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
}

fn problems(root: &Path) -> Vec<Problem> {
    check(root, CheckDepth::Full, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problems
}

fn corrupt(path: &Path, content: &str) {
    fs::set_permissions(path, Permissions::from_mode(0o644))
        .expect("o teste prepara o que precisa");
    fs::write(path, content).expect("o teste prepara o que precisa");
}

fn organized(root: &Path) -> ItemId {
    let mut library = open(root);
    let item = add_text(&mut library, "a.txt", "um");
    library
        .add_tags(&[item], &["céu"])
        .expect("o teste prepara o que precisa");
    item
}

#[test]
fn a_corrupted_search_index_does_not_lose_the_organization() {
    let inside = folder();
    let item = organized(inside.path());
    Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .execute_batch("UPDATE busca_data SET block = x'00112233' WHERE id > 10")
        .unwrap();
    let found = problems(inside.path());
    let done = run_repair(inside.path());
    let details = Reader::open(inside.path()).unwrap().details(item);
    assert!(
        details
            .as_ref()
            .is_ok_and(|details| details.tags == ["céu"]),
        "o exame disse {found:?}, o conserto {done:?}, e a ficha ficou {details:?}"
    );
}

#[test]
fn an_empty_database_does_not_become_a_new_library_on_open() {
    let inside = folder();
    organized(inside.path());
    fs::write(inside.path().join("rookery.db"), []).unwrap();
    let reply = Library::open(inside.path(), Author::screen("teste"))
        .map(|library| library.reader().unwrap().total().unwrap());
    assert!(reply.is_err(), "abriu com {reply:?} itens");
}

#[test]
fn an_empty_database_comes_back_from_the_daily_backup() {
    let inside = folder();
    let item = organized(inside.path());
    open(inside.path()).back_up_today().unwrap();
    fs::write(inside.path().join("rookery.db"), []).unwrap();
    let found = problems(inside.path());
    let done = run_repair(inside.path());
    let details = Reader::open(inside.path()).unwrap().details(item);
    assert!(
        details
            .as_ref()
            .is_ok_and(|details| details.tags == ["céu"]),
        "o exame disse {found:?}, o conserto {done:?}, e a ficha ficou {details:?}"
    );
}

#[test]
fn a_damaged_database_is_set_aside_with_what_was_still_in_the_journal() {
    let (inside, outside) = (folder(), folder());
    let mut opened = open(inside.path());
    let item = add_text(&mut opened, "a.txt", "um");
    opened.back_up_today().unwrap();
    opened
        .set_note(item, "nota escrita depois da cópia")
        .unwrap();
    let crash = outside.path().join("queda");
    copy_folder(inside.path(), &crash);
    let journal = fs::read(crash.join("rookery.db-wal")).unwrap();
    assert!(!journal.is_empty());
    fs::write(crash.join("rookery.db"), [3; 60_000]).unwrap();
    run_repair(&crash).unwrap();
    let leftover = files(&crash.join("copias"))
        .into_iter()
        .any(|path| fs::read(path).unwrap() == journal);
    assert!(
        leftover,
        "o diário com as últimas mudanças foi apagado sem cópia: {:?}",
        files(&crash.join("copias"))
    );
}

fn make_database_unreadable(root: &Path) {
    fs::write(root.join("rookery.db"), [3; 60_000]).expect("o teste prepara o que precisa");
}

fn with_photo() -> TempDir {
    let (inside, outside) = (folder(), folder());
    open(inside.path())
        .add(&image(outside.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa");
    inside
}

fn thumbnail_count(root: &Path) -> u32 {
    Connection::open(root.join("miniaturas.db"))
        .and_then(|connection| {
            connection.query_row("SELECT count(*) FROM miniatura", [], |row| row.get(0))
        })
        .expect("as miniaturas podem ser lidas")
}

#[test]
fn a_damaged_database_and_damaged_thumbnails_are_repaired_in_one_go() {
    for (location, bytes) in [("no cabeçalho", 0), ("no meio", 4_096)] {
        let inside = with_photo();
        let root = inside.path();
        make_database_unreadable(root);
        let thumbnails = root.join("miniaturas.db");
        let mut content = fs::read(&thumbnails).unwrap();
        content[bytes..].fill(9);
        fs::write(&thumbnails, content).unwrap();
        let done = run_repair(root);
        assert!(done.is_ok(), "{location}: {done:?}");
        assert_eq!(problems(root), [], "{location}");
        assert_eq!(thumbnail_count(root), 1, "{location}");
    }
}

#[test]
fn database_repair_does_not_rebuild_intact_thumbnails() {
    let inside = with_photo();
    let root = inside.path();
    open(root).back_up_today().unwrap();
    let run_sql = |sql: &str| {
        Connection::open(root.join("miniaturas.db"))
            .unwrap()
            .execute(sql, [])
            .unwrap()
    };
    run_sql("UPDATE miniatura SET dados = x'0102'");
    make_database_unreadable(root);
    run_repair(root).unwrap();
    assert_eq!(run_sql("DELETE FROM miniatura WHERE dados = x'0102'"), 1);
}

fn copy_folder(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("o teste prepara o que precisa");
    for entry in fs::read_dir(from).expect("o teste prepara o que precisa") {
        let source = entry.expect("o teste prepara o que precisa").path();
        let destination = to.join(source.file_name().expect("o teste prepara o que precisa"));
        if source.is_dir() {
            copy_folder(&source, &destination);
        } else {
            fs::copy(&source, &destination).expect("o teste prepara o que precisa");
        }
    }
}

#[test]
fn a_damaged_database_repair_that_fails_midway_does_not_swap_the_database() {
    let inside = folder();
    organized(inside.path());
    open(inside.path()).back_up_today().unwrap();
    let closed = text(&inside.path().join("originais"), "fechado.txt", "fechado");
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let garbage = vec![3; 60_000];
    fs::write(inside.path().join("rookery.db"), &garbage).unwrap();
    let reply = run_repair(inside.path());
    let now = fs::read(inside.path().join("rookery.db")).unwrap();
    assert!(
        reply.is_ok() || now == garbage,
        "falhou com {reply:?} e mesmo assim trocou o banco"
    );
}

#[test]
fn restore_replaces_the_altered_original_with_the_backup_one() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "conteúdo certo");
    let original = library.original_path(item).unwrap();
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    corrupt(&original, "conteúdo ruim!");
    let reply = restore(inside.path(), &backup, Effect::Apply, &|_, _| {});
    assert_eq!(
        fs::read_to_string(original).unwrap(),
        "conteúdo certo",
        "{reply:?} {:?}",
        problems(inside.path())
    );
}

#[test]
fn restoring_from_itself_does_not_delete_app_data() {
    let inside = folder();
    organized(inside.path());
    let settings = open(inside.path())
        .app_folder()
        .unwrap()
        .join("ajustes.json");
    fs::write(&settings, "tudo o que o app sabe").unwrap();
    let reply = restore(inside.path(), inside.path(), Effect::Apply, &|_, _| {});
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "tudo o que o app sabe",
        "{reply:?}"
    );
}

#[test]
fn a_failed_restore_leaves_app_data_as_it_was() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    organized(inside.path());
    let library = open(inside.path());
    let settings = library.app_folder().unwrap().join("ajustes.json");
    fs::write(&settings, "antigo").unwrap();
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    fs::write(&settings, "novo").unwrap();
    let _ = fs::remove_dir_all(inside.path().join("copias"));
    fs::write(inside.path().join("copias"), "não é uma pasta").unwrap();
    let reply = restore(inside.path(), &backup, Effect::Apply, &|_, _| {});
    assert!(reply.is_err());
    assert_eq!(fs::read_to_string(&settings).unwrap(), "novo", "{reply:?}");
}

#[test]
fn restore_also_keeps_the_app_data_it_is_about_to_replace() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    organized(inside.path());
    let library = open(inside.path());
    let settings = library.app_folder().unwrap().join("pagina.md");
    fs::write(&settings, "antigo").unwrap();
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    fs::write(&settings, "a página escrita depois da cópia").unwrap();
    restore(inside.path(), &backup, Effect::Apply, &|_, _| {}).unwrap();
    let leftover = files(inside.path())
        .into_iter()
        .any(|path| fs::read(path).unwrap() == "a página escrita depois da cópia".as_bytes());
    assert!(leftover, "a página nova sumiu sem nenhuma cópia");
}

#[test]
fn restoring_a_daily_database_says_how_many_originals_are_missing() {
    let inside = folder();
    let item = organized(inside.path());
    let mut library = open(inside.path());
    let day = library.back_up_today().unwrap().unwrap();
    library.move_to_trash(&[item]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    drop(library);
    let copied = restore(inside.path(), &day, Effect::Apply, &|_, _| {}).unwrap();
    assert_eq!(copied.missing, 1, "{copied:?}");
}

#[test]
fn an_open_watcher_counts_as_library_in_use() {
    let inside = folder();
    organized(inside.path());
    let reader = Reader::open(inside.path()).unwrap();
    let watcher = reader.watcher().unwrap();
    drop(reader);
    assert!(in_use(inside.path()));
    drop(watcher);
}

#[test]
fn preparing_in_progress_counts_as_library_in_use() {
    let (inside, outside) = (folder(), folder());
    organized(inside.path());
    let source = outside.path().join("grande.bin");
    fs::write(&source, vec![7; 60_000_000]).unwrap();
    let (root, source) = (inside.path(), &source);
    let reply = std::thread::scope(|rows| {
        let import = rows.spawn(move || (0..20).find_map(|_| Library::prepare(root, source).err()));
        while !import.is_finished() {
            let _ = run_repair(root);
        }
        import.join().unwrap()
    });
    assert!(reply.is_none(), "{reply:?}");
}

#[test]
fn a_daily_backup_requested_by_two_apps_at_once_succeeds_in_both() {
    let inside = folder();
    let mut library = open(inside.path());
    for number in 0..200 {
        let item = add_text(&mut library, "a.txt", &number.to_string());
        library.set_note(item, &"texto ".repeat(2_000)).unwrap();
    }
    drop(library);
    let failures: Vec<String> = (0..20)
        .flat_map(|_| {
            for backup in files(&inside.path().join("copias")) {
                fs::remove_file(backup).unwrap();
            }
            let apps = [open(inside.path()), open(inside.path())];
            std::thread::scope(|rows| {
                apps.map(|app| rows.spawn(move || app.back_up_today().err()))
                    .map(|row| row.join().unwrap())
            })
        })
        .flatten()
        .map(|error| error.to_string())
        .collect();
    assert!(
        failures.is_empty(),
        "{} de 40: {}",
        failures.len(),
        failures[0]
    );
}

#[test]
fn a_daily_backup_contested_by_two_apps_stays_whole() {
    let inside = folder();
    let mut library = open(inside.path());
    for number in 0..300 {
        let item = add_text(&mut library, "a.txt", &number.to_string());
        library.set_note(item, &"texto ".repeat(3_000)).unwrap();
    }
    drop(library);
    for round in 0..25 {
        for backup in files(&inside.path().join("copias")) {
            fs::remove_file(backup).unwrap();
        }
        let apps: Vec<_> = (0..3).map(|_| open(inside.path())).collect();
        let replies: Vec<_> = std::thread::scope(|rows| {
            let tasks: Vec<_> = apps
                .into_iter()
                .enumerate()
                .map(|(number, app)| {
                    rows.spawn(move || {
                        std::thread::sleep(Duration::from_micros(700 * number as u64 * round));
                        app.back_up_today()
                    })
                })
                .collect();
            tasks.into_iter().map(|task| task.join().unwrap()).collect()
        });
        for backup in replies.iter().flatten().flatten() {
            let connection = Connection::open(backup).unwrap();
            let whole: Result<String, _> =
                connection.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0));
            let items: Result<u32, _> =
                connection.query_row("SELECT count(*) FROM item", [], |row| row.get(0));
            assert!(
                whole.as_deref() == Ok("ok") && items == Ok(300),
                "rodada {round}: {whole:?} {items:?} {replies:?}"
            );
        }
    }
}

#[test]
fn whoever_follows_the_changes_notices_the_library_was_restored() {
    let inside = folder();
    let item = organized(inside.path());
    let mut library = open(inside.path());
    let day = library.back_up_today().unwrap().unwrap();
    for number in 0..5 {
        library.rename(item, &format!("nome {number}")).unwrap();
    }
    let seen = library.reader().unwrap().last_change().unwrap();
    drop(library);
    restore(inside.path(), &day, Effect::Apply, &|_, _| {}).unwrap();
    let mut library = open(inside.path());
    library.rename(item, "nome depois de restaurar").unwrap();
    let changes = library.reader().unwrap().changes_since(seen).unwrap();
    assert!(!changes.is_empty(), "o app nunca fica sabendo do nome novo");
}

#[test]
fn a_full_backup_that_failed_midway_can_be_requested_again() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "um");
    let item = add_text(&mut library, "b.txt", "dois");
    let original = library.original_path(item).unwrap();
    fs::set_permissions(&original, Permissions::from_mode(0o000)).unwrap();
    let first = library.back_up_to(&backup, &|_, _| {});
    assert!(first.is_err());
    fs::set_permissions(&original, Permissions::from_mode(0o444)).unwrap();
    let second = library.back_up_to(&backup, &|_, _| {});
    assert!(second.is_ok(), "{first:?}\n{second:?}");
}

#[test]
fn a_half_done_full_backup_does_not_pass_as_complete() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    let mut library = open(inside.path());
    let item = add_text(&mut library, "b.txt", "dois");
    let original = library.original_path(item).unwrap();
    fs::set_permissions(&original, Permissions::from_mode(0o000)).unwrap();
    assert!(library.back_up_to(&backup, &|_, _| {}).is_err());
    let reply = Reader::open(&backup).map(|reader| reader.total().unwrap());
    assert!(reply.is_err(), "abriu com {reply:?} itens");
}

#[test]
fn restore_works_when_the_current_database_is_damaged() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("copia");
    let mut library = open(inside.path());
    for number in 0..60 {
        add_text(&mut library, "a.txt", &format!("conteúdo {number}"));
    }
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    let database = inside.path().join("rookery.db");
    let mut data = fs::read(&database).unwrap();
    for byte in data.iter_mut().skip(4096) {
        *byte = 7;
    }
    fs::write(&database, data).unwrap();
    let reply = restore(inside.path(), &backup, Effect::Apply, &|_, _| {});
    let items = Reader::open(inside.path()).and_then(|reader| reader.total());
    assert!(
        reply.is_ok() && matches!(items, Ok(60)),
        "{reply:?}, {items:?}"
    );
}

#[test]
fn a_database_busy_with_another_program_is_not_reported_as_damaged() {
    let inside = folder();
    let mut library = open(inside.path());
    library.back_up_today().unwrap();
    let item = add_text(&mut library, "depois da cópia.txt", "novo");
    drop(library);
    let other_program = Connection::open(inside.path().join("rookery.db")).unwrap();
    other_program
        .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN IMMEDIATE;")
        .unwrap();
    let reply = repair(
        inside.path(),
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    );
    let _ = other_program.execute_batch("ROLLBACK");
    drop(other_program);
    let details = Reader::open(inside.path()).and_then(|reader| reader.details(item));
    assert!(
        details
            .as_ref()
            .is_ok_and(|details| details.name == "depois da cópia.txt"),
        "{reply:?}\n{details:?}"
    );
}

fn without_read_permission<T>(path: &Path, run: impl FnOnce() -> T) -> T {
    let before = fs::metadata(path)
        .expect("o teste prepara o que precisa")
        .permissions();
    fs::set_permissions(path, Permissions::from_mode(0o000))
        .expect("o teste prepara o que precisa");
    let reply = run();
    fs::set_permissions(path, before).expect("o teste prepara o que precisa");
    reply
}

fn while_another_program_uses<T>(path: &Path, run: impl FnOnce() -> T) -> T {
    let other_program = Connection::open(path).expect("o teste prepara o que precisa");
    other_program
        .execute_batch(
            "PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE;
             UPDATE miniatura SET dados = dados; COMMIT;",
        )
        .expect("o teste prepara o que precisa");
    let reply = run();
    drop(other_program);
    reply
}

fn set_aside_files(root: &Path) -> Vec<PathBuf> {
    let mut backups = files(&root.join("copias"));
    backups.sort();
    backups
}

#[test]
fn thumbnails_that_cannot_be_read_right_now_are_not_damaged() {
    for bad_database in [true, false] {
        let inside = with_photo();
        let root = inside.path();
        open(root).back_up_today().unwrap();
        if bad_database {
            make_database_unreadable(root);
        }
        let thumbnails = root.join("miniaturas.db");
        let database = fs::read(root.join("rookery.db")).unwrap();
        let backups = set_aside_files(root);
        let busy = while_another_program_uses(&thumbnails, || run_repair(root).map(drop));
        assert!(matches!(busy, Err(Error::LibraryInUse)), "{busy:?}");
        let forbidden = without_read_permission(&thumbnails, || run_repair(root).map(drop));
        assert!(
            matches!(forbidden, Err(Error::File { .. })),
            "{forbidden:?}"
        );
        assert_eq!(thumbnail_count(root), 1);
        assert!(fs::read(root.join("rookery.db")).unwrap() == database);
        assert_eq!(set_aside_files(root), backups);
        if !bad_database {
            let report = || check(root, CheckDepth::Full, &|_, _| {}).map(drop);
            assert!(without_read_permission(&thumbnails, report).is_err());
        }
        run_repair(root).unwrap();
        assert_eq!(problems(root), []);
    }
}

#[test]
fn opening_does_not_delete_thumbnails_that_cannot_be_read_right_now() {
    let inside = with_photo();
    let root = inside.path().to_path_buf();
    let thumbnails = root.join("miniaturas.db");
    let enter = || Library::open(&root, Author::screen("teste")).map(drop);
    let forbidden = without_read_permission(&thumbnails, enter);
    assert!(
        matches!(forbidden, Err(Error::File { .. })),
        "{forbidden:?}"
    );
    assert_eq!(thumbnail_count(&root), 1);

    let (notify, ready) = mpsc::channel();
    let other_program = thread::spawn(move || {
        while_another_program_uses(&thumbnails, || {
            notify.send(()).unwrap();
            thread::sleep(Duration::from_secs(6));
        });
    });
    ready.recv().unwrap();
    let busy = enter();
    other_program.join().unwrap();
    assert!(busy.is_ok(), "{busy:?}");
    assert_eq!(thumbnail_count(&root), 1);
}

#[test]
fn damaged_thumbnails_are_set_aside_when_an_original_is_missing() {
    for (missing, expected) in [(true, 1), (false, 0)] {
        let inside = with_photo();
        let root = inside.path();
        if missing {
            fs::remove_dir_all(root.join("originais")).unwrap();
        }
        let garbage = vec![9; 20_000];
        fs::write(root.join("miniaturas.db"), &garbage).unwrap();
        run_repair(root).unwrap();
        let aside = set_aside_files(root)
            .iter()
            .filter(|backup| fs::read(backup).unwrap() == garbage)
            .count();
        assert_eq!(aside, expected, "falta um original: {missing}");
    }
}

#[test]
fn a_backup_that_cannot_be_read_right_now_stops_the_repair() {
    let inside = with_photo();
    let root = inside.path();
    let backup = open(root).back_up_today().unwrap().unwrap();
    make_database_unreadable(root);
    let reply = without_read_permission(&backup, || run_repair(root).map(drop));
    assert!(matches!(reply, Err(Error::File { .. })), "{reply:?}");
    assert_eq!(set_aside_files(root), [backup]);
    assert_eq!(run_repair(root).unwrap().check.problems.len(), 1);
}

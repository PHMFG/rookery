mod common;

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use common::{add_text, folder, open_as, text};
use rookery_store::{
    Author, CheckDepth, Effect, Error, ItemId, Library, Place, Problem, Query, Reader, check,
    repair, restore,
};
use rusqlite::Connection;

const DURATION: Duration = Duration::from_secs(8);
const ROLE: &str = "ROOKERY_PAPEL";
const FOLDER: &str = "ROOKERY_PASTA_DA_CORRIDA";

fn problems(root: &Path) -> Vec<Problem> {
    check(root, CheckDepth::Full, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problems
}

fn all(reader: &Reader) -> Vec<ItemId> {
    [Place::Library, Place::Trash]
        .into_iter()
        .flat_map(|place| {
            let query = Query {
                place,
                ..Query::default()
            };
            reader
                .item_ids(&query)
                .expect("o teste prepara o que precisa")
        })
        .collect()
}

#[test]
fn adding_deleting_emptying_and_backing_up_at_once_loses_no_original() {
    let (outside, inside, backups) = (folder(), folder(), folder());
    let sources: Vec<PathBuf> = ["a.txt", "a.md", "b.txt", "c.txt", "c.jpg"]
        .iter()
        .map(|name| text(outside.path(), name, &name[..1].repeat(3_000)))
        .collect();
    let failures = Mutex::new(Vec::<String>::new());
    let (added_items, refused, cleanups, copied) = Default::default();
    let count_one = |counter: &AtomicUsize| counter.fetch_add(1, Ordering::Relaxed);
    drop(open_as(inside.path(), Author::screen("primeiro")));
    let end = Instant::now() + DURATION;
    thread::scope(|scope| {
        for app in 0..4 {
            let (sources, failures, added_items, refused) =
                (&sources, &failures, &added_items, &refused);
            let root = inside.path();
            scope.spawn(move || {
                let mut library = open_as(root, Author::screen(format!("app {app}")));
                for number in 0.. {
                    if Instant::now() > end {
                        return;
                    }
                    match library.add(&sources[(number + app) % sources.len()]) {
                        Ok(added) => {
                            count_one(added_items);
                            let original = library.original_path(added.item());
                            if original.as_ref().is_ok_and(|original| !original.is_file()) {
                                failures
                                    .lock()
                                    .unwrap()
                                    .push(format!("guardou e o arquivo não está lá: {original:?}"));
                            }
                            let _ = library.move_to_trash(&[added.item()]);
                        }
                        Err(Error::MissingOriginal) => {
                            count_one(refused);
                        }
                        Err(error) => failures.lock().unwrap().push(format!("guardar: {error:?}")),
                    }
                }
            });
        }
        scope.spawn(|| {
            let mut library = open_as(inside.path(), Author::screen("faxina"));
            while Instant::now() < end {
                match library.empty_trash(Duration::ZERO) {
                    Ok(_) => count_one(&cleanups),
                    Err(error) => {
                        failures
                            .lock()
                            .unwrap()
                            .push(format!("esvaziar: {error:?}"));
                        0
                    }
                };
            }
        });
        scope.spawn(|| {
            let library = open_as(inside.path(), Author::screen("cópia"));
            for number in 0.. {
                if Instant::now() > end {
                    return;
                }
                let destination = backups.path().join(number.to_string());
                match library.back_up_to(&destination, &|_, _| {}) {
                    Ok(_) => count_one(&copied),
                    Err(error) => {
                        failures.lock().unwrap().push(format!("copiar: {error:?}"));
                        0
                    }
                };
            }
        });
    });
    println!(
        "{added_items:?} guardados, {refused:?} recusados, {cleanups:?} limpezas, {copied:?} cópias"
    );
    let reader = Reader::open(inside.path()).unwrap();
    for item in all(&reader) {
        assert!(reader.original_path(item).unwrap().is_file());
    }
    let failures = failures.into_inner().unwrap();
    assert!(
        failures.is_empty(),
        "{} falhas: {:?}",
        failures.len(),
        &failures[..failures.len().min(5)]
    );
}

#[test]
fn repairing_while_apps_open_and_close_loses_nothing() {
    let (outside, inside) = (folder(), folder());
    add_text(
        &mut open_as(inside.path(), Author::screen("primeiro")),
        "a.txt",
        "um",
    );
    let end = Instant::now() + DURATION;
    let added_items = Mutex::new(Vec::<ItemId>::new());
    let (repairs, busy_count) = (AtomicUsize::new(0), AtomicUsize::new(0));
    thread::scope(|scope| {
        for app in 0..3 {
            let (root, outside, added_items) = (inside.path(), outside.path(), &added_items);
            scope.spawn(move || {
                for number in 0.. {
                    if Instant::now() > end {
                        return;
                    }
                    let name = format!("{app}-{number}.txt");
                    let source = text(outside, &name, &name.repeat(500));
                    let mut library = open_as(root, Author::screen(format!("app {app}")));
                    let item = library.add(&source).unwrap().item();
                    library.add_tags(&[item], &["presente"]).unwrap();
                    added_items.lock().unwrap().push(item);
                    drop(library);
                    thread::sleep(Duration::from_millis(3));
                }
            });
        }
        scope.spawn(|| {
            while Instant::now() < end {
                text(&inside.path().join("originais"), "largado.txt", "largado");
                match repair(
                    inside.path(),
                    Author::maintenance("rookery"),
                    Effect::Apply,
                    &|_, _| {},
                ) {
                    Ok(_) => repairs.fetch_add(1, Ordering::Relaxed),
                    Err(Error::LibraryInUse) => busy_count.fetch_add(1, Ordering::Relaxed),
                    Err(error) => panic!("{error:?}"),
                };
                thread::sleep(Duration::from_micros(200));
            }
        });
    });
    println!("{repairs:?} consertos, {busy_count:?} recusas");
    let reader = Reader::open(inside.path()).unwrap();
    for item in added_items.into_inner().unwrap() {
        let details = reader.details(item).unwrap();
        assert!(details.original.is_file());
        assert_eq!(details.tags, ["presente"]);
    }
}

fn run_role(root: &Path, role: &str) {
    let database = root.join("biblioteca");
    let backup = root.join("copia");
    match role {
        "limpar" => {
            let mut library = open_as(&database, Author::screen("filho"));
            let mut number = 0_u32;
            loop {
                let content = format!("repetido {}", number % 3).repeat(3_000);
                let source = text(root, "origem.txt", &content);
                let item = library
                    .add(&source)
                    .expect("o teste prepara o que precisa")
                    .item();
                let other = library
                    .add(&source)
                    .expect("o teste prepara o que precisa")
                    .item();
                let new = text(root, "novo.txt", &format!("versão {number}").repeat(3_000));
                let new = Library::prepare(&database, &new).expect("o teste prepara o que precisa");
                library
                    .replace_content(other, &new)
                    .expect("o teste prepara o que precisa");
                library
                    .move_to_trash(&[item, other])
                    .expect("o teste prepara o que precisa");
                if number.is_multiple_of(2) {
                    library
                        .empty_trash(Duration::ZERO)
                        .expect("o teste prepara o que precisa");
                }
                number += 1;
            }
        }
        "consertar" => loop {
            for number in 0..3 {
                text(
                    &database.join("originais"),
                    &format!("largado {number}.txt"),
                    &format!("largado {number}").repeat(2_000),
                );
            }
            let _ = repair(
                &database,
                Author::maintenance("rookery"),
                Effect::Apply,
                &|_, _| {},
            );
        },
        "restaurar" => loop {
            let _ = restore(&database, &backup, Effect::Apply, &|_, _| {});
        },
        other => unreachable!("{other}"),
    }
}

#[test]
fn race_child() {
    if let (Some(root), Ok(role)) = (env::var_os(FOLDER), env::var(ROLE)) {
        run_role(Path::new(&root), &role);
    }
}

fn kill_after(root: &Path, role: &str, after: Duration) {
    let mut child = Command::new(env::current_exe().expect("o teste prepara o que precisa"))
        .args(["--exact", "race_child", "--nocapture"])
        .env(FOLDER, root)
        .env(ROLE, role)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("o teste prepara o que precisa");
    thread::sleep(after);
    let ended = child.try_wait().expect("o teste prepara o que precisa");
    assert_eq!(ended, None, "o filho trabalha até ser fechado");
    let _ = child.kill();
    child.wait().expect("o teste prepara o que precisa");
}

fn fall(role: &str, crashes: u64) {
    let root = folder();
    let database = root.path().join("biblioteca");
    let mut library = open_as(&database, Author::screen("dono"));
    let pinned: Vec<ItemId> = (0..20)
        .map(|number| add_text(&mut library, "fixo.txt", &format!("fixo {number}")))
        .collect();
    library
        .add_tags(&pinned, &["fixo"])
        .expect("o teste prepara o que precisa");
    library
        .back_up_to(&root.path().join("copia"), &|_, _| {})
        .expect("o teste prepara o que precisa");
    drop(library);
    for crash in 0..crashes {
        kill_after(
            root.path(),
            role,
            Duration::from_micros(9_000 + crash * 7_919 % 60_000),
        );
        let reader = Reader::open(&database).expect("o teste prepara o que precisa");
        for item in &pinned {
            let details = reader
                .details(*item)
                .expect("o teste prepara o que precisa");
            assert!(details.original.is_file(), "queda {crash}");
            assert_eq!(details.tags, ["fixo"], "queda {crash}");
        }
        for item in all(&reader) {
            assert!(
                reader
                    .original_path(item)
                    .expect("o teste prepara o que precisa")
                    .is_file(),
                "queda {crash}"
            );
        }
        drop(reader);
        let remain: Vec<Problem> = problems(&database)
            .into_iter()
            .filter(|problem| {
                !matches!(
                    problem,
                    Problem::UnregisteredFile { .. }
                        | Problem::AbandonedImport { .. }
                        | Problem::OrphanThumbnail { .. }
                )
            })
            .collect();
        assert!(remain.is_empty(), "queda {crash}: {remain:?}");
    }
    repair(
        &database,
        Author::maintenance("rookery"),
        Effect::Apply,
        &|_, _| {},
    )
    .expect("o teste prepara o que precisa");
    assert_eq!(problems(&database), []);
}

#[test]
fn crashing_while_replacing_deleting_and_emptying_leaves_no_item_without_its_original() {
    fall("limpar", 40);
}

#[test]
fn crashing_during_repair_does_not_corrupt_the_library() {
    fall("consertar", 40);
}

#[test]
fn crashing_during_restore_leaves_either_the_old_database_or_the_new_one() {
    fall("restaurar", 40);
}

#[test]
fn requesting_undo_twice_at_once_does_not_leave_the_operation_stuck() {
    let inside = folder();
    let mut screen = open_as(inside.path(), Author::screen("primeiro"));
    let mut terminal = open_as(inside.path(), Author::terminal("primeiro"));
    let item = add_text(&mut screen, "a.txt", "um");
    let database = Connection::open(inside.path().join("rookery.db")).unwrap();
    let mut stuck = 0;
    for number in 0..400 {
        screen.rename(item, &format!("nome {number}")).unwrap();
        let operation: i64 = database
            .query_row("SELECT max(numero) FROM operacao", [], |row| row.get(0))
            .unwrap();
        thread::scope(|scope| {
            scope.spawn(|| screen.undo());
            scope.spawn(|| terminal.undo());
        });
        let undone: i64 = database
            .query_row(
                "SELECT desfeita FROM operacao WHERE numero = ?1",
                [operation],
                |row| row.get(0),
            )
            .unwrap();
        stuck += usize::from(undone == 2);
    }
    assert_eq!(stuck, 0, "operações que não podem mais ser refeitas");
}

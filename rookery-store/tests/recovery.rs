mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{add_text, files, folder, image, open, text};
use rookery_store::{
    Author, CheckDepth, CheckReport, Condition, Effect, Error, ItemId, Library, Problem, Reader,
    RepairReport, Rule, TRASH_RETENTION, ThumbnailScope, UserSettings, check, repair, restore,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn report(folder: &Path) -> CheckReport {
    check(folder, CheckDepth::Full, &|_, _| {}).expect("o teste prepara o que precisa")
}

fn run_repair(folder: &Path, effect: Effect) -> RepairReport {
    repair(folder, Author::maintenance("teste"), effect, &|_, _| {})
        .expect("o teste prepara o que precisa")
}

fn database(folder: &Path) -> Connection {
    Connection::open(folder.join("rookery.db")).expect("o teste prepara o que precisa")
}

fn make_writable(path: &Path) {
    let mut permissions = fs::metadata(path)
        .expect("o teste prepara o que precisa")
        .permissions();
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "o teste estraga um arquivo de propósito"
    )]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions).expect("o teste prepara o que precisa");
}

struct Scene {
    folder: TempDir,
    photo: ItemId,
    note: ItemId,
    photo_original: PathBuf,
    note_original: PathBuf,
}

fn scene() -> Scene {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let photo = library
        .add(&image(outside.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa")
        .item();
    let note = add_text(&mut library, "nota.txt", "um dois três");
    library
        .add_tags(&[photo], &["céu"])
        .expect("o teste prepara o que precisa");
    Scene {
        photo_original: library
            .original_path(photo)
            .expect("o teste prepara o que precisa"),
        note_original: library
            .original_path(note)
            .expect("o teste prepara o que precisa"),
        folder: inside,
        photo,
        note,
    }
}

#[test]
fn a_healthy_library_passes_and_checking_changes_nothing() {
    let scene = scene();
    let snapshot = |folder: &Path| {
        let mut list: Vec<_> = files(folder)
            .into_iter()
            .map(|path| (fs::read(&path).unwrap(), path))
            .collect();
        list.sort();
        list
    };
    let before = snapshot(scene.folder.path());
    let report = report(scene.folder.path());
    assert!(report.is_ok(), "{:?}", report.problems);
    assert_eq!((report.items, report.originals), (2, 2));
    assert!(snapshot(scene.folder.path()) == before);
}

#[test]
fn checking_works_with_the_library_open_and_repair_waits() {
    let scene = scene();
    let _open = open(scene.folder.path());
    assert!(report(scene.folder.path()).is_ok());
    let reply = repair(
        scene.folder.path(),
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    );
    assert!(matches!(reply, Err(Error::LibraryInUse)));
}

fn corrupt(scene: &Scene, damage: &str) {
    let root = scene.folder.path();
    match damage {
        "original sumiu" => {
            fs::remove_file(&scene.note_original).expect("o teste prepara o que precisa")
        }
        "original mudou" => {
            make_writable(&scene.note_original);
            fs::write(&scene.note_original, "um dois trÊs").expect("o teste prepara o que precisa");
        }
        "arquivo sem registro" => {
            let name = blake3::hash(b"perdido").to_hex().to_string();
            fs::create_dir_all(root.join("originais").join(&name[..2]))
                .expect("o teste prepara o que precisa");
            let path = root.join("originais").join(&name[..2]).join(name + ".txt");
            fs::write(path, "perdido").expect("o teste prepara o que precisa");
        }
        "arquivo estranho" => {
            text(&root.join("originais"), "largado aqui.txt", "estranho");
        }
        "copia pela metade" => {
            text(&root.join("originais/.entrando"), "metade", "um do");
        }
        "miniatura sumiu" => {
            Connection::open(root.join("miniaturas.db"))
                .expect("o teste prepara o que precisa")
                .execute("DELETE FROM miniatura", [])
                .expect("o teste prepara o que precisa");
        }
        "miniatura sem dono" => {
            Connection::open(root.join("miniaturas.db"))
                .expect("o teste prepara o que precisa")
                .execute("INSERT INTO miniatura VALUES (zeroblob(32), x'00')", [])
                .expect("o teste prepara o que precisa");
        }
        "miniaturas ilegiveis" => {
            fs::write(root.join("miniaturas.db"), [9; 5000]).expect("o teste prepara o que precisa")
        }
        "busca atrasada" => {
            database(root)
                .execute("UPDATE item SET nome = 'outro nome.txt'", [])
                .expect("o teste prepara o que precisa");
        }
        "indice quebrado" => {
            database(root)
                .execute("INSERT INTO busca (busca) VALUES ('delete-all')", [])
                .expect("o teste prepara o que precisa");
        }
        other => unreachable!("{other}"),
    }
}

const DAMAGES: [&str; 10] = [
    "original sumiu",
    "original mudou",
    "arquivo sem registro",
    "arquivo estranho",
    "copia pela metade",
    "miniatura sumiu",
    "miniatura sem dono",
    "miniaturas ilegiveis",
    "busca atrasada",
    "indice quebrado",
];

#[test]
fn each_damage_is_found_and_repairing_twice_gives_the_same_result() {
    for damage in DAMAGES {
        let scene = scene();
        let root = scene.folder.path();
        corrupt(&scene, damage);
        let found = report(root);
        assert_eq!(found.problems.len(), 1, "{damage}: {:?}", found.problems);
        let plan = run_repair(root, Effect::DryRun);
        assert_eq!(plan.check, found, "{damage}");
        assert_eq!(report(root), found, "{damage}: simular mudou algo");
        let done = run_repair(root, Effect::Apply);
        assert_eq!(done.check.problems, found.problems, "{damage}");
        assert!(done.backup.unwrap().is_file(), "{damage}");
        let after = report(root);
        let loss = damage.starts_with("original");
        assert_eq!(after.is_ok(), !loss, "{damage}: {:?}", after.problems);
        assert!(
            !after.problems.iter().any(Problem::is_repairable),
            "{damage}"
        );
        assert_eq!(run_repair(root, Effect::Apply).backup, None, "{damage}");
        assert_eq!(report(root), after, "{damage}");
        assert!(
            Reader::open(root).unwrap().details(scene.photo).is_ok(),
            "{damage}"
        );
    }
}

#[test]
fn all_damage_together_is_repaired_in_one_go() {
    let scene = scene();
    let root = scene.folder.path();
    for damage in DAMAGES {
        if !matches!(
            damage,
            "original mudou" | "miniatura sumiu" | "miniatura sem dono"
        ) {
            corrupt(&scene, damage);
        }
    }
    run_repair(root, Effect::Apply);
    let reader = Reader::open(root).unwrap();
    let folders = reader.folders().unwrap();
    assert_eq!(
        (folders[0].name.as_str(), folders[0].items),
        ("Recuperados", 2)
    );
    assert_eq!(
        reader.details(scene.note).unwrap().condition,
        Condition::Missing
    );
    let sky = rookery_store::Query::default().with(Rule::Text("ceu".into()));
    assert_eq!(reader.count(&sky).unwrap(), 1);
    drop(reader);
    assert_eq!(report(root).problems.len(), 1);
}

#[test]
fn an_original_that_returns_is_no_longer_marked() {
    let scene = scene();
    let root = scene.folder.path();
    let saved_bytes = fs::read(&scene.photo_original).unwrap();
    fs::remove_file(&scene.photo_original).unwrap();
    run_repair(root, Effect::Apply);
    fs::write(&scene.photo_original, saved_bytes).unwrap();
    assert!(matches!(
        report(root).problems[..],
        [Problem::ReturnedOriginal { .. }]
    ));
    run_repair(root, Effect::Apply);
    assert!(report(root).is_ok());
    let details = Reader::open(root).unwrap().details(scene.photo).unwrap();
    assert_eq!(details.condition, Condition::Intact);
}

#[test]
fn a_repair_that_fails_midway_leaves_everything_as_it_was() {
    let scene = scene();
    let root = scene.folder.path();
    corrupt(&scene, "original sumiu");
    corrupt(&scene, "arquivo sem registro");
    database(root)
        .execute_batch(
            "CREATE TRIGGER falhar BEFORE INSERT ON item BEGIN
                 SELECT raise(ABORT, 'falha de propósito');
             END",
        )
        .unwrap();
    let before = report(root);
    let reply = repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    );
    assert!(matches!(reply, Err(Error::Database(_))));
    assert_eq!(report(root), before);
}

#[test]
fn a_damaged_database_comes_back_from_the_daily_backup_and_recovers_what_came_later() {
    let scene = scene();
    let root = scene.folder.path();
    let mut library = open(root);
    assert!(library.back_up_today().unwrap().is_some());
    assert!(library.back_up_today().unwrap().is_none());
    add_text(&mut library, "depois.txt", "entrou depois da cópia");
    drop(library);
    fs::write(root.join("rookery.db"), [3; 60_000]).unwrap();
    assert_eq!(report(root).problems, [Problem::DamagedDatabase]);
    let done = run_repair(root, Effect::Apply);
    assert!(done.backup.unwrap().is_file());
    assert!(report(root).is_ok());
    let reader = Reader::open(root).unwrap();
    assert_eq!(reader.total().unwrap(), 3);
    assert_eq!(reader.details(scene.photo).unwrap().tags, ["céu"]);
}

#[test]
fn a_damaged_database_with_no_backup_still_saves_the_files() {
    let scene = scene();
    let root = scene.folder.path();
    fs::write(root.join("rookery.db"), [3; 60_000]).unwrap();
    run_repair(root, Effect::Apply);
    assert!(report(root).is_ok());
    let reader = Reader::open(root).unwrap();
    assert_eq!(reader.total().unwrap(), 2);
    assert_eq!(reader.folders().unwrap()[0].name, "Recuperados");
}

fn empty_out(database: &Path) {
    fs::write(database, []).expect("o teste prepara o que precisa");
}

fn drop_all_tables(database: &Path) {
    fs::remove_file(database).expect("o teste prepara o que precisa");
    Connection::open(database)
        .and_then(|connection| connection.pragma_update(None, "journal_mode", "WAL"))
        .expect("o teste prepara o que precisa");
}

#[test]
fn thumbnails_without_a_table_count_as_none_and_not_as_damage() {
    for interrupt in [empty_out, drop_all_tables] {
        let recent = folder();
        drop(open(recent.path()));
        interrupt(&recent.path().join("miniaturas.db"));
        assert_eq!(report(recent.path()).problems, []);

        let scene = scene();
        let root = scene.folder.path();
        interrupt(&root.join("miniaturas.db"));
        let problems = report(root).problems;
        assert!(
            matches!(problems[..], [Problem::MissingThumbnail { .. }]),
            "{problems:?}"
        );
        run_repair(root, Effect::Apply);
        assert!(report(root).is_ok());
        let reader = Reader::open(root).unwrap();
        let sequence = reader.details(scene.photo).unwrap().sequence;
        assert!(reader.thumbnail(sequence).unwrap().is_some());
    }
}

#[test]
fn unreadable_thumbnails_still_count_as_damage() {
    let scene = scene();
    let root = scene.folder.path();
    fs::write(root.join("miniaturas.db"), [3; 60_000]).unwrap();
    assert_eq!(report(root).problems, [Problem::DamagedThumbnails]);
}

#[test]
fn a_library_that_was_not_fully_created_is_not_damage() {
    for interrupt in [empty_out, drop_all_tables] {
        let (opened, repaired) = (folder(), folder());
        for inside in [&opened, &repaired] {
            let database = inside.path().join("rookery.db");
            empty_out(&database);
            interrupt(&database);
            assert_eq!(
                report(inside.path()).problems,
                [Problem::OutdatedFormat { version: 0 }]
            );
        }
        drop(open(opened.path()));
        assert!(report(opened.path()).is_ok());
        assert_eq!(run_repair(repaired.path(), Effect::Apply).backup, None);
        assert!(!repaired.path().join("copias").exists());
        assert!(report(repaired.path()).is_ok());
    }
}

fn with_a_single_usage_sign(sign: &str) -> TempDir {
    let inside = folder();
    let root = inside.path();
    let mut library = open(root);
    library
        .create_folder("Viagem", None)
        .expect("o teste prepara o que precisa");
    match sign {
        "arquivo guardado" | "originais sem leitura" => {
            add_text(&mut library, "a.txt", "um");
        }
        "copia do dia" => {
            library
                .back_up_today()
                .expect("o teste prepara o que precisa");
        }
        "documento de um app" => {
            let by_app = library.app_folder().expect("o teste prepara o que precisa");
            text(&by_app, "pagina.md", "texto");
        }
        _ => {}
    }
    drop(library);
    if !sign.starts_with("miniaturas") {
        fs::remove_file(root.join("miniaturas.db")).expect("o teste prepara o que precisa");
    }
    match sign {
        "miniaturas ilegiveis" => {
            fs::write(root.join("miniaturas.db"), [3; 60_000])
                .expect("o teste prepara o que precisa");
        }
        "originais sem leitura" => {
            fs::set_permissions(root.join("originais"), Permissions::from_mode(0o000))
                .expect("o teste prepara o que precisa");
        }
        "originais em um disco desligado" => {
            symlink("/disco/desligado", root.join("originais"))
                .expect("o teste prepara o que precisa");
        }
        _ => {}
    }
    match sign {
        "banco sem a linha da versao" => database(root).execute_batch("DELETE FROM versao"),
        "banco sem a tabela da versao" => database(root).execute_batch("DROP TABLE versao"),
        _ => {
            empty_out(&root.join("rookery.db"));
            Ok(())
        }
    }
    .expect("o teste prepara o que precisa");
    inside
}

const USAGE_SIGNS: [&str; 9] = [
    "arquivo guardado",
    "copia do dia",
    "documento de um app",
    "miniaturas com tabela",
    "miniaturas ilegiveis",
    "banco sem a linha da versao",
    "banco sem a tabela da versao",
    "originais sem leitura",
    "originais em um disco desligado",
];

fn restore_read_permission(originals: &Path) {
    if originals.is_dir() {
        fs::set_permissions(originals, Permissions::from_mode(0o755))
            .expect("o teste prepara o que precisa");
    }
}

#[test]
fn a_single_usage_sign_is_enough_for_a_lost_database_to_be_damage() {
    let mut silenced = USAGE_SIGNS.to_vec();
    silenced.retain(|sign| {
        let inside = with_a_single_usage_sign(sign);
        let problems = report(inside.path()).problems;
        restore_read_permission(&inside.path().join("originais"));
        problems != [Problem::DamagedDatabase]
    });
    assert!(silenced.is_empty(), "o exame não acusou: {silenced:?}");
}

#[test]
fn a_lost_database_is_repairable_and_what_still_exists_comes_back() {
    for sign in USAGE_SIGNS {
        if sign == "originais em um disco desligado" {
            continue;
        }
        let inside = with_a_single_usage_sign(sign);
        let root = inside.path();
        restore_read_permission(&root.join("originais"));
        run_repair(root, Effect::Apply);
        assert!(report(root).is_ok(), "{sign}");
        let folders = Reader::open(root).unwrap().folders().unwrap();
        let names: Vec<_> = folders.iter().map(|folder| folder.name.as_str()).collect();
        let expected: &[&str] = match sign {
            "copia do dia" => &["Viagem"],
            "arquivo guardado" | "originais sem leitura" => &["Recuperados"],
            _ => &[],
        };
        assert_eq!(names, expected, "{sign}");
    }
}

#[test]
fn a_full_backup_opens_on_its_own_and_brings_everything_back() {
    let scene = scene();
    let root = scene.folder.path();
    let outside = folder();
    let backup = outside.path().join("copia");
    let mut library = open(root);
    let by_app = library.app_folder().unwrap().join("ajustes.json");
    fs::write(&by_app, "{}").unwrap();
    let copied = library.back_up_to(&backup, &|_, _| {}).unwrap();
    assert_eq!((copied.originals, copied.missing), (2, 0));
    assert!(report(&backup).is_ok());
    library.rename(scene.note, "mudou.txt").unwrap();
    library.move_to_trash(&[scene.photo]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    assert!(matches!(
        restore(root, &backup, Effect::Apply, &|_, _| {}),
        Err(Error::LibraryInUse)
    ));
    drop(library);
    fs::remove_file(&by_app).unwrap();
    restore(root, &backup, Effect::Apply, &|_, _| {}).unwrap();
    assert!(
        report(root)
            .problems
            .iter()
            .all(|problem| matches!(problem, Problem::MissingThumbnail { .. }))
    );
    open(root)
        .rebuild_thumbnails(ThumbnailScope::Missing, &|_, _| {})
        .unwrap();
    assert!(report(root).is_ok());
    let reader = Reader::open(root).unwrap();
    assert_eq!(reader.details(scene.note).unwrap().name, "nota.txt");
    assert!(reader.original_path(scene.photo).unwrap().is_file());
    assert!(by_app.is_file());
}

#[test]
fn a_backup_does_not_go_inside_the_library_or_over_something_else() {
    let scene = scene();
    let library = open(scene.folder.path());
    assert!(matches!(
        library.back_up_to(&scene.folder.path().join("copia"), &|_, _| {}),
        Err(Error::BackupInsideLibrary)
    ));
    let busy = folder();
    text(busy.path(), "tese.txt", "importante");
    assert!(matches!(
        library.back_up_to(busy.path(), &|_, _| {}),
        Err(Error::FolderNotEmpty { .. })
    ));
    drop(library);
    assert!(matches!(
        restore(
            scene.folder.path(),
            &busy.path().join("tese.txt"),
            Effect::Apply,
            &|_, _| {}
        ),
        Err(Error::UnreadableBackup { .. })
    ));
    assert!(report(scene.folder.path()).is_ok());
}

#[test]
fn the_trash_spares_what_a_page_uses() {
    let scene = scene();
    let mut library = open(scene.folder.path());
    library.set_usages("Viagem.md", &[scene.photo]).unwrap();
    library.set_usages("Diário.md", &[scene.photo]).unwrap();
    assert_eq!(
        library.reader().unwrap().usages(scene.photo).unwrap().len(),
        2
    );
    library.move_to_trash(&[scene.photo, scene.note]).unwrap();
    let early = library.empty_trash(TRASH_RETENTION).unwrap();
    assert_eq!((early.items, early.originals), (0, 0));
    let cleanup = library.empty_trash(Duration::ZERO).unwrap();
    assert_eq!(
        (cleanup.items, cleanup.in_use, cleanup.originals),
        (1, 1, 1)
    );
    assert!(scene.photo_original.is_file());
    assert!(!scene.note_original.exists());
    library.set_usages("Viagem.md", &[]).unwrap();
    library.set_usages("Diário.md", &[]).unwrap();
    assert_eq!(library.empty_trash(Duration::ZERO).unwrap().items, 1);
    drop(library);
    assert!(report(scene.folder.path()).is_ok());
}

#[test]
fn permanent_deletion_does_not_take_the_original_another_item_uses() {
    let inside = folder();
    let mut library = open(inside.path());
    let one = add_text(&mut library, "a.txt", "igual");
    let two = add_text(&mut library, "b.txt", "igual");
    library.move_to_trash(&[one]).unwrap();
    let cleanup = library.empty_trash(Duration::ZERO).unwrap();
    assert_eq!((cleanup.items, cleanup.originals), (1, 0));
    assert!(library.original_path(two).unwrap().is_file());
}

#[test]
fn dry_run_of_cleanup_says_the_same_and_deletes_nothing() {
    let scene = scene();
    let mut library = open(scene.folder.path());
    library.move_to_trash(&[scene.note]).unwrap();
    let mut dry_run = open(scene.folder.path()).with_effect(Effect::DryRun);
    let plan = dry_run.empty_trash(Duration::ZERO).unwrap();
    assert!(scene.note_original.is_file());
    assert_eq!(library.empty_trash(Duration::ZERO).unwrap(), plan);
    assert!(!scene.note_original.exists());
}

#[test]
fn rebuilding_brings_thumbnails_and_search_back_from_the_files() {
    let scene = scene();
    let root = scene.folder.path();
    corrupt(&scene, "miniatura sumiu");
    corrupt(&scene, "indice quebrado");
    let mut library = open(root);
    let done_count = library
        .rebuild_thumbnails(ThumbnailScope::Missing, &|_, _| {})
        .unwrap();
    assert_eq!(done_count, 1);
    assert_eq!(
        library
            .rebuild_thumbnails(ThumbnailScope::Missing, &|_, _| {})
            .unwrap(),
        0
    );
    assert_eq!(library.rebuild_text_index().unwrap(), 2);
    drop(library);
    assert!(report(root).is_ok());
}

#[test]
fn the_library_location_is_remembered() {
    let (settings, inside) = (folder(), folder());
    let library: Library = open(inside.path());
    let settings = UserSettings::at(settings.path().join("novo"));
    assert_eq!(settings.library(), None);
    settings.remember(library.id(), library.folder()).unwrap();
    let source_url = settings.library().unwrap();
    assert_eq!(source_url.library, library.id());
    assert_eq!(source_url.path, fs::canonicalize(inside.path()).unwrap());
}

#[test]
fn rebuilding_all_gives_a_thumbnail_to_what_had_no_preview_before() {
    let scene = scene();
    let root = scene.folder.path();
    database(root)
        .execute(
            "UPDATE conteudo SET situacao = 1, largura = 0, altura = 0 WHERE extensao = 'png'",
            [],
        )
        .unwrap();
    let mut library = open(root);
    let seen = library.reader().unwrap().last_change().unwrap();
    let done_count = library
        .rebuild_thumbnails(ThumbnailScope::All, &|_, _| {})
        .unwrap();
    assert_eq!(done_count, 1);
    let reader = library.reader().unwrap();
    let details = reader.details(scene.photo).unwrap();
    assert_eq!((details.condition, details.width), (Condition::Intact, 800));
    let changes = reader.changes_since(seen).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (changes[0].item, changes[0].kind),
        (Some(scene.photo), rookery_store::ChangeKind::Replaced)
    );
}

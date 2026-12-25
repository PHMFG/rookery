mod common;

use std::fs::{self, Permissions};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::time::Duration;

use common::{add_text, files, folder, image, open, open_as, text};
use rookery_store::{
    Author, CheckDepth, Effect, FileKind, Query, Reader, Rule, check, repair, restore,
};

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, Permissions::from_mode(mode))
        .expect("the test sets up what it needs");
}

#[test]
fn an_odd_database_of_an_app_does_not_block_backing_up_the_files() {
    let (inside, outside) = (folder(), folder());
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "one");
    text(&library.app_folder().unwrap(), "cache.db", "not SQLite");
    let reply = library.back_up_to(&outside.path().join("backup"), &|_, _| {});
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn an_apps_socket_does_not_block_backing_up_the_files() {
    let (inside, outside) = (folder(), folder());
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "one");
    let socket = library.app_folder().unwrap().join("x.sock");
    let _bound = UnixDatagram::bind(socket).unwrap();
    let reply = library.back_up_to(&outside.path().join("backup"), &|_, _| {});
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn a_backup_already_opened_and_on_a_read_only_disk_still_restores() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("backup");
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "one");
    library.back_up_to(&backup, &|_, _| {}).unwrap();
    drop(library);
    assert_eq!(open(&backup).reader().unwrap().total().unwrap(), 1);
    set_mode(&backup, 0o555);
    let reply = restore(inside.path(), &backup, Effect::Apply, &|_, _| {});
    set_mode(&backup, 0o755);
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn a_full_backup_does_not_take_a_damaged_original_without_saying() {
    let (inside, outside) = (folder(), folder());
    let backup = outside.path().join("backup");
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "right content");
    let original = library.original_path(item).unwrap();
    set_mode(&original, 0o644);
    fs::write(&original, "wrong content").unwrap();
    let copied = library.back_up_to(&backup, &|_, _| {}).unwrap();
    assert_ne!((copied.originals, copied.missing), (1, 0));
}

#[test]
fn what_was_permanently_deleted_does_not_come_back_in_repair_when_cleanup_fails_midway() {
    let inside = folder();
    let mut library = open(inside.path());
    let items: Vec<_> = (0..6)
        .map(|number| add_text(&mut library, "a.txt", &format!("secret {number}")))
        .collect();
    let stuck = library.original_path(items[0]).unwrap();
    let stuck = stuck.parent().unwrap();
    set_mode(stuck, 0o555);
    library.move_to_trash(&items).unwrap();
    let first = library.empty_trash(Duration::ZERO);
    set_mode(stuck, 0o755);
    let second = library.empty_trash(Duration::ZERO);
    let left_over = files(&inside.path().join("originais")).len();
    drop(library);
    repair(
        inside.path(),
        Author::maintenance("test"),
        Effect::Apply,
        &|_, _| {},
    )
    .unwrap();
    let returned = Reader::open(inside.path()).unwrap().total().unwrap();
    assert_eq!(
        (left_over, returned),
        (0, 0),
        "{first:?} and then {second:?}"
    );
}

#[test]
fn thumbnails_corrupted_in_the_middle_do_not_block_adding() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    for number in 0..40 {
        let source = image(outside.path(), &format!("{number}.png"), [number, 90, 200]);
        library.add(&source).unwrap();
    }
    drop(library);
    let mut database = fs::OpenOptions::new()
        .write(true)
        .open(inside.path().join("miniaturas.db"))
        .unwrap();
    database.seek(SeekFrom::Start(4096)).unwrap();
    database.write_all(&[9; 60_000]).unwrap();
    drop(database);
    let mut library = open(inside.path());
    let reply = library.add(&image(outside.path(), "new.png", [250, 1, 1]));
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn the_kind_follows_the_item_name_and_not_that_of_whoever_added_it_first() {
    let (outside, inside) = (folder(), folder());
    let photo = image(outside.path(), "photo.png", [1, 2, 3]);
    let unnamed = outside.path().join("download");
    fs::copy(&photo, &unnamed).unwrap();
    let mut library = open(inside.path());
    library.add(&unnamed).unwrap();
    library.add(&photo).unwrap();
    let found_count = library
        .reader()
        .unwrap()
        .count(&Query::default().with(Rule::FileKind(FileKind::Image)))
        .unwrap();
    assert!(
        found_count >= 1,
        "photo.png does not show up under type:image"
    );
}

#[test]
fn each_app_has_its_own_folder_even_with_similar_names() {
    let inside = folder();
    let folders: Vec<_> = ["My App", "My_App", "my_app"]
        .iter()
        .map(|app| {
            let path = open_as(inside.path(), Author::screen(*app))
                .app_folder()
                .unwrap();
            fs::write(path.join("who.txt"), app).unwrap();
            path
        })
        .collect();
    for (path, app) in folders.iter().zip(["My App", "My_App", "my_app"]) {
        assert_eq!(fs::read_to_string(path.join("who.txt")).unwrap(), app);
    }
}

#[test]
fn replacing_the_content_back_within_the_same_millisecond_works() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "zero");
    let versions = ["one", "two"].map(|name| {
        let source = text(outside.path(), name, name);
        rookery_store::Library::prepare(inside.path(), &source).unwrap()
    });
    let failures: Vec<String> = (0..600)
        .filter_map(|number| library.replace_content(item, &versions[number % 2]).err())
        .map(|error| error.to_string())
        .collect();
    assert!(
        failures.is_empty(),
        "{} of 600: {}",
        failures.len(),
        failures[0]
    );
}

#[test]
fn quick_and_full_checks_agree_on_a_healthy_library_with_odd_names() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    for name in ["a.txt", ".hidden", "bare", "É.PNG", "x.tar.gz", "empty.txt"] {
        let content = if name.starts_with("empty") { "" } else { name };
        library.add(&text(outside.path(), name, content)).unwrap();
    }
    drop(library);
    for depth in [CheckDepth::Quick, CheckDepth::Full] {
        let report = check(inside.path(), depth, &|_, _| {}).unwrap();
        assert!(report.is_ok(), "{:?}", report.problems);
    }
}

#[test]
fn a_watcher_can_wait_without_a_deadline() {
    let inside = folder();
    let mut library = open(inside.path());
    let mut watcher = library.reader().unwrap().watcher().unwrap();
    add_text(&mut library, "a.txt", "one");
    assert!(watcher.wait(Duration::MAX).unwrap());
}

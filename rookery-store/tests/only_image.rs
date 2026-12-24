mod common;

use std::fs;
use std::path::Path;

use common::{files, folder, image, open};
use rookery_store::{
    Author, CheckDepth, Effect, RepairReport, THUMBNAIL_SIZE, check, repair, restore,
};
use rusqlite::Connection;
use tempfile::TempDir;

fn repair_all(root: &Path) -> RepairReport {
    repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
    .expect("o conserto termina")
}

fn add_photo(root: &Path) {
    let outside = folder();
    open(root)
        .add(&image(outside.path(), "foto.png", [10, 20, 200]))
        .expect("o teste prepara o que precisa");
}

fn with_photo() -> TempDir {
    let inside = folder();
    add_photo(inside.path());
    inside
}

fn make_database_unreadable(root: &Path) {
    fs::write(root.join("rookery.db"), [3; 60_000]).expect("o teste prepara o que precisa");
}

fn remove_originals(root: &Path) {
    fs::remove_dir_all(root.join("originais")).expect("o teste prepara o que precisa");
}

fn in_thumbnails(root: &Path, sql: &str) -> usize {
    Connection::open(root.join("miniaturas.db"))
        .and_then(|connection| connection.execute(sql, []))
        .expect("as miniaturas aceitam a mudança")
}

fn images_in_backups(root: &Path) -> usize {
    files(&root.join("copias"))
        .iter()
        .filter(|path| image::image_dimensions(path).is_ok_and(|(l, _)| l == THUMBNAIL_SIZE))
        .count()
}

#[test]
fn the_thumbnail_of_a_photo_without_original_is_kept_as_an_image() {
    for with_earlier_backup in [false, true] {
        let inside = folder();
        let root = inside.path();
        if with_earlier_backup {
            let mut library = open(root);
            library.create_folder("Viagem", None).unwrap();
            library.back_up_today().unwrap();
        }
        add_photo(root);
        remove_originals(root);
        make_database_unreadable(root);
        repair_all(root);
        assert_eq!(images_in_backups(root), 1, "{with_earlier_backup}");
        assert!(check(root, CheckDepth::Full, &|_, _| {}).unwrap().is_ok());
        repair_all(root);
        assert_eq!(images_in_backups(root), 1, "o segundo conserto apagou");
    }
}

#[test]
fn a_repair_after_going_back_to_an_old_backup_also_keeps_a_copy() {
    let inside = folder();
    let root = inside.path();
    let backup = open(root).back_up_today().unwrap().unwrap();
    add_photo(root);
    remove_originals(root);
    restore(root, &backup, Effect::Apply, &|_, _| {}).unwrap();
    repair_all(root);
    assert_eq!(images_in_backups(root), 1);
}

#[test]
fn an_orphan_thumbnail_in_a_database_never_restored_is_cleaned_up() {
    let inside = with_photo();
    let root = inside.path();
    let released = "INSERT INTO miniatura (impressao, dados)
                 SELECT zeroblob(32), dados FROM miniatura";
    assert_eq!(in_thumbnails(root, released), 1);
    repair_all(root);
    assert_eq!(images_in_backups(root), 0);
    let leftover = "DELETE FROM miniatura WHERE impressao = zeroblob(32)";
    assert_eq!(in_thumbnails(root, leftover), 0);
}

#[test]
fn a_recovered_photo_keeps_the_thumbnail_it_already_had() {
    let inside = with_photo();
    let root = inside.path();
    in_thumbnails(root, "UPDATE miniatura SET dados = x'0102'");
    make_database_unreadable(root);
    repair_all(root);
    assert_eq!(images_in_backups(root), 0);
    let marked_query = "DELETE FROM miniatura WHERE dados = x'0102'";
    assert_eq!(in_thumbnails(root, marked_query), 1);
}

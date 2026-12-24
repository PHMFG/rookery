mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, open};
use rookery_store::{
    Author, CheckDepth, Effect, Library, Problem, Query, Rating, Reader, Rule, Spot, check, repair,
    restore,
};
use rusqlite::Connection;

fn published() -> Vec<PathBuf> {
    let stored = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/libraries");
    let mut folders: Vec<PathBuf> = fs::read_dir(stored)
        .expect("as bibliotecas publicadas estão no repositório")
        .map(|entry| entry.expect("a pasta pode ser lida").path())
        .filter(|path| path.is_dir())
        .collect();
    folders.sort();
    folders
}

fn published_in_format_2() -> Vec<PathBuf> {
    let mut old_backups = published();
    old_backups.retain(|folder| folder.ends_with("v0.1.0") || folder.ends_with("v0.1.1"));
    assert_eq!(old_backups.len(), 2);
    old_backups
}

fn copy(source: &Path, destination: &Path) {
    for file in files(source) {
        let new = destination.join(
            file.strip_prefix(source)
                .expect("o arquivo está dentro da origem"),
        );
        fs::create_dir_all(new.parent().expect("o arquivo tem pasta")).expect("a pasta nasce");
        fs::copy(&file, new).expect("o arquivo é copiado");
    }
}

fn for_each_version(prove: impl Fn(&Path, Library)) {
    for_each_of(published(), prove);
}

fn for_each_of(published: Vec<PathBuf>, prove: impl Fn(&Path, Library)) {
    assert!(!published.is_empty());
    for source in published {
        let inside = folder();
        copy(&source, inside.path());
        prove(inside.path(), open(inside.path()));
    }
}

#[test]
fn a_library_from_each_published_version_opens_without_problems() {
    for_each_version(|folder, library| {
        drop(library);
        let report = check(folder, CheckDepth::Full, &|_, _| {}).unwrap();
        assert_eq!(report.problems, []);
    });
}

#[test]
fn nothing_the_person_organized_is_lost_when_changing_versions() {
    for_each_version(|_, library| {
        let reader = library.reader().unwrap();
        assert_eq!(reader.total().unwrap(), 4);
        let jay = Query::default().with(Rule::Tag("azul".into()));
        let items = reader.item_ids(&jay).unwrap();
        let details = reader.details(items[0]).unwrap();
        assert_eq!(details.name, "gralha.png");
        assert_eq!(details.note, "Vista no alto da araucária");
        assert_eq!(details.source_url, "https://exemplo.com/gralha");
        assert_eq!(details.rating, Rating::MAX);
        assert_eq!(details.tags.len(), 2);
        assert_eq!(reader.folders().unwrap().len(), 2);
        let rescued = reader.saved_queries().unwrap();
        assert_eq!(rescued[0].name, "Imagens do Paraná");
        assert_eq!(reader.count(&rescued[0].query).unwrap(), 3);
        let width = reader.data("exemplar", "largura").unwrap();
        assert_eq!(width.as_deref(), Some(b"320".as_slice()));
        let entries = reader.find(&jay).unwrap();
        assert!(reader.thumbnail(entries[0].sequence).unwrap().is_some());
    });
}

#[test]
fn photos_added_by_an_old_version_are_included_in_the_duplicate_search() {
    for_each_of(published_in_format_2(), |_, mut library| {
        assert_eq!(library.prepare_duplicates(&|_, _| {}).unwrap(), 4);
        assert_eq!(library.prepare_duplicates(&|_, _| {}).unwrap(), 0);
        let reader = library.reader().unwrap();
        assert_eq!(reader.duplicates().unwrap(), []);
    });
}

#[test]
fn an_old_version_library_accepts_an_annotation_and_keeps_a_backup_first() {
    for_each_of(published_in_format_2(), |folder, mut library| {
        assert!(folder.join("copias/rookery-v2.db").is_file());
        let reader = library.reader().unwrap();
        let item = reader.item_ids(&Query::default()).unwrap()[0];
        let middle = Spot::new(0.5, 0.5).unwrap();
        library.create_annotation(item, middle, "ninho").unwrap();
        let nest = Query::default().with(Rule::Text("ninho".into()));
        assert_eq!(reader.item_ids(&nest).unwrap(), [item]);
    });
}

#[test]
fn an_annotation_from_a_published_version_stays_at_the_same_spot() {
    let mut with_annotation = published();
    with_annotation.retain(|folder| !published_in_format_2().contains(folder));
    for_each_of(with_annotation, |_, library| {
        let reader = library.reader().unwrap();
        let beak = Query::default().with(Rule::Text("bico".into()));
        let items = reader.item_ids(&beak).unwrap();
        let annotations = reader.annotations(items[0]).unwrap();
        assert_eq!(annotations[0].text, "O bico é azul");
        assert_eq!(annotations[0].point, Spot::new(0.5, 0.25).unwrap());
    });
}

#[test]
fn an_old_version_library_still_accepts_writes() {
    for_each_version(|_, mut library| {
        let item = add_text(&mut library, "novo.txt", "novo");
        library.add_tags(&[item], &["Paraná"]).unwrap();
        library.undo().unwrap();
        let reader = library.reader().unwrap();
        assert!(reader.details(item).unwrap().tags.is_empty());
        assert_eq!(reader.total().unwrap(), 5);
    });
}

fn emptied_as_another(database: &Path) {
    Connection::open(database)
        .and_then(|connection| {
            connection.execute_batch(
                "PRAGMA foreign_keys = OFF;
                 DELETE FROM item_pasta; DELETE FROM item_etiqueta; DELETE FROM item;
                 DELETE FROM pasta; DELETE FROM etiqueta; DELETE FROM consulta_salva;
                 DELETE FROM dado; DELETE FROM conteudo;
                 UPDATE biblioteca SET id = randomblob(16);",
            )
        })
        .expect("o teste prepara o que precisa");
}

fn format_2_backups(root: &Path) -> Vec<PathBuf> {
    let mut backups = files(&root.join("copias"));
    backups.retain(|backup| backup.to_string_lossy().contains("rookery-v2"));
    backups
}

#[test]
fn the_pre_upgrade_backup_is_never_replaced_by_another() {
    for published in published_in_format_2() {
        let inside = folder();
        let root = inside.path();
        copy(&published, root);
        let old_database = root.join("velha.db");
        fs::copy(root.join("rookery.db"), &old_database).unwrap();
        emptied_as_another(&old_database);
        drop(open(root));
        let first = root.join("copias/rookery-v2.db");
        let before = fs::read(&first).unwrap();
        for _ in 0..2 {
            restore(root, &old_database, Effect::Apply, &|_, _| {}).unwrap();
            drop(open(root));
        }
        assert!(fs::read(&first).unwrap() == before, "a cópia foi trocada");
        assert!(format_2_backups(root).len() > 1, "a nova não foi feita");
    }
}

#[test]
fn an_old_version_that_restarted_empty_goes_back_to_the_backup_with_content() {
    for published in published_in_format_2() {
        let inside = folder();
        let root = inside.path();
        copy(&published, root);
        let folders = |root: &Path| Reader::open(root).and_then(|reader| reader.folders());
        let old = root.join("rookery.db");
        let added = root.join("copias/dia-2026-11-30.db");
        fs::create_dir_all(root.join("copias")).unwrap();
        fs::copy(&old, &added).unwrap();
        emptied_as_another(&old);
        let report = check(root, CheckDepth::Full, &|_, _| {}).unwrap();
        assert!(
            report
                .problems
                .contains(&Problem::OutdatedFormat { version: 2 })
        );
        assert_eq!(report.problems.len(), 2, "{:?}", report.problems);
        repair(
            root,
            Author::maintenance("teste"),
            Effect::Apply,
            &|_, _| {},
        )
        .unwrap();
        assert!(!folders(root).unwrap().is_empty());
        let after = check(root, CheckDepth::Full, &|_, _| {}).unwrap();
        assert!(after.is_ok(), "{:?}", after.problems);
    }
}

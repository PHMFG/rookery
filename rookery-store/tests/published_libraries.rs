mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, open};
use rookery_store::{CheckDepth, Library, Query, Rating, Rule, Spot, check};

const FROM_TEST_VERSIONS: [&str; 3] = ["v0.1.0", "v0.1.1", "v0.2.0"];

fn stored() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/libraries")
}

fn published() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = fs::read_dir(stored())
        .expect("the published libraries are in the repository")
        .map(|entry| entry.expect("the folder can be read").path())
        .filter(|path| path.is_dir())
        .filter(|path| !FROM_TEST_VERSIONS.iter().any(|name| path.ends_with(name)))
        .collect();
    folders.sort();
    folders
}

fn copy(source: &Path, destination: &Path) {
    for file in files(source) {
        let new = destination.join(
            file.strip_prefix(source)
                .expect("the file is inside the source"),
        );
        fs::create_dir_all(new.parent().expect("the file has a folder"))
            .expect("the folder is created");
        fs::copy(&file, new).expect("the file is copied");
    }
}

fn for_each_version(prove: impl Fn(&Path, Library)) {
    assert!(!published().is_empty());
    for source in published() {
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
        let jay = Query::default().with(Rule::Tag("blue".into()));
        let items = reader.item_ids(&jay).unwrap();
        let details = reader.details(items[0]).unwrap();
        assert_eq!(details.name, "jay.png");
        assert_eq!(details.note, "Seen high up in the araucaria");
        assert_eq!(details.source_url, "https://example.com/jay");
        assert_eq!(details.rating, Rating::MAX);
        assert_eq!(details.tags.len(), 2);
        assert_eq!(reader.folders().unwrap().len(), 2);
        let rescued = reader.saved_queries().unwrap();
        assert_eq!(rescued[0].name, "Images from Paraná");
        assert_eq!(reader.count(&rescued[0].query).unwrap(), 3);
        let width = reader.data("specimen", "width").unwrap();
        assert_eq!(width.as_deref(), Some(b"320".as_slice()));
        let entries = reader.find(&jay).unwrap();
        assert!(reader.thumbnail(entries[0].sequence).unwrap().is_some());
    });
}

#[test]
fn an_annotation_from_a_published_version_stays_at_the_same_spot() {
    for_each_version(|_, library| {
        let reader = library.reader().unwrap();
        let beak = Query::default().with(Rule::Text("beak".into()));
        let items = reader.item_ids(&beak).unwrap();
        let annotations = reader.annotations(items[0]).unwrap();
        assert_eq!(annotations[0].text, "The beak is blue");
        assert_eq!(annotations[0].point, Spot::new(0.5, 0.25).unwrap());
    });
}

#[test]
fn an_old_version_library_still_accepts_writes() {
    for_each_version(|_, mut library| {
        let item = add_text(&mut library, "new.txt", "new");
        library.add_tags(&[item], &["Paraná"]).unwrap();
        library.undo().unwrap();
        let reader = library.reader().unwrap();
        assert!(reader.details(item).unwrap().tags.is_empty());
        assert_eq!(reader.total().unwrap(), 5);
    });
}

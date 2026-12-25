use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use image::{Rgb, RgbImage};
use rookery_search::{SemanticIndex, SimilarItem, ToRead, Unavailable, bring_up_to_date, parse};
use rookery_store::{Author, Effect, ItemId, Library, Reader, repair, restore};

#[derive(Default)]
struct FakeIndex(RefCell<BTreeSet<[u8; 16]>>);

impl FakeIndex {
    fn has(&self, item: ItemId) -> bool {
        self.0.borrow().contains(&item.bytes())
    }
}

impl SemanticIndex for FakeIndex {
    fn search(
        &self,
        _: &str,
        _: usize,
        _: Option<&[ItemId]>,
    ) -> Result<Vec<SimilarItem>, Unavailable> {
        Ok(Vec::new())
    }

    fn similar(&self, _: &ToRead, _: usize) -> Result<Vec<SimilarItem>, Unavailable> {
        Ok(Vec::new())
    }

    fn missing(&self, items: &[ItemId]) -> Result<Vec<ItemId>, Unavailable> {
        Ok(items
            .iter()
            .filter(|item| !self.has(**item))
            .copied()
            .collect())
    }

    fn store(&self, new_items: &[ToRead]) -> Result<(), Unavailable> {
        self.0
            .borrow_mut()
            .extend(new_items.iter().map(|new_item| new_item.item.bytes()));
        Ok(())
    }

    fn forget_description(&self, _: &[ItemId]) -> Result<(), Unavailable> {
        Ok(())
    }

    fn forget(&self, items: &[ItemId]) -> Result<(), Unavailable> {
        for item in items {
            self.0.borrow_mut().remove(&item.bytes());
        }
        Ok(())
    }
}

fn open(root: &Path) -> Library {
    Library::open_or_create(root, Author::screen("test")).expect("the test sets up what it needs")
}

fn add(library: &mut Library, name: &str) -> ItemId {
    let outside = tempfile::tempdir().expect("the test sets up what it needs");
    let source = outside.path().join(name);
    if name.ends_with(".png") {
        RgbImage::from_pixel(64, 64, Rgb([10, 90, 200]))
            .save(&source)
            .expect("the test sets up what it needs");
    } else {
        fs::write(&source, name).expect("the test sets up what it needs");
    }
    library
        .add(&source)
        .expect("the test sets up what it needs")
        .item()
}

fn repair_all(root: &Path) {
    repair(root, Author::maintenance("test"), Effect::Apply, &|_, _| {})
        .expect("the test sets up what it needs");
}

#[test]
fn the_index_gets_back_what_the_restored_backup_brought() {
    let root = tempfile::tempdir().unwrap();
    let (inner, copy) = (root.path().join("b"), root.path().join("c"));
    let index = FakeIndex::default();
    let mut library = open(&inner);
    let item = add(&mut library, "recipe.txt");
    library.back_up_to(&copy, &|_, _| {}).unwrap();
    library.move_to_trash(&[item]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    let seen = bring_up_to_date(&library.reader().unwrap(), &index, None).unwrap();
    drop(library);
    restore(&inner, &copy, Effect::Apply, &|_, _| {}).unwrap();
    let reader = Reader::open(&inner).unwrap();
    assert_eq!(reader.total().unwrap(), 1);
    bring_up_to_date(&reader, &index, Some(seen)).unwrap();
    assert!(index.has(item));
}

#[test]
fn a_lost_photo_that_came_back_enters_the_index() {
    let root = tempfile::tempdir().unwrap();
    let index = FakeIndex::default();
    let mut library = open(root.path());
    let photo = add(&mut library, "photo.png");
    let original = library.original_path(photo).unwrap();
    drop(library);
    let saved = fs::read(&original).unwrap();
    fs::remove_file(&original).unwrap();
    repair_all(root.path());
    let seen = bring_up_to_date(&Reader::open(root.path()).unwrap(), &index, None).unwrap();
    assert!(!index.has(photo));
    fs::write(&original, saved).unwrap();
    repair_all(root.path());
    bring_up_to_date(&Reader::open(root.path()).unwrap(), &index, Some(seen)).unwrap();
    assert!(index.has(photo));
}

#[test]
fn a_folder_with_a_slash_in_its_name_can_be_searched() {
    let root = tempfile::tempdir().unwrap();
    let mut library = open(root.path());
    library.create_folder("Photos 2025/2026", None).unwrap();
    let folders = library.reader().unwrap().folders().unwrap();
    let query = parse("folder:\"Photos 2025/2026\"", &folders).unwrap();
    assert!(query.notices.is_empty(), "{:?}", query.notices);
}

#[test]
fn a_tag_without_accent_in_the_filter_finds_the_same_as_the_bare_word() {
    let root = tempfile::tempdir().unwrap();
    let mut library = open(root.path());
    let item = add(&mut library, "a.txt");
    library.add_tags(&[item], &["Céu"]).unwrap();
    let reader = library.reader().unwrap();
    let find = |query: &str| {
        let query = parse(query, &[]).unwrap();
        (reader.count(&query.with_words()).unwrap(), query.notices)
    };
    assert_eq!(find("ceu"), (1, Vec::new()));
    assert_eq!(find("tag:ceu"), (1, Vec::new()));
}

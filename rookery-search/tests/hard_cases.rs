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
    Library::open_or_create(root, Author::screen("teste")).expect("o teste prepara o que precisa")
}

fn add(library: &mut Library, name: &str) -> ItemId {
    let outside = tempfile::tempdir().expect("o teste prepara o que precisa");
    let source = outside.path().join(name);
    if name.ends_with(".png") {
        RgbImage::from_pixel(64, 64, Rgb([10, 90, 200]))
            .save(&source)
            .expect("o teste prepara o que precisa");
    } else {
        fs::write(&source, name).expect("o teste prepara o que precisa");
    }
    library
        .add(&source)
        .expect("o teste prepara o que precisa")
        .item()
}

fn repair_all(root: &Path) {
    repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
    .expect("o teste prepara o que precisa");
}

#[test]
fn the_index_gets_back_what_the_restored_backup_brought() {
    let root = tempfile::tempdir().unwrap();
    let (inner, copy) = (root.path().join("b"), root.path().join("c"));
    let index = FakeIndex::default();
    let mut library = open(&inner);
    let item = add(&mut library, "receita.txt");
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
    let photo = add(&mut library, "foto.png");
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
    library.create_folder("Fotos 2025/2026", None).unwrap();
    let folders = library.reader().unwrap().folders().unwrap();
    let query = parse("pasta:\"Fotos 2025/2026\"", &folders).unwrap();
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

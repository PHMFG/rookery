use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use rookery_indexer::Client;
use rookery_search::{
    Search, SearchMatch, SearchMode, SearchResults, Unavailable, bring_up_to_date, parse, search,
    similar,
};
use rookery_store::{Author, ItemId, Library, Reader};
use tempfile::TempDir;

const PROGRAM: &str = env!("CARGO_BIN_EXE_rookery-indexer-falso");
const PATIENCE: Duration = Duration::from_secs(30);
const GREEN: [u8; 3] = [10, 200, 10];
const RED: [u8; 3] = [200, 10, 10];

struct Scene {
    root: TempDir,
    library: Library,
    index: Client,
}

impl Scene {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("the folder is created");
        let folder = root.path().join("library");
        let model = root.path().join("model");
        fs::create_dir(&model).expect("the test model is created");
        let library = Library::open_or_create(&folder, Author::screen("test"))
            .expect("the library is created");
        let index = Client::new(&folder, &model)
            .with_program(PROGRAM)
            .with_idle_timeout(Duration::from_secs(5));
        Self {
            root,
            library,
            index,
        }
    }

    fn model(&self) -> PathBuf {
        self.root.path().join("model")
    }

    fn photo(&mut self, name: &str, color: [u8; 3], width: u32) -> ItemId {
        let source = self.root.path().join(name);
        RgbImage::from_pixel(width, 48, Rgb(color))
            .save(&source)
            .expect("the image is written");
        self.library
            .add(&source)
            .expect("the image is added")
            .item()
    }

    fn reader(&self) -> Reader {
        self.library.reader().expect("the reader opens")
    }

    fn bring_up_to_date(&self) {
        bring_up_to_date(&self.reader(), &self.index, None).expect("the index receives the items");
        let deadline = Instant::now() + PATIENCE;
        while self.index.status().expect("the program responds").queued > 0 {
            assert!(Instant::now() < deadline, "the queue took too long");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn search(&self, query: &str) -> SearchResults {
        let query = parse(query, &[]).expect("the query is parsed");
        search(
            &self.reader(),
            &self.index,
            &query,
            &Search {
                mode: SearchMode::Meaning,
                ..Search::default()
            },
        )
        .expect("the search responds")
    }

    fn items(&self, matches: &[SearchMatch]) -> Vec<ItemId> {
        let reader = self.reader();
        matches
            .iter()
            .map(|hit| reader.item_id(hit.entry.sequence).expect("the item exists"))
            .collect()
    }

    fn reads(&self) -> usize {
        fs::read_to_string(self.model().join("reads"))
            .unwrap_or_default()
            .lines()
            .count()
    }
}

#[test]
fn a_photo_without_a_name_is_found_by_what_it_shows() {
    let mut scene = Scene::new();
    let cat = scene.photo("IMG_0042.png", GREEN, 64);
    let car = scene.photo("IMG_0043.png", RED, 64);
    scene.bring_up_to_date();
    assert_eq!(scene.items(&scene.search("cats").matches), [cat]);
    assert_eq!(scene.items(&scene.search("automobile").matches), [car]);
    let cars_only = scene.search("cats -format:png");
    assert!(cars_only.matches.is_empty());
}

#[test]
fn similar_uses_what_was_already_read() {
    let mut scene = Scene::new();
    let cat = scene.photo("one.png", GREEN, 64);
    let other_cat = scene.photo("two.png", GREEN, 80);
    scene.photo("car.png", RED, 64);
    scene.bring_up_to_date();
    let before = scene.reads();
    let results = similar(&scene.reader(), &scene.index, cat, &Search::default()).unwrap();
    assert_eq!(scene.items(&results.matches), [other_cat]);
    assert_eq!(scene.reads(), before);
}

#[test]
fn similar_reads_on_the_spot_an_item_not_yet_in_the_index() {
    let mut scene = Scene::new();
    let cat = scene.photo("one.png", GREEN, 64);
    scene.bring_up_to_date();
    let new = scene.photo("two.png", GREEN, 80);
    let results = similar(&scene.reader(), &scene.index, new, &Search::default()).unwrap();
    assert_eq!(scene.items(&results.matches), [cat]);
}

#[test]
fn without_the_model_the_absence_is_reported_and_text_search_still_works() {
    let mut scene = Scene::new();
    let cat = scene.photo("cats.png", GREEN, 64);
    fs::remove_dir(scene.model()).unwrap();
    let results = scene.search("cats");
    assert!(matches!(
        results.semantic_unavailable,
        Some(Unavailable::ModelMissing)
    ));
    assert_eq!(scene.items(&results.matches), [cat]);
}

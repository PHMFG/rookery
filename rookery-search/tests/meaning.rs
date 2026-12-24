use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use image::{Rgb, RgbImage};
use rookery_search::{
    MatchReason, Reading, Search, SearchMode, SearchResults, SemanticIndex, SimilarItem, ToRead,
    Unavailable, bring_up_to_date, match_reason, parse, search, similar,
};
use rookery_store::{Author, ItemId, Library, Reader, SortOrder, Spot};
use tempfile::TempDir;

#[derive(Default)]
struct FakeIndex {
    read: RefCell<BTreeMap<[u8; 16], Vec<Reading>>>,
    similarities: RefCell<BTreeMap<[u8; 16], f32>>,
    sent: Cell<usize>,
    model_missing: bool,
}

impl FakeIndex {
    fn set_similarity(&self, item: ItemId, similarity: f32) {
        self.similarities
            .borrow_mut()
            .insert(item.bytes(), similarity);
    }

    fn ranked(&self, limit: usize, among: Option<&[ItemId]>) -> Vec<SimilarItem> {
        let mut matches: Vec<SimilarItem> = self
            .similarities
            .borrow()
            .iter()
            .map(|(item, similarity)| SimilarItem {
                item: ItemId::from_bytes(*item),
                similarity: *similarity,
            })
            .filter(|hit| among.is_none_or(|among| among.contains(&hit.item)))
            .collect();
        matches.sort_by(|one, other| other.similarity.total_cmp(&one.similarity));
        matches.truncate(limit);
        matches
    }
}

impl SemanticIndex for FakeIndex {
    fn search(
        &self,
        _phrase: &str,
        limit: usize,
        among: Option<&[ItemId]>,
    ) -> Result<Vec<SimilarItem>, Unavailable> {
        if self.model_missing {
            return Err(Unavailable::ModelMissing);
        }
        Ok(self.ranked(limit, among))
    }

    fn similar(&self, _with: &ToRead, limit: usize) -> Result<Vec<SimilarItem>, Unavailable> {
        Ok(self.ranked(limit, None))
    }

    fn missing(&self, items: &[ItemId]) -> Result<Vec<ItemId>, Unavailable> {
        let read = self.read.borrow();
        Ok(items
            .iter()
            .filter(|item| !read.contains_key(&item.bytes()))
            .copied()
            .collect())
    }

    fn store(&self, new_items: &[ToRead]) -> Result<(), Unavailable> {
        self.sent.set(self.sent.get() + new_items.len());
        for new_item in new_items {
            let mut read = self.read.borrow_mut();
            let parts = read.entry(new_item.item.bytes()).or_default();
            parts.retain(|part| is_text(part) != is_text(&new_item.reading));
            parts.push(new_item.reading.clone());
        }
        Ok(())
    }

    fn forget_description(&self, items: &[ItemId]) -> Result<(), Unavailable> {
        for item in items {
            if let Some(parts) = self.read.borrow_mut().get_mut(&item.bytes()) {
                parts.retain(|part| !is_text(part));
            }
        }
        Ok(())
    }

    fn forget(&self, items: &[ItemId]) -> Result<(), Unavailable> {
        let mut read = self.read.borrow_mut();
        for item in items {
            read.remove(&item.bytes());
        }
        Ok(())
    }
}

const fn is_text(reading: &Reading) -> bool {
    matches!(reading, Reading::Text { .. })
}

const OPTIONS: Search = Search {
    mode: SearchMode::Everything,
    sort: SortOrder::Newest,
    limit: 10,
    similar: 0.5,
    weak_similarity: 0.3,
};

struct Scene {
    root: TempDir,
    library: Library,
    index: FakeIndex,
    named_cat: ItemId,
    photo: ItemId,
    beach: ItemId,
    note: ItemId,
}

impl Scene {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("a pasta é criada");
        let mut library =
            Library::open_or_create(root.path().join("biblioteca"), Author::screen("teste"))
                .expect("a biblioteca é criada");
        let named_cat = photo(&mut library, root.path(), "gato na rua.png", 10);
        let dsc = photo(&mut library, root.path(), "DSC_0042.png", 90);
        let beach = photo(&mut library, root.path(), "praia.png", 170);
        let source = root.path().join("receita.txt");
        std::fs::write(&source, "bolo").expect("o arquivo é escrito");
        let note = library.add(&source).expect("o arquivo é guardado").item();
        let index = FakeIndex::default();
        index.set_similarity(named_cat, 0.9);
        index.set_similarity(dsc, 0.8);
        index.set_similarity(beach, 0.4);
        index.set_similarity(note, 0.1);
        Self {
            root,
            library,
            index,
            named_cat,
            photo: dsc,
            beach,
            note,
        }
    }

    fn reader(&self) -> Reader {
        self.library.reader().expect("a leitura abre")
    }

    fn search(&self, query: &str, mode: SearchMode) -> SearchResults {
        let reader = self.reader();
        let query = parse(query, &[]).expect("a busca é lida");
        search(&reader, &self.index, &query, &Search { mode, ..OPTIONS }).expect("a busca responde")
    }

    fn items(&self, matches: &[rookery_search::SearchMatch]) -> Vec<ItemId> {
        let reader = self.reader();
        matches
            .iter()
            .map(|hit| reader.item_id(hit.entry.sequence).expect("o item existe"))
            .collect()
    }
}

fn photo(library: &mut Library, root: &Path, name: &str, tone: u8) -> ItemId {
    let source = root.join(name);
    RgbImage::from_pixel(30, 20, Rgb([tone, 80, 120]))
        .save(&source)
        .expect("a imagem é escrita");
    library.add(&source).expect("a imagem é guardada").item()
}

#[test]
fn meaning_finds_what_the_name_does_not_say_without_repeating_what_it_did() {
    let scene = Scene::new();
    let everything = scene.search("gato", SearchMode::Everything);
    assert_eq!(
        scene.items(&everything.matches),
        [scene.named_cat, scene.photo]
    );
    assert_eq!(scene.items(&everything.less_similar), [scene.beach]);
    assert_eq!(everything.matches[0].similarity, None);
    assert_eq!(everything.matches[1].similarity, Some(0.8));
    let text = scene.search("gato", SearchMode::Text);
    assert_eq!(scene.items(&text.matches), [scene.named_cat]);
    let meaning = scene.search("gato", SearchMode::Meaning);
    assert_eq!(
        scene.items(&meaning.matches),
        [scene.named_cat, scene.photo]
    );
    assert_eq!(meaning.matches[0].similarity, Some(0.9));
}

#[test]
fn what_is_not_in_the_library_is_not_passed_off_as_found() {
    let scene = Scene::new();
    for item in [scene.named_cat, scene.photo, scene.beach, scene.note] {
        scene.index.set_similarity(item, 0.12);
    }
    let results = scene.search("foguete", SearchMode::Everything);
    assert!(results.matches.is_empty() && results.less_similar.is_empty());
}

#[test]
fn filters_and_trash_also_apply_to_meaning_search() {
    let mut scene = Scene::new();
    scene.library.add_tags(&[scene.photo], &["casa"]).unwrap();
    let filtered = scene.search("gato tag:casa", SearchMode::Everything);
    assert_eq!(scene.items(&filtered.matches), [scene.photo]);
    assert!(filtered.less_similar.is_empty());
    let without = scene.search("gato -tag:casa", SearchMode::Everything);
    assert_eq!(scene.items(&without.matches), [scene.named_cat]);
    scene.library.move_to_trash(&[scene.photo]).unwrap();
    let after = scene.search("gato", SearchMode::Meaning);
    assert_eq!(scene.items(&after.matches), [scene.named_cat]);
}

#[test]
fn without_the_model_text_and_filters_still_work_and_the_absence_is_reported() {
    let mut scene = Scene::new();
    scene.index.model_missing = true;
    for mode in [SearchMode::Everything, SearchMode::Meaning] {
        let results = scene.search("gato", mode);
        assert_eq!(scene.items(&results.matches), [scene.named_cat]);
        assert!(matches!(
            results.semantic_unavailable,
            Some(Unavailable::ModelMissing)
        ));
    }
    for query in ["gato", "tipo:imagem", ""] {
        assert!(
            scene
                .search(query, SearchMode::Text)
                .semantic_unavailable
                .is_none()
        );
    }
    assert_eq!(
        scene
            .search("tipo:imagem", SearchMode::Everything)
            .matches
            .len(),
        3
    );
}

#[test]
fn similar_does_not_return_the_item_itself() {
    let scene = Scene::new();
    let results = similar(&scene.reader(), &scene.index, scene.photo, &OPTIONS).unwrap();
    assert_eq!(scene.items(&results.matches), [scene.named_cat]);
    assert_eq!(scene.items(&results.less_similar), [scene.beach]);
}

#[test]
fn the_explanation_says_where_the_match_came_from() {
    let mut scene = Scene::new();
    scene
        .library
        .add_tags(&[scene.beach], &["Gatos do mar"])
        .unwrap();
    scene.library.set_note(scene.note, "para o gato").unwrap();
    let query = parse("GATO", &[]).unwrap();
    let reason = |item| match_reason(&scene.reader().details(item).unwrap(), &query);
    assert_eq!(reason(scene.named_cat), MatchReason::Name);
    assert_eq!(reason(scene.beach), MatchReason::Tag("Gatos do mar".into()));
    assert_eq!(reason(scene.note), MatchReason::Note);
    assert_eq!(reason(scene.photo), MatchReason::Content);
}

#[test]
fn a_word_found_only_in_the_annotation_brings_up_the_photo_and_explains_why() {
    let mut scene = Scene::new();
    let corner = Spot::new(0.9, 0.1).unwrap();
    scene
        .library
        .create_annotation(scene.photo, corner, "Aqui aparece a gralha")
        .unwrap();
    let matches = scene.search("gralha", SearchMode::Text).matches;
    assert_eq!(scene.items(&matches), [scene.photo]);
    let details = scene.reader().details(scene.photo).unwrap();
    let query = parse("GRALHA", &[]).unwrap();
    assert_eq!(match_reason(&details, &query), MatchReason::Annotation);
}

#[test]
fn the_index_stays_up_to_date_reading_only_what_changed() {
    let mut scene = Scene::new();
    let sync = |scene: &Scene, since| {
        scene.index.sent.set(0);
        let until = bring_up_to_date(&scene.reader(), &scene.index, since).unwrap();
        (until, scene.index.sent.get())
    };
    let (until, sent) = sync(&scene, None);
    assert_eq!(sent, 4);
    assert_eq!(sync(&scene, None), (until, 0));
    assert_eq!(sync(&scene, Some(until)), (until, 0));
    scene.library.rename(scene.photo, "gata.png").unwrap();
    let (until, sent) = sync(&scene, Some(until));
    assert_eq!(sent, 0);
    scene
        .library
        .rename(scene.note, "Bolo de fubá.txt")
        .unwrap();
    let (until, sent) = sync(&scene, Some(until));
    assert_eq!(sent, 1);
    assert_eq!(
        scene.index.read.borrow()[&scene.note.bytes()],
        [Reading::Text {
            title: "Bolo de fubá".into(),
            text: String::new(),
            file: Some(scene.reader().original_path(scene.note).unwrap()),
        }]
    );
    let replacement = scene.root.path().join("nova.png");
    RgbImage::from_pixel(8, 8, Rgb([1, 2, 3]))
        .save(&replacement)
        .unwrap();
    let replacement = Library::prepare(scene.library.folder(), &replacement).unwrap();
    scene
        .library
        .replace_content(scene.photo, &replacement)
        .unwrap();
    let (until, sent) = sync(&scene, Some(until));
    assert_eq!(sent, 1);
    scene.library.move_to_trash(&[scene.beach]).unwrap();
    let (until, sent) = sync(&scene, Some(until));
    assert_eq!((sent, scene.index.read.borrow().len()), (0, 4));
    scene.library.empty_trash(Duration::ZERO).unwrap();
    let (_, sent) = sync(&scene, Some(until));
    assert_eq!((sent, scene.index.read.borrow().len()), (0, 3));
}

#[test]
fn a_tag_on_a_photo_sends_only_the_description_and_removing_the_tag_forgets_it() {
    let mut scene = Scene::new();
    let until = bring_up_to_date(&scene.reader(), &scene.index, None).unwrap();
    let photo = scene.photo.bytes();
    let parts = |scene: &Scene| scene.index.read.borrow()[&photo].clone();
    assert!(matches!(parts(&scene)[..], [Reading::Image(_)]));
    scene.index.sent.set(0);
    scene
        .library
        .add_tags(&[scene.photo], &["bicho de estimação"])
        .unwrap();
    let until = bring_up_to_date(&scene.reader(), &scene.index, Some(until)).unwrap();
    assert_eq!(scene.index.sent.get(), 1);
    assert_eq!(
        parts(&scene)[1],
        Reading::Text {
            title: "DSC_0042".into(),
            text: "bicho de estimação".into(),
            file: None,
        }
    );
    scene
        .library
        .remove_tag(&[scene.photo], "bicho de estimação")
        .unwrap();
    bring_up_to_date(&scene.reader(), &scene.index, Some(until)).unwrap();
    assert!(matches!(parts(&scene)[..], [Reading::Image(_)]));
}

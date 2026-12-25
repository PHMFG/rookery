#[path = "../examples/shelf.rs"]
#[expect(
    dead_code,
    reason = "the test calls the functions without going through main"
)]
mod shelf;

use std::fs;
use std::path::PathBuf;

use rookery_cli::Code;
use rookery_store::{Author, ItemId, Library, Rating};
use tempfile::TempDir;

struct Home {
    root: TempDir,
    library: Library,
    cat: ItemId,
    letter: ItemId,
}

impl Home {
    fn fresh() -> Self {
        let root = tempfile::tempdir().expect("the test folder is created");
        let folder = root.path().join("library");
        let mut library = Library::open_or_create(folder, Author::screen("shelf"))
            .expect("the library is created");
        let [cat, letter] = ["cat.txt", "letter.txt"].map(|name| {
            let source = root.path().join(name);
            fs::write(&source, name).expect("the test file is written");
            let added = library.add(&source).expect("the file is added");
            added.item()
        });
        library
            .add_tags(&[cat], &["street"])
            .and_then(|()| library.set_rating(&[cat], Rating::MAX))
            .expect("the cat gets organized");
        Self {
            root,
            library,
            cat,
            letter,
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("library")
    }
}

#[test]
fn search_returns_tag_rating_and_path() {
    let home = Home::fresh();
    let matches = shelf::matches(&home.folder(), "tag:street stars:5").expect("the search is read");
    let [cat] = matches.as_slice() else {
        unreachable!("only the cat has the tag");
    };
    let data = shelf::to_json(cat);
    assert_eq!(data["name"], "cat.txt");
    assert_eq!(data["tags"][0], "street");
    assert_eq!(data["rating"], 5);
    let original = data["path"].as_str().expect("the path is a string");
    assert_eq!(
        fs::read_to_string(original).ok().as_deref(),
        Some("cat.txt")
    );
}

#[test]
fn a_filter_with_a_wrong_value_says_what_to_type() {
    let home = Home::fresh();
    let failure = shelf::matches(&home.folder(), "type:cloud").expect_err("cloud is not a kind");
    assert_eq!(failure.code, Code::UsageError);
    assert!(!failure.next_step.is_empty());
}

#[test]
fn the_terminal_sees_what_was_selected_in_the_window() {
    let mut home = Home::fresh();
    let nothing_selected = shelf::selected(&home.folder()).expect("nothing is selected yet");
    assert!(nothing_selected.is_empty());
    shelf::remember_selected(&mut home.library, &[home.letter, home.cat])
        .expect("the selection is saved");
    let names: Vec<String> = shelf::selected(&home.folder())
        .expect("the selection is read")
        .into_iter()
        .map(|details| details.name)
        .collect();
    assert_eq!(names, ["letter.txt", "cat.txt"]);
}

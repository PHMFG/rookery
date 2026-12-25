#[path = "../examples/shelf.rs"]
#[expect(dead_code, reason = "o teste chama as funções sem passar pelo main")]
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
        let root = tempfile::tempdir().expect("a pasta de teste é criada");
        let folder = root.path().join("biblioteca");
        let mut library = Library::open_or_create(folder, Author::screen("estante"))
            .expect("a biblioteca é criada");
        let [cat, letter] = ["gato.txt", "carta.txt"].map(|name| {
            let source = root.path().join(name);
            fs::write(&source, name).expect("o arquivo de teste é escrito");
            let added = library.add(&source).expect("o arquivo é guardado");
            added.item()
        });
        library
            .add_tags(&[cat], &["rua"])
            .and_then(|()| library.set_rating(&[cat], Rating::MAX))
            .expect("o gato fica organizado");
        Self {
            root,
            library,
            cat,
            letter,
        }
    }

    fn folder(&self) -> PathBuf {
        self.root.path().join("biblioteca")
    }
}

#[test]
fn search_returns_tag_rating_and_path() {
    let home = Home::fresh();
    let matches = shelf::matches(&home.folder(), "tag:rua estrelas:5").expect("a busca é lida");
    let [cat] = matches.as_slice() else {
        unreachable!("só o gato tem a etiqueta");
    };
    let data = shelf::to_json(cat);
    assert_eq!(data["name"], "gato.txt");
    assert_eq!(data["tags"][0], "rua");
    assert_eq!(data["rating"], 5);
    let original = data["path"].as_str().expect("o caminho é um texto");
    assert_eq!(
        fs::read_to_string(original).ok().as_deref(),
        Some("gato.txt")
    );
}

#[test]
fn a_filter_with_a_wrong_value_says_what_to_type() {
    let home = Home::fresh();
    let failure = shelf::matches(&home.folder(), "tipo:nuvem").expect_err("nuvem não é um tipo");
    assert_eq!(failure.code, Code::UsageError);
    assert!(!failure.next_step.is_empty());
}

#[test]
fn the_terminal_sees_what_was_selected_in_the_window() {
    let mut home = Home::fresh();
    let nothing_selected = shelf::selected(&home.folder()).expect("ninguém escolheu ainda");
    assert!(nothing_selected.is_empty());
    shelf::remember_selected(&mut home.library, &[home.letter, home.cat])
        .expect("a escolha é guardada");
    let names: Vec<String> = shelf::selected(&home.folder())
        .expect("a escolha é lida")
        .into_iter()
        .map(|details| details.name)
        .collect();
    assert_eq!(names, ["carta.txt", "gato.txt"]);
}

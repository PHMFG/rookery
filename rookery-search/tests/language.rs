use std::fs;
use std::path::Path;

use rookery_search::{ParsedSearch, parse};
use rookery_store::{Author, FileKind, Folder, ItemId, Library, Period, Place, Rating, Rule};

fn parse_without_folders(source: &str) -> ParsedSearch {
    parse(source, &[]).expect("a leitura funciona")
}

fn rules(source: &str) -> Vec<Rule> {
    let parsed = parse_without_folders(source);
    assert_eq!(parsed.notices, [], "{source}");
    parsed.with_words().rules
}

#[test]
fn filters_in_portuguese_and_english_say_the_same() {
    for (portuguese, english) in [
        ("tipo:imagem", "type:image"),
        ("Etiqueta:rua", "tag:rua"),
        ("cor:azul", "color:blue"),
        ("avaliação:4", "rating:4"),
        ("maior:2mb", "larger:2mb"),
        ("menor:2mb", "smaller:2mb"),
        ("desde:2026", "since:2026"),
        ("até:hoje", "until:today"),
        ("sem:etiqueta", "without:tag"),
        ("formato:PNG", "format:png"),
    ] {
        assert_eq!(rules(portuguese), rules(english), "{portuguese}");
        assert_eq!(rules(portuguese).len(), 1, "{portuguese}");
    }
}

#[test]
fn words_filters_and_negations_are_separated() {
    let parsed = parse_without_folders(r#"gato "ao sol" tipo:foto -tag:rua -cachorro"#);
    assert_eq!(parsed.phrase, "gato ao sol");
    assert_eq!(
        parsed.words,
        [Rule::Text("gato".into()), Rule::Phrase("ao sol".into())]
    );
    assert_eq!(
        parsed.filters_only().rules,
        [
            Rule::FileKind(FileKind::Image),
            Rule::Not(Box::new(Rule::TagIgnoringAccents("rua".into()))),
            Rule::Not(Box::new(Rule::Text("cachorro".into()))),
        ]
    );
    assert_eq!(parsed.filters[1].source, "-tag:rua");
}

#[test]
fn a_day_becomes_a_start_and_an_end() {
    let day = Period::parse("2026-12-22").unwrap().unwrap();
    assert_eq!(
        rules("dia:2026-12-22"),
        [Rule::AddedSince(day.start), Rule::AddedUntil(day.end)]
    );
    assert!(matches!(
        &rules("-dia:hoje")[..],
        [Rule::Not(inner)] if matches!(&**inner, Rule::All(duas) if duas.len() == 2)
    ));
}

#[test]
fn a_value_that_does_not_exist_becomes_a_notice_and_does_not_filter() {
    for wrong in [
        "tipo:gato",
        "cor:azulado",
        "estrelas:9",
        "maior:grande",
        "desde:amanhã",
        "sem:nada",
        "em:casa",
        "pasta:Nenhuma",
        "tag:",
    ] {
        let parsed = parse_without_folders(wrong);
        assert_eq!(parsed.notices.len(), 1, "{wrong}");
        assert_eq!(parsed.notices[0].source, wrong);
        assert!(!parsed.notices[0].hint.is_empty());
        assert_eq!(parsed.with_words().rules, [], "{wrong}");
    }
}

#[test]
fn what_only_looks_like_a_filter_is_searched_as_text() {
    assert_eq!(rules("12:30"), [Rule::Text("12:30".into())]);
    assert_eq!(rules("https://exemplo.com").len(), 1);
}

#[test]
fn the_trash_is_a_place() {
    assert_eq!(parse_without_folders("em:lixeira").place, Place::Trash);
    assert_eq!(parse_without_folders("gato").place, Place::Library);
}

struct Fixture {
    library: Library,
    items: Vec<ItemId>,
}

fn fixture(root: &Path) -> Fixture {
    let mut library = Library::open_or_create(root.join("biblioteca"), Author::screen("teste"))
        .expect("a biblioteca é criada");
    let items = ["Gato preto.txt", "Gata ao Sol.md", "Pássaro.txt"]
        .iter()
        .map(|name| {
            let source = root.join(name);
            fs::write(&source, name.repeat(40)).expect("o arquivo é escrito");
            library.add(&source).expect("o arquivo é guardado").item()
        })
        .collect();
    Fixture { library, items }
}

#[test]
fn the_typed_search_finds_what_it_should_in_the_library() {
    let root = tempfile::tempdir().unwrap();
    let Fixture { mut library, items } = fixture(root.path());
    let trip = library.create_folder("Viagem", None).unwrap();
    let italy = library.create_folder("Itália", Some(trip)).unwrap();
    let other = library.create_folder("Itália", None).unwrap();
    library.add_to_folder(&items[..1], italy).unwrap();
    library.add_to_folder(&items[1..2], other).unwrap();
    library.add_tags(&items[..2], &["arte de rua"]).unwrap();
    library
        .set_rating(&items[2..], Rating::new(4).unwrap())
        .unwrap();
    let reader = library.reader().unwrap();
    let folders: Vec<Folder> = reader.folders().unwrap();
    for (source, expected) in [
        ("gat", vec![1, 0]),
        ("gato preto", vec![0]),
        ("preto gato", vec![0]),
        (r#""preto gato""#, vec![]),
        ("passaro", vec![2]),
        ("-gato", vec![2, 1]),
        (r#"tag:"Arte de Rua" formato:md"#, vec![1]),
        ("tag:“arte de rua” -formato:.md", vec![0]),
        ("pasta:viagem", vec![0]),
        ("pasta:viagem/italia", vec![0]),
        ("sem:pasta", vec![2]),
        ("sem:etiqueta estrelas:4", vec![2]),
        ("estrelas:5", vec![]),
        ("dia:hoje", vec![2, 1, 0]),
        ("-dia:hoje", vec![]),
        ("até:ontem", vec![]),
        ("maior:500b menor:1kb", vec![1, 0]),
        ("tipo:imagem", vec![]),
        ("", vec![2, 1, 0]),
    ] {
        let parsed = parse(source, &folders).unwrap();
        assert_eq!(parsed.notices, [], "{source}");
        let matches = reader.item_ids(&parsed.with_words()).unwrap();
        let expected: Vec<ItemId> = expected.iter().map(|which| items[*which]).collect();
        assert_eq!(matches, expected, "{source}");
    }
}

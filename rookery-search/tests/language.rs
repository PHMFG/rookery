use std::fs;
use std::path::Path;

use rookery_search::{ParsedSearch, parse};
use rookery_store::{Author, FileKind, Folder, ItemId, Library, Period, Place, Rating, Rule};

fn parse_without_folders(source: &str) -> ParsedSearch {
    parse(source, &[]).expect("parsing works")
}

fn rules(source: &str) -> Vec<Rule> {
    let parsed = parse_without_folders(source);
    assert_eq!(parsed.notices, [], "{source}");
    parsed.with_words().rules
}

#[test]
fn each_filter_word_makes_the_rule_it_names() {
    let since = Period::parse("2026").unwrap().unwrap().start;
    let until = Period::parse("today").unwrap().unwrap().end;
    let image = Rule::FileKind(FileKind::Image);
    let tag = Rule::TagIgnoringAccents("street".into());
    let blue = Rule::NearColor([40, 90, 215]);
    let rating = Rule::MinRating(Rating::new(4).unwrap());
    let png = Rule::Format("png".into());
    for (source, rule) in [
        ("type:image", image.clone()),
        ("Type:Photo", image),
        ("Tag:street", tag),
        ("color:blue", blue),
        ("rating:4", rating.clone()),
        ("stars:4", rating),
        ("larger:2mb", Rule::BytesAtLeast(2_000_000)),
        ("smaller:2mb", Rule::BytesAtMost(2_000_000)),
        ("since:2026", Rule::AddedSince(since)),
        ("until:today", Rule::AddedUntil(until)),
        ("without:tag", Rule::Untagged),
        ("without:folder", Rule::Unfiled),
        ("format:PNG", png.clone()),
        ("ext:png", png),
    ] {
        assert_eq!(rules(source), [rule], "{source}");
    }
}

#[test]
fn portuguese_words_are_not_filters() {
    for plain in [
        "tipo:imagem",
        "formato:png",
        "etiqueta:rua",
        "pasta:viagem",
        "cor:azul",
        "avaliação:4",
        "estrelas:4",
        "maior:2mb",
        "menor:2mb",
        "desde:2026",
        "até:hoje",
        "dia:2026",
        "data:2026",
        "sem:etiqueta",
        "em:lixeira",
    ] {
        assert_eq!(rules(plain), [Rule::Text(plain.into())], "{plain}");
        assert_eq!(parse_without_folders(plain).place, Place::Library);
    }
    for wrong in [
        "type:imagem",
        "color:azul",
        "since:hoje",
        "until:ontem",
        "without:etiqueta",
        "without:pasta",
        "in:lixeira",
    ] {
        let parsed = parse_without_folders(wrong);
        assert_eq!(parsed.notices.len(), 1, "{wrong}");
        assert_eq!(parsed.with_words().rules, [], "{wrong}");
        assert_eq!(parsed.place, Place::Library, "{wrong}");
    }
}

#[test]
fn words_filters_and_negations_are_separated() {
    let parsed = parse_without_folders(r#"cat "in the sun" type:photo -tag:street -dog"#);
    assert_eq!(parsed.phrase, "cat in the sun");
    assert_eq!(
        parsed.words,
        [Rule::Text("cat".into()), Rule::Phrase("in the sun".into())]
    );
    assert_eq!(
        parsed.filters_only().rules,
        [
            Rule::FileKind(FileKind::Image),
            Rule::Not(Box::new(Rule::TagIgnoringAccents("street".into()))),
            Rule::Not(Box::new(Rule::Text("dog".into()))),
        ]
    );
    assert_eq!(parsed.filters[1].source, "-tag:street");
}

#[test]
fn a_day_becomes_a_start_and_an_end() {
    let day = Period::parse("2026-12-22").unwrap().unwrap();
    assert_eq!(
        rules("date:2026-12-22"),
        [Rule::AddedSince(day.start), Rule::AddedUntil(day.end)]
    );
    assert!(matches!(
        &rules("-date:today")[..],
        [Rule::Not(inner)] if matches!(&**inner, Rule::All(both) if both.len() == 2)
    ));
}

#[test]
fn a_value_that_does_not_exist_becomes_a_notice_and_does_not_filter() {
    for wrong in [
        "type:cat",
        "color:bluish",
        "stars:9",
        "larger:big",
        "since:tomorrow",
        "without:nothing",
        "in:home",
        "folder:Itália",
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
    assert_eq!(rules("https://example.com").len(), 1);
}

#[test]
fn the_trash_is_a_place() {
    assert_eq!(parse_without_folders("in:trash").place, Place::Trash);
    assert_eq!(parse_without_folders("cat").place, Place::Library);
}

struct Fixture {
    library: Library,
    items: Vec<ItemId>,
}

fn fixture(root: &Path) -> Fixture {
    let mut library = Library::open_or_create(root.join("library"), Author::screen("test"))
        .expect("the library is created");
    let items = ["Black cat.txt", "Cats in the Sun.md", "Pássaro.txt"]
        .iter()
        .map(|name| {
            let source = root.join(name);
            fs::write(&source, name.repeat(40)).expect("the file is written");
            library.add(&source).expect("the file is added").item()
        })
        .collect();
    Fixture { library, items }
}

#[test]
fn the_typed_search_finds_what_it_should_in_the_library() {
    let root = tempfile::tempdir().unwrap();
    let Fixture { mut library, items } = fixture(root.path());
    let trip = library.create_folder("Trip", None).unwrap();
    let italy = library.create_folder("Itália", Some(trip)).unwrap();
    let other = library.create_folder("Itália", None).unwrap();
    library.add_to_folder(&items[..1], italy).unwrap();
    library.add_to_folder(&items[1..2], other).unwrap();
    library.add_tags(&items[..2], &["street art"]).unwrap();
    library
        .set_rating(&items[2..], Rating::new(4).unwrap())
        .unwrap();
    let reader = library.reader().unwrap();
    let folders: Vec<Folder> = reader.folders().unwrap();
    for (source, expected) in [
        ("cat", vec![1, 0]),
        ("black cat", vec![0]),
        ("cat black", vec![0]),
        (r#""cat black""#, vec![]),
        ("passaro", vec![2]),
        ("-black", vec![2, 1]),
        (r#"tag:"Street Art" format:md"#, vec![1]),
        ("tag:“street art” -format:.md", vec![0]),
        ("folder:trip", vec![0]),
        ("folder:trip/italia", vec![0]),
        ("without:folder", vec![2]),
        ("without:tag stars:4", vec![2]),
        ("stars:5", vec![]),
        ("date:today", vec![2, 1, 0]),
        ("-date:today", vec![]),
        ("until:yesterday", vec![]),
        ("larger:500b smaller:1kb", vec![1, 0]),
        ("type:image", vec![]),
        ("", vec![2, 1, 0]),
    ] {
        let parsed = parse(source, &folders).unwrap();
        assert_eq!(parsed.notices, [], "{source}");
        let matches = reader.item_ids(&parsed.with_words()).unwrap();
        let expected: Vec<ItemId> = expected.iter().map(|which| items[*which]).collect();
        assert_eq!(matches, expected, "{source}");
    }
}

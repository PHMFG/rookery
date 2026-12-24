mod common;

use common::{add_text, folder, image, open};
use rookery_store::{Combine, FileKind, ItemId, Library, Place, Query, Rating, Rule, SortOrder};

fn find(library: &Library, rules: &[Rule]) -> Vec<ItemId> {
    let query = Query {
        rules: rules.to_vec(),
        sort: SortOrder::Oldest,
        ..Query::default()
    };
    let reader = library.reader().expect("o teste prepara o que precisa");
    let matches = reader
        .item_ids(&query)
        .expect("o teste prepara o que precisa");
    assert_eq!(
        reader.count(&query).expect("o teste prepara o que precisa"),
        matches.len()
    );
    assert_eq!(
        reader
            .find(&query)
            .expect("o teste prepara o que precisa")
            .len(),
        matches.len()
    );
    matches
}

fn find_text(library: &Library, text: &str) -> Vec<ItemId> {
    find(library, &[Rule::Text(text.into())])
}

#[test]
fn text_finds_name_tag_and_note_ignoring_accents() {
    let inside = folder();
    let mut library = open(inside.path());
    let name = add_text(&mut library, "Pássaro azul.txt", "um");
    let tag = add_text(&mut library, "b.txt", "dois");
    let note = add_text(&mut library, "c.txt", "três");
    library.add_tags(&[tag], &["PÁSSARO"]).unwrap();
    library.set_note(note, "vi um passaro hoje").unwrap();
    assert_eq!(find_text(&library, "passaro"), [name, tag, note]);
    assert_eq!(find_text(&library, "PÁSSARO"), [name, tag, note]);
    assert_eq!(find_text(&library, "ssar"), [name, tag, note]);
    assert_eq!(find_text(&library, "azul pássaro"), [name]);
}

#[test]
fn one_or_two_letters_also_find() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "Pé.txt", "um");
    add_text(&mut library, "mão.txt", "dois");
    assert_eq!(find_text(&library, "pé"), [item]);
    assert_eq!(find_text(&library, "p"), [item]);
    assert_eq!(find_text(&library, "").len(), 2);
}

#[test]
fn index_symbols_are_plain_text() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "50% \"off\" * AND -gato.txt", "um");
    for searched in ["\"off\"", "50%", "* AND", "-gato", "off\""] {
        assert_eq!(find_text(&library, searched), [item], "{searched}");
    }
    assert!(find_text(&library, "nome:gato OR").is_empty());
}

#[test]
fn search_text_follows_renaming_and_removing_a_tag() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "gato.txt", "um");
    library.add_tags(&[item], &["felino"]).unwrap();
    library.rename(item, "cachorro.txt").unwrap();
    library.remove_tag(&[item], "Felino").unwrap();
    assert!(find_text(&library, "gato").is_empty());
    assert!(find_text(&library, "felino").is_empty());
    assert_eq!(find_text(&library, "cachorro"), [item]);
    library.undo().unwrap();
    library.undo().unwrap();
    assert_eq!(find_text(&library, "gato felino"), [item]);
}

#[test]
fn filters_combine_with_all_or_any_rule() {
    let inside = folder();
    let mut library = open(inside.path());
    let note = add_text(&mut library, "nota.txt", "um");
    let film = add_text(&mut library, "filme.MP4", "dois dois");
    let loose = add_text(&mut library, "solto.bin", "três três três");
    library.add_tags(&[note, film], &["casa"]).unwrap();
    library.set_rating(&[film], Rating::MAX).unwrap();
    let parent = library.create_folder("Mãe", None).unwrap();
    let child = library.create_folder("Filha", Some(parent)).unwrap();
    library.add_to_folder(&[film], child).unwrap();
    let cases: [(Rule, Vec<ItemId>); 10] = [
        (Rule::FileKind(FileKind::Video), vec![film]),
        (Rule::Format(".mp4".into()), vec![film]),
        (Rule::Tag("CASA".into()), vec![note, film]),
        (Rule::Untagged, vec![loose]),
        (Rule::Folder(parent), vec![film]),
        (Rule::Unfiled, vec![note, loose]),
        (Rule::MinRating(Rating::MAX), vec![film]),
        (Rule::BytesAtLeast(9), vec![film, loose]),
        (Rule::BytesAtMost(2), vec![note]),
        (Rule::Not(Box::new(Rule::Tag("casa".into()))), vec![loose]),
    ];
    for (rule, expected) in cases {
        assert_eq!(
            find(&library, std::slice::from_ref(&rule)),
            expected,
            "{rule:?}"
        );
    }
    let two = [Rule::Tag("casa".into()), Rule::FileKind(FileKind::Video)];
    assert_eq!(find(&library, &two), [film]);
    let any = Query {
        rules: two.to_vec(),
        combine: Combine::Any,
        ..Query::default()
    };
    assert_eq!(library.reader().unwrap().count(&any).unwrap(), 2);
}

#[test]
fn near_blue_brings_the_blues_and_leaves_the_reds() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let mut add = |name: &str, color| {
        library
            .add(&image(outside.path(), name, color))
            .unwrap()
            .item()
    };
    let blue = add("azul.png", [30, 60, 220]);
    let navy = add("marinho.png", [20, 40, 150]);
    add("vermelho.png", [220, 30, 30]);
    add("cinza.png", [128, 128, 128]);
    assert_eq!(
        find(&library, &[Rule::NearColor([25, 50, 200])]),
        [blue, navy]
    );
}

#[test]
fn trash_and_library_do_not_mix() {
    let inside = folder();
    let mut library = open(inside.path());
    let kept = add_text(&mut library, "gato um.txt", "um");
    let removed = add_text(&mut library, "gato dois.txt", "dois");
    library.move_to_trash(&[removed]).unwrap();
    let query = Query::default().with(Rule::Text("gato".into()));
    let reader = library.reader().unwrap();
    assert_eq!(reader.item_ids(&query).unwrap(), [kept]);
    let trash = Query {
        place: Place::Trash,
        ..query
    };
    assert_eq!(reader.item_ids(&trash).unwrap(), [removed]);
}

#[test]
fn each_sort_order_changes_the_list() {
    let inside = folder();
    let mut library = open(inside.path());
    let b = add_text(&mut library, "b.txt", "um dois três");
    let a = add_text(&mut library, "A.txt", "um");
    let c = add_text(&mut library, "c.txt", "um dois");
    library.set_rating(&[c], Rating::MAX).unwrap();
    let reader = library.reader().unwrap();
    for (sort, expected) in [
        (SortOrder::Newest, [c, a, b]),
        (SortOrder::Oldest, [b, a, c]),
        (SortOrder::Name, [a, b, c]),
        (SortOrder::Largest, [b, c, a]),
        (SortOrder::TopRated, [c, a, b]),
    ] {
        let query = Query {
            sort,
            ..Query::default()
        };
        assert_eq!(reader.item_ids(&query).unwrap(), expected, "{sort:?}");
    }
}

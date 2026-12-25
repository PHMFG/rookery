mod common;

use common::{add_text, folder, image, open};
use rookery_store::{
    Combine, FileKind, FolderId, ItemId, Library, Place, Query, Rating, Rule, SortOrder,
};

fn find(library: &Library, rules: &[Rule]) -> Vec<ItemId> {
    let query = Query {
        rules: rules.to_vec(),
        sort: SortOrder::Oldest,
        ..Query::default()
    };
    let reader = library.reader().expect("the test sets up what it needs");
    let matches = reader
        .item_ids(&query)
        .expect("the test sets up what it needs");
    assert_eq!(
        reader
            .count(&query)
            .expect("the test sets up what it needs"),
        matches.len()
    );
    assert_eq!(
        reader
            .find(&query)
            .expect("the test sets up what it needs")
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
    let name = add_text(&mut library, "Pássaro blue.txt", "one");
    let tag = add_text(&mut library, "b.txt", "two");
    let note = add_text(&mut library, "c.txt", "three");
    library.add_tags(&[tag], &["PÁSSARO"]).unwrap();
    library.set_note(note, "saw a passaro today").unwrap();
    assert_eq!(find_text(&library, "passaro"), [name, tag, note]);
    assert_eq!(find_text(&library, "PÁSSARO"), [name, tag, note]);
    assert_eq!(find_text(&library, "ssar"), [name, tag, note]);
    assert_eq!(find_text(&library, "blue pássaro"), [name]);
}

#[test]
fn one_or_two_letters_also_find() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "Pé.txt", "one");
    add_text(&mut library, "mão.txt", "two");
    assert_eq!(find_text(&library, "pé"), [item]);
    assert_eq!(find_text(&library, "p"), [item]);
    assert_eq!(find_text(&library, "").len(), 2);
}

#[test]
fn index_symbols_are_plain_text() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "50% \"off\" * AND -cat.txt", "one");
    for searched in ["\"off\"", "50%", "* AND", "-cat", "off\""] {
        assert_eq!(find_text(&library, searched), [item], "{searched}");
    }
    assert!(find_text(&library, "name:cat OR").is_empty());
}

#[test]
fn search_text_follows_renaming_and_removing_a_tag() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "cat.txt", "one");
    library.add_tags(&[item], &["feline"]).unwrap();
    library.rename(item, "dog.txt").unwrap();
    library.remove_tag(&[item], "Feline").unwrap();
    assert!(find_text(&library, "cat").is_empty());
    assert!(find_text(&library, "feline").is_empty());
    assert_eq!(find_text(&library, "dog"), [item]);
    library.undo().unwrap();
    library.undo().unwrap();
    assert_eq!(find_text(&library, "cat feline"), [item]);
}

#[test]
fn filters_combine_with_all_or_any_rule() {
    let inside = folder();
    let mut library = open(inside.path());
    let note = add_text(&mut library, "note.txt", "one");
    let film = add_text(&mut library, "film.MP4", "two two");
    let loose = add_text(&mut library, "loose.bin", "three three three");
    library.add_tags(&[note, film], &["home"]).unwrap();
    library.set_rating(&[film], Rating::MAX).unwrap();
    let parent = library.create_folder("Mãe", None).unwrap();
    let child = library.create_folder("Child", Some(parent)).unwrap();
    library.add_to_folder(&[film], child).unwrap();
    let cases: [(Rule, Vec<ItemId>); 10] = [
        (Rule::FileKind(FileKind::Video), vec![film]),
        (Rule::Format(".mp4".into()), vec![film]),
        (Rule::Tag("HOME".into()), vec![note, film]),
        (Rule::Untagged, vec![loose]),
        (Rule::Folder(parent), vec![film]),
        (Rule::Unfiled, vec![note, loose]),
        (Rule::MinRating(Rating::MAX), vec![film]),
        (Rule::BytesAtLeast(7), vec![film, loose]),
        (Rule::BytesAtMost(3), vec![note]),
        (Rule::Not(Box::new(Rule::Tag("home".into()))), vec![loose]),
    ];
    for (rule, expected) in cases {
        assert_eq!(
            find(&library, std::slice::from_ref(&rule)),
            expected,
            "{rule:?}"
        );
    }
    let two = [Rule::Tag("home".into()), Rule::FileKind(FileKind::Video)];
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
    let blue = add("blue.png", [30, 60, 220]);
    let navy = add("navy.png", [20, 40, 150]);
    add("red.png", [220, 30, 30]);
    add("gray.png", [128, 128, 128]);
    assert_eq!(
        find(&library, &[Rule::NearColor([25, 50, 200])]),
        [blue, navy]
    );
}

#[test]
fn trash_and_library_do_not_mix() {
    let inside = folder();
    let mut library = open(inside.path());
    let kept = add_text(&mut library, "cat one.txt", "one");
    let removed = add_text(&mut library, "cat two.txt", "two");
    library.move_to_trash(&[removed]).unwrap();
    let query = Query::default().with(Rule::Text("cat".into()));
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
    let b = add_text(&mut library, "b.txt", "one two three");
    let a = add_text(&mut library, "A.txt", "one");
    let c = add_text(&mut library, "c.txt", "one two");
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

#[test]
fn the_words_of_a_saved_search_stay_the_same() {
    let rules = vec![
        Rule::Text("a".into()),
        Rule::Phrase("b".into()),
        Rule::FileKind(FileKind::Model3d),
        Rule::Format("png".into()),
        Rule::Tag("c".into()),
        Rule::TagIgnoringAccents("d".into()),
        Rule::Untagged,
        Rule::Folder(FolderId::from_bytes([0; 16])),
        Rule::Unfiled,
        Rule::MinRating(Rating::MAX),
        Rule::NearColor([1, 2, 3]),
        Rule::BytesAtLeast(4),
        Rule::BytesAtMost(5),
        Rule::AddedSince(6),
        Rule::AddedUntil(7),
        Rule::Not(Box::new(Rule::Untagged)),
        Rule::All(vec![Rule::Untagged]),
        Rule::Any(vec![Rule::Unfiled]),
    ];
    let query = Query {
        rules,
        combine: Combine::Any,
        place: Place::Trash,
        sort: SortOrder::TopRated,
    };
    let saved = concat!(
        r#"{"rules":[{"text":"a"},{"phrase":"b"},{"file_kind":"model3d"},{"format":"png"},"#,
        r#"{"tag":"c"},{"tag_ignoring_accents":"d"},"untagged","#,
        r#"{"folder":"00000000-0000-0000-0000-000000000000"},"unfiled",{"min_rating":5},"#,
        r#"{"near_color":[1,2,3]},{"bytes_at_least":4},{"bytes_at_most":5},{"added_since":6},"#,
        r#"{"added_until":7},{"not":"untagged"},{"all":["untagged"]},{"any":["unfiled"]}],"#,
        r#""combine":"any","place":"trash","sort":"top_rated"}"#
    );
    assert_eq!(serde_json::to_string(&query).unwrap(), saved);
    assert_eq!(serde_json::from_str::<Query>(saved).unwrap(), query);
}

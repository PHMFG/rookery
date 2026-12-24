mod common;

use std::time::Duration;

use common::{add_text, folder, image, open};
use rookery_store::{ItemEntry, Query, Rule, Sequence, SortOrder};

fn sequences(entries: &[ItemEntry]) -> impl Iterator<Item = Sequence> {
    entries.iter().map(|entry| entry.sequence)
}

#[test]
fn name_and_format_follow_the_list_order() {
    let inside = folder();
    let mut library = open(inside.path());
    for (name, content) in [
        ("céu.txt", "um"),
        ("ação.md", "dois"),
        ("sem formato", "três"),
    ] {
        add_text(&mut library, name, content);
    }
    let outside = folder();
    let photo = image(outside.path(), "gralha azul.png", [1, 2, 3]);
    library.add(&photo).unwrap();
    let reader = library.reader().unwrap();
    for sort in [SortOrder::Name, SortOrder::Newest, SortOrder::Largest] {
        let query = Query {
            sort,
            ..Query::default()
        };
        let (entries, names) = reader.find_with_names(&query).unwrap();
        assert_eq!(entries, reader.find(&query).unwrap());
        assert_eq!(names, reader.names(sequences(&entries)).unwrap());
        assert_eq!(names.total(), 4);
        for (index, entry) in entries.iter().enumerate() {
            let item = reader.item_id(entry.sequence).unwrap();
            let details = reader.details(item).unwrap();
            assert_eq!(names.name(index), details.name);
            assert_eq!(names.format(index), details.format);
        }
    }
}

#[test]
fn only_the_names_of_what_the_search_finds_come_back() {
    let inside = folder();
    let mut library = open(inside.path());
    add_text(&mut library, "gato.txt", "um");
    add_text(&mut library, "rua.txt", "dois");
    let cats = Query::default().with(Rule::Text("gato".into()));
    let reader = library.reader().unwrap();
    let (entries, names) = reader.find_with_names(&cats).unwrap();
    assert_eq!((entries.len(), names.total()), (1, 1));
    assert_eq!(names.name(0), "gato.txt");
}

#[test]
fn an_item_deleted_between_the_two_reads_does_not_shift_the_others() {
    let inside = folder();
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "um");
    let trashed = add_text(&mut library, "b.txt", "dois");
    add_text(&mut library, "c.txt", "três");
    let reader = library.reader().unwrap();
    let oldest_first = Query {
        sort: SortOrder::Oldest,
        ..Query::default()
    };
    let entries = reader.find(&oldest_first).unwrap();
    library.move_to_trash(&[trashed]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    let names = reader.names(sequences(&entries)).unwrap();
    let read_results: Vec<&str> = (0..names.total())
        .map(|where_clause| names.name(where_clause))
        .collect();
    assert_eq!(read_results, ["a.txt", "", "c.txt"]);
    assert_eq!(names.format(1), "");
}

#[test]
fn an_index_outside_the_list_has_no_name() {
    let inside = folder();
    let mut library = open(inside.path());
    add_text(&mut library, "a.txt", "um");
    let (_, names) = library
        .reader()
        .unwrap()
        .find_with_names(&Query::default())
        .unwrap();
    assert_eq!((names.name(1), names.format(1)), ("", ""));
    assert_eq!((names.name(usize::MAX), names.format(9)), ("", ""));
}

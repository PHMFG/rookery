mod common;

use std::fs;
use std::time::Duration;

use common::{add_text, folder, image, open, open_as, text};
use rookery_store::{Author, Channel, Error, ItemId, Library, OperationKind, Query, Rating, Rule};
use rusqlite::Connection;

fn tags(library: &Library, item: ItemId) -> Vec<String> {
    library
        .reader()
        .expect("the test sets up what it needs")
        .details(item)
        .expect("the test sets up what it needs")
        .tags
}

#[test]
fn an_item_sits_in_several_folders_without_being_copied() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let trip = library.create_folder("Trip", None).unwrap();
    let beach = library.create_folder("Beach", Some(trip)).unwrap();
    library.add_to_folder(&[item], trip).unwrap();
    library.add_to_folder(&[item], beach).unwrap();
    let reader = library.reader().unwrap();
    assert_eq!(reader.details(item).unwrap().folders, [beach, trip]);
    assert!(
        reader
            .folders()
            .unwrap()
            .iter()
            .all(|folder| folder.items == 1)
    );
    assert_eq!(common::files(&inside.path().join("originais")).len(), 1);
}

#[test]
fn a_folder_cannot_go_inside_itself() {
    let inside = folder();
    let mut library = open(inside.path());
    let grandma = library.create_folder("Grandparent", None).unwrap();
    let parent = library.create_folder("Parent", Some(grandma)).unwrap();
    let child = library.create_folder("Child", Some(parent)).unwrap();
    for destination in [grandma, parent, child] {
        assert!(matches!(
            library.move_folder(grandma, Some(destination)),
            Err(Error::FolderInsideItself)
        ));
    }
    library.move_folder(child, Some(grandma)).unwrap();
}

#[test]
fn deleting_a_folder_takes_the_folders_inside_and_never_the_items() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let parent = library.create_folder("Parent", None).unwrap();
    let child = library.create_folder("Child", Some(parent)).unwrap();
    library.add_to_folder(&[item], child).unwrap();
    library.delete_folder(parent).unwrap();
    let reader = library.reader().unwrap();
    assert!(reader.folders().unwrap().is_empty());
    assert_eq!(reader.total().unwrap(), 1);
    library.restore_folder(parent).unwrap();
    assert_eq!(reader.folders().unwrap().len(), 2);
    assert_eq!(reader.details(item).unwrap().folders, [child]);
}

#[test]
fn a_folder_is_found_by_name_with_the_same_rule_used_to_write_it() {
    let inside = folder();
    let mut library = open(inside.path());
    let reader = library.reader().unwrap();
    let find = |name: &str, parent| reader.find_folder(name, parent).unwrap();

    let vacation = library
        .create_folder("Fe\u{301}rias  de   verão", None)
        .unwrap();
    for written in [
        "Férias de verão",
        "Fe\u{301}rias de vera\u{303}o",
        "  Férias   de verão ",
    ] {
        assert_eq!(find(written, None), Some(vacation), "{written:?}");
    }
    assert_eq!(find("Ferias de verao", None), None);
    assert_eq!(find("  ", None), None);

    let grandma = library.create_folder("Avô", None).unwrap();
    assert_eq!(find("Avó", None), None);
    assert_eq!(find("Férias de verão", Some(grandma)), None);
    let inner = library
        .create_folder("Férias de verão", Some(grandma))
        .unwrap();
    assert_eq!(find("Férias de verão", Some(grandma)), Some(inner));
    assert_eq!(find("Férias de verão", None), Some(vacation));

    let duplicate = library.create_folder("Avô", None).unwrap();
    assert_eq!(find("Avô", None), Some(grandma), "the oldest one wins");
    library.delete_folder(grandma).unwrap();
    assert_eq!(find("Avô", None), Some(duplicate));
    assert_eq!(find("Férias de verão", Some(grandma)), None);
}

#[test]
fn a_tag_is_not_duplicated_because_of_capitals_or_spaces() {
    let inside = folder();
    let mut library = open(inside.path());
    let one = add_text(&mut library, "a.txt", "one");
    let two = add_text(&mut library, "b.txt", "two");
    library.add_tags(&[one], &["Pôr do sol"]).unwrap();
    library.add_tags(&[two], &["  pôr  do SOL "]).unwrap();
    let all = library.reader().unwrap().tags().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].name.as_str(), all[0].items), ("Pôr do sol", 2));
}

#[test]
fn renaming_to_an_existing_tag_merges_the_two() {
    let inside = folder();
    let mut library = open(inside.path());
    let one = add_text(&mut library, "a.txt", "one");
    let two = add_text(&mut library, "b.txt", "two");
    library.add_tags(&[one, two], &["cat"]).unwrap();
    library.add_tags(&[two], &["feline"]).unwrap();
    library.rename_tag("cat", "Feline").unwrap();
    assert_eq!(tags(&library, one), ["feline"]);
    assert_eq!(tags(&library, two), ["feline"]);
    library.undo().unwrap();
    assert_eq!(tags(&library, one), ["cat"]);
    assert_eq!(tags(&library, two), ["cat", "feline"]);
}

#[test]
fn an_empty_name_is_refused() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    assert!(matches!(library.rename(item, "  "), Err(Error::EmptyName)));
    assert!(matches!(
        library.create_folder("", None),
        Err(Error::EmptyName)
    ));
    assert!(matches!(
        library.add_tags(&[item], &["\u{301}"]),
        Err(Error::EmptyName)
    ));
    assert!(tags(&library, item).is_empty());
}

#[test]
fn a_whole_batch_is_reverted_by_one_undo() {
    let inside = folder();
    let mut library = open(inside.path());
    let items: Vec<_> = (0..50)
        .map(|number| add_text(&mut library, &format!("{number}.txt"), &number.to_string()))
        .collect();
    library.add_tags(&items, &["street", "night"]).unwrap();
    assert_eq!(library.undo().unwrap(), OperationKind::AddTags);
    assert!(library.reader().unwrap().tags().unwrap().is_empty());
    assert_eq!(library.redo().unwrap(), OperationKind::AddTags);
    assert!(items.iter().all(|item| tags(&library, *item).len() == 2));
}

fn names(library: &Library, items: &[ItemId]) -> Vec<String> {
    let reader = library.reader().expect("the test sets up what it needs");
    items
        .iter()
        .map(|item| reader.details(*item).expect("the item exists").name)
        .collect()
}

fn matches(library: &Library, text: &str) -> usize {
    library
        .reader()
        .and_then(|reader| reader.count(&Query::default().with(Rule::Text(text.to_owned()))))
        .expect("the test sets up what it needs")
}

#[test]
fn a_hundred_new_names_are_reverted_by_one_undo() {
    let inside = folder();
    let mut library = open(inside.path());
    let items: Vec<_> = (0..100)
        .map(|number| {
            let content = number.to_string();
            add_text(&mut library, &format!("IMG_{number}.txt"), &content)
        })
        .collect();
    let before = names(&library, &items);
    let new_names: Vec<_> = items
        .iter()
        .zip(1..)
        .map(|(item, number)| (*item, format!("Beach {number:03}.txt")))
        .collect();
    library.rename_many(&new_names).unwrap();
    let written: Vec<_> = new_names.iter().map(|(_, name)| name.clone()).collect();
    assert_eq!(names(&library, &items), written);
    assert_eq!(
        (matches(&library, "beach"), matches(&library, "img_")),
        (100, 0)
    );
    let last = &library.reader().unwrap().history(1).unwrap()[0];
    assert_eq!((last.kind, last.items), (OperationKind::Rename, 100));
    assert_eq!(library.undo().unwrap(), OperationKind::Rename);
    assert_eq!(names(&library, &items), before);
    assert_eq!(
        (matches(&library, "beach"), matches(&library, "img_")),
        (0, 100)
    );
    assert_eq!(library.redo().unwrap(), OperationKind::Rename);
    assert_eq!(names(&library, &items), written);
}

#[test]
fn one_bad_name_in_the_middle_changes_none() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let deleted = add_text(&mut library, "b.txt", "two");
    library.move_to_trash(&[deleted]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    let before = library.reader().unwrap().history(1).unwrap();
    assert!(matches!(
        library.rename_many(&[(item, "new.txt"), (item, " ")]),
        Err(Error::EmptyName)
    ));
    assert!(matches!(
        library.rename_many(&[(item, "new.txt"), (deleted, "another.txt")]),
        Err(Error::ItemNotFound)
    ));
    assert_eq!(names(&library, &[item]), ["a.txt"]);
    assert_eq!(library.reader().unwrap().history(1).unwrap(), before);
}

#[test]
fn two_items_can_swap_names() {
    let inside = folder();
    let mut library = open(inside.path());
    let items = [
        add_text(&mut library, "a.txt", "one"),
        add_text(&mut library, "b.txt", "two"),
    ];
    let swapped = [(items[0], "b.txt"), (items[1], "a.txt")];
    library.rename_many(&swapped).unwrap();
    assert_eq!(names(&library, &items), ["b.txt", "a.txt"]);
    library.undo().unwrap();
    assert_eq!(names(&library, &items), ["a.txt", "b.txt"]);
}

#[test]
fn undo_and_redo_go_through_every_operation_kind() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let other = text(outside.path(), "other.txt", "two");
    let other = Library::prepare(inside.path(), &other).unwrap();
    let folder = library.create_folder("Parent", None).unwrap();
    library.rename(item, "b.txt").unwrap();
    library.set_note(item, "remember this").unwrap();
    library.set_rating(&[item], Rating::MAX).unwrap();
    library.add_tags(&[item], &["street"]).unwrap();
    library.add_to_folder(&[item], folder).unwrap();
    library.replace_content(item, &other).unwrap();
    library.rename_folder(folder, "Aunt").unwrap();
    library.save_query("Streets", &Query::default()).unwrap();
    library.move_to_trash(&[item]).unwrap();
    let reader = library.reader().unwrap();
    let after = reader.details(item).unwrap();
    let mut operations = 0;
    while library.undo().is_ok() {
        operations += 1;
    }
    assert_eq!(operations, 11);
    let before = reader.details(item).unwrap();
    assert_eq!((before.name.as_str(), before.note.as_str()), ("a.txt", ""));
    assert_eq!(
        (before.versions, before.tags.len(), before.folders.len()),
        (0, 0, 0)
    );
    assert!(before.trashed_at.is_some());
    assert!(reader.folders().unwrap().is_empty());
    assert!(reader.saved_queries().unwrap().is_empty());
    while library.redo().is_ok() {
        operations -= 1;
    }
    assert_eq!(operations, 0);
    assert_eq!(reader.details(item).unwrap(), after);
}

#[test]
fn a_new_change_discards_what_could_be_redone() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    library.rename(item, "b.txt").unwrap();
    library.undo().unwrap();
    library.rename(item, "c.txt").unwrap();
    assert!(matches!(library.redo(), Err(Error::NothingToUndo)));
}

#[test]
fn undo_does_not_override_what_another_app_changed() {
    let inside = folder();
    let mut one = open_as(inside.path(), Author::screen("one"));
    let mut two = open_as(inside.path(), Author::screen("two"));
    let item = add_text(&mut one, "a.txt", "one");
    one.set_note(item, "note").unwrap();
    one.rename(item, "from-one.txt").unwrap();
    two.rename(item, "from-two.txt").unwrap();
    assert!(matches!(one.undo(), Err(Error::ChangedSince)));
    let reader = one.reader().unwrap();
    assert_eq!(reader.details(item).unwrap().name, "from-two.txt");
    assert_eq!(one.undo().unwrap(), OperationKind::SetNote);
    assert_eq!(reader.details(item).unwrap().note, "");
}

#[test]
fn history_fills_the_limit_when_there_are_operations_from_a_newer_version() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    for name in ["b.txt", "c.txt", "d.txt"] {
        library.rename(item, name).unwrap();
    }
    Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .execute("UPDATE operacao SET gesto = 200 WHERE numero > 2", [])
        .unwrap();
    let reader = library.reader().unwrap();
    let operations = |limit| -> Vec<OperationKind> {
        let history = reader.history(limit).unwrap();
        history.iter().map(|operation| operation.kind).collect()
    };
    assert_eq!(operations(1), [OperationKind::Rename]);
    assert_eq!(operations(9), [OperationKind::Rename, OperationKind::Add]);
}

#[test]
fn history_says_who_changed_and_through_which_channel() {
    let inside = folder();
    let mut screen = open_as(inside.path(), Author::screen("one"));
    let mut terminal = open_as(inside.path(), Author::terminal("one"));
    let item = add_text(&mut screen, "a.txt", "one");
    terminal.add_tags(&[item], &["street"]).unwrap();
    let history = screen.reader().unwrap().history(10).unwrap();
    let summary: Vec<_> = history
        .iter()
        .map(|operation| (operation.channel, operation.kind, operation.items))
        .collect();
    assert_eq!(
        summary,
        [
            (Channel::Terminal, OperationKind::AddTags, 1),
            (Channel::Screen, OperationKind::Add, 1)
        ]
    );
}

#[test]
fn replacing_the_content_keeps_the_previous_version() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = library
        .add(&image(outside.path(), "a.png", [1, 2, 3]))
        .unwrap()
        .item();
    let previous = library.original_path(item).unwrap();
    let before = fs::read(&previous).unwrap();
    let edited = image(outside.path(), "b.png", [200, 2, 3]);
    let edited = Library::prepare(inside.path(), &edited).unwrap();
    library.replace_content(item, &edited).unwrap();
    assert_ne!(library.original_path(item).unwrap(), previous);
    assert_eq!(fs::read(&previous).unwrap(), before);
    assert_eq!(library.reader().unwrap().details(item).unwrap().versions, 1);
    library.undo().unwrap();
    assert_eq!(library.original_path(item).unwrap(), previous);
}

#[test]
fn a_saved_query_stays_the_same_after_closing() {
    let inside = folder();
    let query = Query::default()
        .with(Rule::Text("cat".into()))
        .with(Rule::MinRating(Rating::MAX))
        .with(Rule::Not(Box::new(Rule::Untagged)));
    open(inside.path()).save_query("Good cats", &query).unwrap();
    let rescued = open(inside.path())
        .reader()
        .unwrap()
        .saved_queries()
        .unwrap();
    assert_eq!(rescued[0].query, query);
}

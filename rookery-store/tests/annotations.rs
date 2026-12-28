mod common;

use std::fs;
use std::time::Duration;

use common::{add_text, folder, image, open, open_as};
use rookery_store::{
    Annotation, Author, CheckDepth, Error, ItemId, Library, OperationKind, Query, Rule, Spot, check,
};
use rusqlite::Connection;

fn point(x: f32, y: f32) -> Spot {
    Spot::new(x, y).expect("the spot falls on the image")
}

fn annotations(library: &Library, item: ItemId) -> Vec<Annotation> {
    library
        .reader()
        .and_then(|reader| reader.annotations(item))
        .expect("the library opens")
}

fn find(library: &Library, text: &str) -> Vec<ItemId> {
    library
        .reader()
        .and_then(|reader| reader.item_ids(&Query::default().with(Rule::Text(text.to_owned()))))
        .expect("the library opens")
}

#[test]
fn each_annotation_change_is_reverted_by_one_undo() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let mut stages = vec![annotations(&library, item)];
    let id = library
        .create_annotation(item, point(0.25, 0.75), "change the color")
        .unwrap();
    stages.push(annotations(&library, item));
    library
        .edit_annotation(id, "change the background")
        .unwrap();
    stages.push(annotations(&library, item));
    library.move_annotation(id, point(1.0, 0.0)).unwrap();
    stages.push(annotations(&library, item));
    library.delete_annotation(id).unwrap();
    stages.push(annotations(&library, item));

    assert_eq!(stages[1][0].point, point(0.25, 0.75));
    assert_eq!(stages[2][0].text, "change the background");
    assert_eq!(stages[3][0].point, point(1.0, 0.0));
    assert_eq!(stages[4], []);
    let operations = [
        OperationKind::DeleteAnnotation,
        OperationKind::EditAnnotation,
        OperationKind::EditAnnotation,
        OperationKind::CreateAnnotation,
    ];
    for (kind, stage) in operations.iter().zip(stages.iter().rev().skip(1)) {
        assert_eq!(library.undo().unwrap(), *kind);
        assert_eq!(annotations(&library, item), *stage);
    }
    for (kind, stage) in operations.iter().rev().zip(&stages[1..]) {
        assert_eq!(library.redo().unwrap(), *kind);
        assert_eq!(annotations(&library, item), *stage);
    }
}

#[test]
fn search_finds_the_word_written_in_the_annotation() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "blue photo.txt", "one");
    add_text(&mut library, "other.txt", "two");
    let id = library
        .create_annotation(item, point(0.1, 0.1), "Pássaro on a branch\nin shade")
        .unwrap();
    for written in ["passaro", "PÁSSARO", "ssar", "br", "shade", "blue branch"] {
        assert_eq!(find(&library, written), [item], "{written}");
    }
    assert_eq!(find(&library, "cat"), []);
    let negated = Query::default().with(Rule::Not(Box::new(Rule::Text("branch".into()))));
    assert_eq!(library.reader().unwrap().count(&negated).unwrap(), 1);

    library.rename(item, "green photo.txt").unwrap();
    library.rebuild_text_index().unwrap();
    assert_eq!(find(&library, "green shade"), [item]);
    library.edit_annotation(id, "cat").unwrap();
    assert_eq!(find(&library, "passaro"), []);
    assert_eq!(find(&library, "cat"), [item]);
    library.undo().unwrap();
    assert_eq!(find(&library, "passaro"), [item]);
    library.delete_annotation(id).unwrap();
    assert_eq!(find(&library, "passaro"), []);
}

#[test]
fn setting_a_note_does_not_change_the_original_file() {
    let (inside, outside) = (folder(), folder());
    let mut library = open(inside.path());
    let photo = image(outside.path(), "photo.png", [10, 90, 160]);
    let before = fs::read(&photo).unwrap();
    let item = library.add(&photo).unwrap().item();
    let id = library
        .create_annotation(item, point(0.5, 0.5), "here")
        .unwrap();
    library.move_annotation(id, point(0.6, 0.5)).unwrap();
    let details = library.reader().unwrap().details(item).unwrap();
    assert_eq!(fs::read(&details.original).unwrap(), before);
    assert_eq!((details.versions, details.annotations.len()), (0, 1));
    drop(library);
    let report = check(inside.path(), CheckDepth::Full, &|_, _| {}).unwrap();
    assert!(report.is_ok(), "{:?}", report.problems);
}

#[test]
fn an_empty_or_nonexistent_annotation_is_refused() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "one");
    let id = library
        .create_annotation(item, point(0.5, 0.5), "here")
        .unwrap();
    assert!(matches!(
        library.create_annotation(item, point(0.5, 0.5), " \n"),
        Err(Error::EmptyAnnotation)
    ));
    assert!(matches!(
        library.edit_annotation(id, ""),
        Err(Error::EmptyAnnotation)
    ));
    library.delete_annotation(id).unwrap();
    for reply in [
        library.edit_annotation(id, "again"),
        library.move_annotation(id, point(0.0, 0.0)),
        library.delete_annotation(id),
    ] {
        assert!(matches!(reply, Err(Error::AnnotationNotFound)));
    }
}

#[test]
fn two_apps_edit_the_same_annotation_without_losing_each_others_work() {
    let inside = folder();
    let mut one = open_as(inside.path(), Author::screen("one"));
    let mut two = open_as(inside.path(), Author::screen("two"));
    let item = add_text(&mut one, "a.txt", "one");
    let id = one
        .create_annotation(item, point(0.5, 0.5), "before")
        .unwrap();
    one.edit_annotation(id, "after").unwrap();
    two.move_annotation(id, point(0.9, 0.9)).unwrap();
    assert_eq!(one.undo().unwrap(), OperationKind::EditAnnotation);
    let loaded = annotations(&one, item);
    assert_eq!(
        (loaded[0].text.as_str(), loaded[0].point),
        ("before", point(0.9, 0.9))
    );
    assert!(matches!(one.undo(), Err(Error::ChangedSince)));
    assert_eq!(annotations(&one, item), loaded);
}

#[test]
fn merging_duplicates_carries_the_annotations() {
    let inside = folder();
    let mut library = open(inside.path());
    let kept = add_text(&mut library, "a.txt", "same");
    let removed = add_text(&mut library, "b.txt", "same");
    for item in [kept, removed] {
        library
            .create_annotation(item, point(0.5, 0.5), "in both")
            .unwrap();
    }
    library
        .create_annotation(removed, point(0.2, 0.3), "only in the second")
        .unwrap();
    let before = (annotations(&library, kept), annotations(&library, removed));
    library.merge_duplicates(kept, &[removed]).unwrap();
    let merged_notes: Vec<_> = annotations(&library, kept)
        .into_iter()
        .map(|annotation| (annotation.text, annotation.point))
        .collect();
    assert_eq!(
        merged_notes,
        [
            ("in both".to_owned(), point(0.5, 0.5)),
            ("only in the second".to_owned(), point(0.2, 0.3))
        ]
    );
    assert_eq!(find(&library, "second"), [kept]);
    library.undo().unwrap();
    assert_eq!(
        (annotations(&library, kept), annotations(&library, removed)),
        before
    );
}

#[test]
fn redo_does_not_merge_over_another_apps_annotation() {
    let inside = folder();
    let mut one = open_as(inside.path(), Author::screen("one"));
    let mut two = open_as(inside.path(), Author::screen("two"));
    let items = ["a.txt", "b.txt"].map(|name| add_text(&mut one, name, "same"));
    one.merge_duplicates(items[0], &items).unwrap();
    one.undo().unwrap();
    two.create_annotation(items[1], point(0.5, 0.5), "from the other app")
        .unwrap();
    assert!(matches!(one.redo(), Err(Error::ChangedSince)));
    assert_eq!(annotations(&one, items[1]).len(), 1);
    one.merge_duplicates(items[0], &items).unwrap();
    assert_eq!(annotations(&one, items[0])[0].text, "from the other app");
}

#[test]
fn permanently_deleting_the_item_takes_its_annotations() {
    let inside = folder();
    let mut library = open(inside.path());
    let [kept, item] = ["one", "two"].map(|text| {
        let item = add_text(&mut library, &format!("{text}.txt"), text);
        library
            .create_annotation(item, point(0.5, 0.5), text)
            .unwrap();
        item
    });
    let deleted = library
        .create_annotation(item, point(0.1, 0.1), "here")
        .unwrap();
    library.delete_annotation(deleted).unwrap();
    library.move_to_trash(&[item]).unwrap();
    assert_eq!(annotations(&library, item).len(), 1);
    library.empty_trash(Duration::ZERO).unwrap();
    let saved_texts: Vec<String> = Connection::open(inside.path().join("rookery.db"))
        .unwrap()
        .prepare("SELECT text FROM annotation")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(saved_texts, ["one"]);
    assert_eq!(annotations(&library, kept).len(), 1);
    assert!(matches!(
        library.create_annotation(item, point(0.5, 0.5), "here"),
        Err(Error::ItemNotFound)
    ));
    assert!(matches!(library.undo(), Err(Error::ChangedSince)));
    assert!(matches!(library.undo(), Err(Error::ChangedSince)));
}

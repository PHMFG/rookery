mod common;

use std::time::Duration;

use common::{add_text, folder, open_as, text};
use rookery_store::{
    Author, CheckDepth, Effect, Error, ItemId, Library, Query, Rating, Rule, TRASH_RETENTION,
    check, repair,
};
use rusqlite::Connection;

const ONE_DAY: i64 = 24 * 60 * 60 * 1000;

fn two_apps(root: &std::path::Path) -> (Library, Library) {
    (
        open_as(root, Author::screen("first")),
        open_as(root, Author::screen("second")),
    )
}

fn tags(library: &Library, item: ItemId) -> Vec<String> {
    library
        .reader()
        .expect("the test sets up what it needs")
        .details(item)
        .expect("the test sets up what it needs")
        .tags
}

fn find(library: &Library, text: &str) -> Vec<ItemId> {
    library
        .reader()
        .expect("the test sets up what it needs")
        .item_ids(&Query::default().with(Rule::Text(text.into())))
        .expect("the test sets up what it needs")
}

fn age_trash(root: &std::path::Path, days: i64) {
    let offset = days * ONE_DAY;
    Connection::open(root.join("rookery.db"))
        .expect("the test sets up what it needs")
        .execute_batch(&format!(
            "UPDATE item SET trashed_at = trashed_at - {offset};
             UPDATE folder SET trashed_at = trashed_at - {offset};
             UPDATE operation SET at = at - {offset};"
        ))
        .expect("the test sets up what it needs");
}

#[test]
fn undoing_the_new_tag_does_not_remove_the_one_another_app_added() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "one.txt", "one");
    let two = add_text(&mut first, "two.txt", "two");
    first.add_tags(&[one], &["trip"]).unwrap();
    second.add_tags(&[two], &["trip"]).unwrap();
    let reply = first.undo();
    assert_eq!(tags(&second, two), ["trip"], "{reply:?}");
}

#[test]
fn undoing_the_new_folder_does_not_remove_what_another_app_put_in_it() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut second, "one.txt", "one");
    let trip = first.create_folder("Trip", None).unwrap();
    second.add_to_folder(&[item], trip).unwrap();
    let reply = first.undo();
    let details = second.reader().unwrap().details(item).unwrap();
    assert_eq!(details.folders, [trip], "{reply:?}");
}

#[test]
fn undoing_the_tag_rename_keeps_search_up_to_date_for_the_other_apps_items() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "one.txt", "one");
    let two = add_text(&mut first, "two.txt", "two");
    first.add_tags(&[one], &["beach"]).unwrap();
    first.rename_tag("beach", "coast").unwrap();
    second.add_tags(&[two], &["coast"]).unwrap();
    if first.undo().is_ok() {
        assert_eq!(tags(&second, two), ["beach"]);
        assert_eq!(find(&second, "beach"), [two, one]);
        assert!(find(&second, "coast").is_empty());
    }
}

#[test]
fn undoing_the_folder_move_does_not_make_a_cycle() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let parent = first.create_folder("Parent", None).unwrap();
    let child = first.create_folder("Child", Some(parent)).unwrap();
    first.move_folder(child, None).unwrap();
    second.move_folder(parent, Some(child)).unwrap();
    let reply = first.undo();
    let folders = second.reader().unwrap().folders().unwrap();
    assert!(
        folders.iter().any(|folder| folder.parent.is_none()),
        "no folder was left at the root: {reply:?} {folders:?}"
    );
}

#[test]
fn undo_does_not_hide_a_live_folder_inside_a_deleted_one() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let parent = first.create_folder("Parent", None).unwrap();
    let child = first.create_folder("Child", Some(parent)).unwrap();
    first.move_folder(child, None).unwrap();
    second.delete_folder(parent).unwrap();
    let reply = first.undo();
    let folders = second.reader().unwrap().folders().unwrap();
    let present_items: Vec<_> = folders.iter().map(|folder| folder.id).collect();
    assert!(
        folders.iter().all(|folder| folder
            .parent
            .is_none_or(|parent| present_items.contains(&parent))),
        "{reply:?} {folders:?}"
    );
}

#[test]
fn the_trash_still_empties_after_undoing_a_folder_move() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let grandma = first.create_folder("Grandparent", None).unwrap();
    let parent = first.create_folder("Parent", Some(grandma)).unwrap();
    let child = first.create_folder("Child", Some(parent)).unwrap();
    first.move_folder(child, None).unwrap();
    second.delete_folder(grandma).unwrap();
    let undone = first.undo();
    let cleanup = second.empty_trash(Duration::ZERO);
    assert!(cleanup.is_ok(), "{undone:?} {cleanup:?}");
}

#[test]
fn undoing_an_add_warns_when_another_app_already_organized_the_item() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "one.txt", "one");
    second
        .set_note(item, "text written in the other app")
        .unwrap();
    second.set_rating(&[item], Rating::MAX).unwrap();
    let reply = first.undo();
    assert!(
        matches!(reply, Err(Error::ChangedSince)),
        "{reply:?}, trash {:?}",
        second.reader().unwrap().details(item).unwrap().trashed_at
    );
}

#[test]
fn redoing_an_add_does_not_take_out_of_the_trash_what_another_app_put_there() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "one.txt", "one");
    first.undo().unwrap();
    second.restore_from_trash(&[item]).unwrap();
    second.move_to_trash(&[item]).unwrap();
    let reply = first.redo();
    let details = second.reader().unwrap().details(item).unwrap();
    assert!(details.trashed_at.is_some(), "{reply:?}");
}

#[test]
fn undoing_an_add_does_not_postpone_the_deadline_of_what_was_already_in_the_trash() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "one.txt", "one");
    second.move_to_trash(&[item]).unwrap();
    let before = second.reader().unwrap().details(item).unwrap().trashed_at;
    std::thread::sleep(Duration::from_millis(5));
    let reply = first.undo();
    let after = second.reader().unwrap().details(item).unwrap().trashed_at;
    assert_eq!(before, after, "{reply:?}");
}

#[test]
fn redoing_the_add_of_a_permanently_deleted_item_does_not_report_success() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    add_text(&mut first, "one.txt", "one");
    first.undo().unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let reply = first.redo();
    assert!(reply.is_err(), "{reply:?}, and no item came back");
}

#[test]
fn undoing_a_tag_never_tags_an_item_created_later() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let other = add_text(&mut first, "another.txt", "other");
    let old = add_text(&mut first, "old.txt", "old");
    first.add_tags(&[other], &["private"]).unwrap();
    first.add_tags(&[old], &["secret"]).unwrap();
    first.move_to_trash(&[old]).unwrap();
    age_trash(inside.path(), 31);
    second.rename_tag("secret", "private").unwrap();
    let cleanup = first.empty_trash(TRASH_RETENTION).unwrap();
    assert_eq!(cleanup.items, 1);
    let new = add_text(&mut first, "new.txt", "new");
    let reply = second.undo();
    let present_items = tags(&first, new);
    assert!(present_items.is_empty(), "{reply:?} {present_items:?}");
}

#[test]
fn the_sequence_number_of_a_deleted_item_is_not_reused() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let old = add_text(&mut first, "old.txt", "old");
    let reader = first.reader().unwrap();
    let sequence = reader.entry(old).unwrap().unwrap().sequence;
    first.move_to_trash(&[old]).unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let new = add_text(&mut first, "new.txt", "new");
    let reply = reader.item_id(sequence);
    assert!(
        reply.is_err(),
        "the old sequence number is now {reply:?}, the new one is {new}"
    );
}

#[test]
fn undoing_the_repair_does_not_let_a_recovered_item_be_deleted_without_the_trash() {
    let inside = folder();
    drop(two_apps(inside.path()));
    let name = blake3::hash(b"only one in the world").to_hex().to_string();
    let subfolder = inside.path().join("originals").join(&name[..2]);
    std::fs::create_dir_all(&subfolder).unwrap();
    let lost = text(&subfolder, &format!("{name}.txt"), "only one in the world");
    repair(
        inside.path(),
        Author::maintenance("first"),
        Effect::Apply,
        &|_, _| {},
    )
    .unwrap();
    let (mut first, mut second) = two_apps(inside.path());
    let recovered = find(&second, &name[..8])[0];
    second.add_tags(&[recovered], &["important"]).unwrap();
    let reply = first.undo();
    second.empty_trash(TRASH_RETENTION).unwrap();
    assert!(
        lost.is_file(),
        "{reply:?}: the file was deleted permanently"
    );
    assert!(second.reader().unwrap().details(recovered).is_ok());
}

#[test]
fn an_undone_edit_does_not_lose_the_new_version_on_the_next_cleanup() {
    let (outside, inside) = (folder(), folder());
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "first version");
    let new = text(outside.path(), "a.txt", "hours of work");
    let prepared = Library::prepare(inside.path(), &new).unwrap();
    first.replace_content(item, &prepared).unwrap();
    let edited = first.original_path(item).unwrap();
    std::fs::remove_file(new).unwrap();
    first.undo().unwrap();
    first.empty_trash(TRASH_RETENTION).unwrap();
    let reply = first.redo();
    assert!(
        edited.is_file() && reply.is_ok(),
        "the edit was seconds old, and the file exists: {}, redo: {reply:?}",
        edited.is_file()
    );
}

#[test]
fn emptying_the_trash_now_still_allows_undoing_what_has_nothing_to_do_with_it() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let junk = add_text(&mut first, "junk.txt", "junk");
    let photo = add_text(&mut first, "photo.txt", "photo");
    first.move_to_trash(&[junk]).unwrap();
    first.rename(photo, "another name.txt").unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let reply = first.undo();
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn the_library_passes_the_check_after_undoing_a_split_tag() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "one.txt", "one");
    let two = add_text(&mut first, "two.txt", "two");
    first.add_tags(&[one], &["trip"]).unwrap();
    second.add_tags(&[two], &["trip"]).unwrap();
    let reply = first.undo();
    let report = check(inside.path(), CheckDepth::Full, &|_, _| {}).unwrap();
    assert!(report.is_ok(), "{reply:?} {:?}", report.problems);
}

#[test]
fn redo_brings_back_the_last_undone_and_not_one_already_abandoned() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "one");
    let name = |first: &Library| first.reader().unwrap().details(item).unwrap().name;
    first.rename(item, "abandoned.txt").unwrap();
    first.undo().unwrap();
    first.rename(item, "chosen.txt").unwrap();
    first.undo().unwrap();
    assert_eq!(name(&first), "a.txt");
    first.redo().unwrap();
    assert_eq!(name(&first), "chosen.txt");
}

#[test]
fn undo_does_not_remove_the_tag_the_other_app_removed_and_added_again() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "one.txt", "one");
    let other = add_text(&mut first, "two.txt", "two");
    first.add_tags(&[other], &["trip"]).unwrap();
    first.add_tags(&[item], &["trip"]).unwrap();
    second.remove_tag(&[item], "trip").unwrap();
    second.add_tags(&[item], &["trip"]).unwrap();
    let reply = first.undo();
    assert_eq!(tags(&second, item), ["trip"], "{reply:?}");
}

#[test]
fn a_dry_run_content_replacement_reports_that_the_file_left() {
    let (outside, inside) = (folder(), folder());
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "one");
    let source = text(outside.path(), "b.txt", "two");
    let prepared = Library::prepare(inside.path(), &source).unwrap();
    for original in common::files(&inside.path().join("originals")) {
        if std::fs::read_to_string(&original).unwrap() == "two" {
            std::fs::remove_file(original).unwrap();
        }
    }
    let mut dry_run = open_as(inside.path(), Author::terminal("first")).with_effect(Effect::DryRun);
    let plan = dry_run.replace_content(item, &prepared);
    let done = first.replace_content(item, &prepared);
    assert_eq!(plan.is_ok(), done.is_ok(), "{plan:?} {done:?}");
}

#[test]
fn renaming_a_tag_that_does_not_exist_reports_it() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let reply = first.rename_tag("does not exist", "new");
    assert!(reply.is_err(), "{reply:?}");
}

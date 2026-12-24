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
        open_as(root, Author::screen("primeiro")),
        open_as(root, Author::screen("segundo")),
    )
}

fn tags(library: &Library, item: ItemId) -> Vec<String> {
    library
        .reader()
        .expect("o teste prepara o que precisa")
        .details(item)
        .expect("o teste prepara o que precisa")
        .tags
}

fn find(library: &Library, text: &str) -> Vec<ItemId> {
    library
        .reader()
        .expect("o teste prepara o que precisa")
        .item_ids(&Query::default().with(Rule::Text(text.into())))
        .expect("o teste prepara o que precisa")
}

fn age_trash(root: &std::path::Path, days: i64) {
    let offset = days * ONE_DAY;
    Connection::open(root.join("rookery.db"))
        .expect("o teste prepara o que precisa")
        .execute_batch(&format!(
            "UPDATE item SET lixeira_em = lixeira_em - {offset};
             UPDATE pasta SET lixeira_em = lixeira_em - {offset};
             UPDATE operacao SET em = em - {offset};"
        ))
        .expect("o teste prepara o que precisa");
}

#[test]
fn undoing_the_new_tag_does_not_remove_the_one_another_app_added() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "um.txt", "um");
    let two = add_text(&mut first, "dois.txt", "dois");
    first.add_tags(&[one], &["viagem"]).unwrap();
    second.add_tags(&[two], &["viagem"]).unwrap();
    let reply = first.undo();
    assert_eq!(tags(&second, two), ["viagem"], "{reply:?}");
}

#[test]
fn undoing_the_new_folder_does_not_remove_what_another_app_put_in_it() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut second, "um.txt", "um");
    let trip = first.create_folder("Viagem", None).unwrap();
    second.add_to_folder(&[item], trip).unwrap();
    let reply = first.undo();
    let details = second.reader().unwrap().details(item).unwrap();
    assert_eq!(details.folders, [trip], "{reply:?}");
}

#[test]
fn undoing_the_tag_rename_keeps_search_up_to_date_for_the_other_apps_items() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "um.txt", "um");
    let two = add_text(&mut first, "dois.txt", "dois");
    first.add_tags(&[one], &["praia"]).unwrap();
    first.rename_tag("praia", "litoral").unwrap();
    second.add_tags(&[two], &["litoral"]).unwrap();
    if first.undo().is_ok() {
        assert_eq!(tags(&second, two), ["praia"]);
        assert_eq!(find(&second, "praia"), [two, one]);
        assert!(find(&second, "litoral").is_empty());
    }
}

#[test]
fn undoing_the_folder_move_does_not_make_a_cycle() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let parent = first.create_folder("Mãe", None).unwrap();
    let child = first.create_folder("Filha", Some(parent)).unwrap();
    first.move_folder(child, None).unwrap();
    second.move_folder(parent, Some(child)).unwrap();
    let reply = first.undo();
    let folders = second.reader().unwrap().folders().unwrap();
    assert!(
        folders.iter().any(|folder| folder.parent.is_none()),
        "nenhuma pasta ficou na raiz: {reply:?} {folders:?}"
    );
}

#[test]
fn undo_does_not_hide_a_live_folder_inside_a_deleted_one() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let parent = first.create_folder("Mãe", None).unwrap();
    let child = first.create_folder("Filha", Some(parent)).unwrap();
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
    let grandma = first.create_folder("Avó", None).unwrap();
    let parent = first.create_folder("Mãe", Some(grandma)).unwrap();
    let child = first.create_folder("Filha", Some(parent)).unwrap();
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
    let item = add_text(&mut first, "um.txt", "um");
    second.set_note(item, "texto escrito no outro app").unwrap();
    second.set_rating(&[item], Rating::MAX).unwrap();
    let reply = first.undo();
    assert!(
        matches!(reply, Err(Error::ChangedSince)),
        "{reply:?}, lixeira {:?}",
        second.reader().unwrap().details(item).unwrap().trashed_at
    );
}

#[test]
fn redoing_an_add_does_not_take_out_of_the_trash_what_another_app_put_there() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "um.txt", "um");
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
    let item = add_text(&mut first, "um.txt", "um");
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
    add_text(&mut first, "um.txt", "um");
    first.undo().unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let reply = first.redo();
    assert!(reply.is_err(), "{reply:?}, e nenhum item voltou");
}

#[test]
fn undoing_a_tag_never_tags_an_item_created_later() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let other = add_text(&mut first, "outro.txt", "outro");
    let old = add_text(&mut first, "velho.txt", "velho");
    first.add_tags(&[other], &["particular"]).unwrap();
    first.add_tags(&[old], &["segredo"]).unwrap();
    first.move_to_trash(&[old]).unwrap();
    age_trash(inside.path(), 31);
    second.rename_tag("segredo", "particular").unwrap();
    let cleanup = first.empty_trash(TRASH_RETENTION).unwrap();
    assert_eq!(cleanup.items, 1);
    let new = add_text(&mut first, "novo.txt", "novo");
    let reply = second.undo();
    let present_items = tags(&first, new);
    assert!(present_items.is_empty(), "{reply:?} {present_items:?}");
}

#[test]
fn the_sequence_number_of_a_deleted_item_is_not_reused() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let old = add_text(&mut first, "velho.txt", "velho");
    let reader = first.reader().unwrap();
    let sequence = reader.entry(old).unwrap().unwrap().sequence;
    first.move_to_trash(&[old]).unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let new = add_text(&mut first, "novo.txt", "novo");
    let reply = reader.item_id(sequence);
    assert!(
        reply.is_err(),
        "a ordem antiga agora é {reply:?}, o novo é {new}"
    );
}

#[test]
fn undoing_the_repair_does_not_let_a_recovered_item_be_deleted_without_the_trash() {
    let inside = folder();
    drop(two_apps(inside.path()));
    let name = blake3::hash(b"unico no mundo").to_hex().to_string();
    let subfolder = inside.path().join("originais").join(&name[..2]);
    std::fs::create_dir_all(&subfolder).unwrap();
    let lost = text(&subfolder, &format!("{name}.txt"), "unico no mundo");
    repair(
        inside.path(),
        Author::maintenance("primeiro"),
        Effect::Apply,
        &|_, _| {},
    )
    .unwrap();
    let (mut first, mut second) = two_apps(inside.path());
    let recovered = find(&second, &name[..8])[0];
    second.add_tags(&[recovered], &["importante"]).unwrap();
    let reply = first.undo();
    second.empty_trash(TRASH_RETENTION).unwrap();
    assert!(lost.is_file(), "{reply:?}: o arquivo foi apagado de vez");
    assert!(second.reader().unwrap().details(recovered).is_ok());
}

#[test]
fn an_undone_edit_does_not_lose_the_new_version_on_the_next_cleanup() {
    let (outside, inside) = (folder(), folder());
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "primeira versão");
    let new = text(outside.path(), "a.txt", "horas de trabalho");
    let prepared = Library::prepare(inside.path(), &new).unwrap();
    first.replace_content(item, &prepared).unwrap();
    let edited = first.original_path(item).unwrap();
    std::fs::remove_file(new).unwrap();
    first.undo().unwrap();
    first.empty_trash(TRASH_RETENTION).unwrap();
    let reply = first.redo();
    assert!(
        edited.is_file() && reply.is_ok(),
        "a edição tinha segundos, e o arquivo existe: {}, refazer: {reply:?}",
        edited.is_file()
    );
}

#[test]
fn emptying_the_trash_now_still_allows_undoing_what_has_nothing_to_do_with_it() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let junk = add_text(&mut first, "lixo.txt", "lixo");
    let photo = add_text(&mut first, "foto.txt", "foto");
    first.move_to_trash(&[junk]).unwrap();
    first.rename(photo, "outro nome.txt").unwrap();
    first.empty_trash(Duration::ZERO).unwrap();
    let reply = first.undo();
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn the_library_passes_the_check_after_undoing_a_split_tag() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let one = add_text(&mut first, "um.txt", "um");
    let two = add_text(&mut first, "dois.txt", "dois");
    first.add_tags(&[one], &["viagem"]).unwrap();
    second.add_tags(&[two], &["viagem"]).unwrap();
    let reply = first.undo();
    let report = check(inside.path(), CheckDepth::Full, &|_, _| {}).unwrap();
    assert!(report.is_ok(), "{reply:?} {:?}", report.problems);
}

#[test]
fn redo_brings_back_the_last_undone_and_not_one_already_abandoned() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "um");
    let name = |first: &Library| first.reader().unwrap().details(item).unwrap().name;
    first.rename(item, "abandonado.txt").unwrap();
    first.undo().unwrap();
    first.rename(item, "escolhido.txt").unwrap();
    first.undo().unwrap();
    assert_eq!(name(&first), "a.txt");
    first.redo().unwrap();
    assert_eq!(name(&first), "escolhido.txt");
}

#[test]
fn undo_does_not_remove_the_tag_the_other_app_removed_and_added_again() {
    let inside = folder();
    let (mut first, mut second) = two_apps(inside.path());
    let item = add_text(&mut first, "um.txt", "um");
    let other = add_text(&mut first, "dois.txt", "dois");
    first.add_tags(&[other], &["viagem"]).unwrap();
    first.add_tags(&[item], &["viagem"]).unwrap();
    second.remove_tag(&[item], "viagem").unwrap();
    second.add_tags(&[item], &["viagem"]).unwrap();
    let reply = first.undo();
    assert_eq!(tags(&second, item), ["viagem"], "{reply:?}");
}

#[test]
fn a_dry_run_content_replacement_reports_that_the_file_left() {
    let (outside, inside) = (folder(), folder());
    let (mut first, _) = two_apps(inside.path());
    let item = add_text(&mut first, "a.txt", "um");
    let source = text(outside.path(), "b.txt", "dois");
    let prepared = Library::prepare(inside.path(), &source).unwrap();
    for original in common::files(&inside.path().join("originais")) {
        if std::fs::read_to_string(&original).unwrap() == "dois" {
            std::fs::remove_file(original).unwrap();
        }
    }
    let mut dry_run =
        open_as(inside.path(), Author::terminal("primeiro")).with_effect(Effect::DryRun);
    let plan = dry_run.replace_content(item, &prepared);
    let done = first.replace_content(item, &prepared);
    assert_eq!(plan.is_ok(), done.is_ok(), "{plan:?} {done:?}");
}

#[test]
fn renaming_a_tag_that_does_not_exist_reports_it() {
    let inside = folder();
    let (mut first, _) = two_apps(inside.path());
    let reply = first.rename_tag("não existe", "nova");
    assert!(reply.is_err(), "{reply:?}");
}

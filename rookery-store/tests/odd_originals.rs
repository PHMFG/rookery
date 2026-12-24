mod common;

use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

use common::{add_text, files, folder, open, text};
use rookery_store::{
    Author, CheckDepth, Condition, Effect, Error, Library, Problem, Reader, RepairReport, check,
    repair,
};

fn repair_all(root: &Path) -> Result<RepairReport, Error> {
    repair(
        root,
        Author::maintenance("teste"),
        Effect::Apply,
        &|_, _| {},
    )
}

fn problems(root: &Path) -> Vec<Problem> {
    check(root, CheckDepth::Full, &|_, _| {})
        .expect("o teste prepara o que precisa")
        .problems
}

fn corrupt(path: &Path, content: &str) {
    fs::set_permissions(path, Permissions::from_mode(0o644))
        .expect("o teste prepara o que precisa");
    fs::write(path, content).expect("o teste prepara o que precisa");
}

fn run(program: &str, arguments: &[&str], target: &Path) {
    let output = Command::new(program)
        .args(arguments)
        .arg(target)
        .output()
        .expect("o teste prepara o que precisa");
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn adding_the_good_file_again_does_not_accept_the_damaged_one_in_its_place() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "tese.txt", "conteúdo certo");
    let mut library = open(inside.path());
    let first = library.add(&source).unwrap().item();
    corrupt(&library.original_path(first).unwrap(), "lixo");
    let reply = library.add(&source);
    let added = library
        .original_path(reply.as_ref().unwrap().item())
        .unwrap();
    assert_eq!(
        fs::read_to_string(added).unwrap(),
        "conteúdo certo",
        "{reply:?}"
    );
}

#[test]
fn a_lost_original_comes_back_when_the_same_content_is_added_under_another_extension() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let first = library
        .add(&text(outside.path(), "a.jpg", "a mesma foto"))
        .unwrap()
        .item();
    fs::remove_file(library.original_path(first).unwrap()).unwrap();
    let reply = library.add(&text(outside.path(), "a.jpeg", "a mesma foto"));
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn repair_uses_the_same_content_under_another_extension_to_replace_what_was_lost() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let item = library
        .add(&text(outside.path(), "a.jpg", "a mesma foto"))
        .unwrap()
        .item();
    fs::remove_file(library.original_path(item).unwrap()).unwrap();
    let _ = library.add(&text(outside.path(), "a.jpeg", "a mesma foto"));
    drop(library);
    let reply = repair_all(inside.path());
    assert!(reply.is_ok(), "{reply:?}");
    assert!(
        Reader::open(inside.path())
            .unwrap()
            .original_path(item)
            .unwrap()
            .is_file()
    );
}

#[test]
fn an_item_replaced_by_adding_it_again_is_no_longer_listed_as_lost() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "a.txt", "volta");
    let mut library = open(inside.path());
    let item = library.add(&source).unwrap().item();
    fs::remove_file(library.original_path(item).unwrap()).unwrap();
    drop(library);
    repair_all(inside.path()).unwrap();
    let mut library = open(inside.path());
    let new = library.add(&source).unwrap().item();
    let details = library.reader().unwrap().details(new).unwrap();
    assert!(details.original.is_file());
    assert_ne!(details.condition, Condition::Missing);
}

#[test]
fn an_original_with_an_uppercase_name_is_not_deleted_by_repair() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.png", "único no mundo");
    let original = library.original_path(item).unwrap();
    drop(library);
    let replaced = original.with_extension("PNG");
    fs::rename(&original, &replaced).unwrap();
    if !original.is_file() {
        return;
    }
    let before = problems(inside.path());
    let reply = repair_all(inside.path());
    assert!(
        original.is_file(),
        "antes: {before:?}\nconserto: {reply:?}\nsobrou: {:?}",
        files(&inside.path().join("originais"))
    );
}

#[test]
fn a_symlink_out_of_the_library_does_not_make_repair_delete_outside_files() {
    let (outside, inside) = (folder(), folder());
    let meu = text(outside.path(), "tese.txt", "não é da biblioteca");
    add_text(&mut open(inside.path()), "a.txt", "um");
    symlink(outside.path(), inside.path().join("originais/atalho")).unwrap();
    let reply = repair_all(inside.path());
    assert!(meu.is_file(), "{reply:?}");
}

#[test]
fn a_symlink_to_the_folder_itself_does_not_make_repair_delete_the_originals() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "único no mundo");
    let original = library.original_path(item).unwrap();
    drop(library);
    let subfolder = original.parent().unwrap();
    symlink(subfolder, inside.path().join("originais/atalho")).unwrap();
    let reply = repair_all(inside.path());
    assert!(original.is_file(), "{reply:?}");
}

#[test]
fn a_broken_symlink_does_not_block_the_rest_of_the_repair() {
    let inside = folder();
    add_text(&mut open(inside.path()), "a.txt", "um");
    symlink("/nao/existe", inside.path().join("originais/quebrado")).unwrap();
    text(&inside.path().join("originais"), "largado.txt", "salve-me");
    let reply = repair_all(inside.path());
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn a_file_without_permission_does_not_block_the_rest_of_the_repair() {
    let inside = folder();
    add_text(&mut open(inside.path()), "a.txt", "um");
    let closed = text(&inside.path().join("originais"), "fechado.txt", "fechado");
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    text(&inside.path().join("originais"), "largado.txt", "salve-me");
    let reply = repair_all(inside.path());
    assert!(reply.is_ok(), "{reply:?}");
}

#[test]
fn repairing_twice_settles_when_the_original_changed_and_a_good_copy_was_left_around() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = add_text(&mut library, "a.txt", "conteúdo certo");
    let original = library.original_path(item).unwrap();
    drop(library);
    corrupt(&original, "conteúdo ruim!");
    text(
        &inside.path().join("originais"),
        "largado.txt",
        "conteúdo certo",
    );
    repair_all(inside.path()).unwrap();
    let remain = problems(inside.path());
    assert!(
        !remain.iter().any(Problem::is_repairable),
        "o conserto não acaba nunca: {remain:?}"
    );
    assert_eq!(fs::read_to_string(original).unwrap(), "conteúdo certo");
}

#[test]
fn a_file_locked_in_finder_gets_into_the_library() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "protegido.txt", "contrato");
    run("/usr/bin/chflags", &["uchg"], &source);
    let mut library = open(inside.path());
    let reply = library.add(&source);
    run("/usr/bin/chflags", &["nouchg"], &source);
    let stuck_files = files(&inside.path().join("originais"));
    for stuck in &stuck_files {
        run("/usr/bin/chflags", &["nouchg"], stuck);
    }
    assert!(reply.is_ok(), "{reply:?}, sobrou {stuck_files:?}");
}

#[test]
fn trying_to_add_a_protected_file_does_not_block_repair() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "protegido.txt", "contrato");
    run("/usr/bin/chflags", &["uchg"], &source);
    let added = open(inside.path()).add(&source).map(drop);
    run("/usr/bin/chflags", &["nouchg"], &source);
    let reply = repair_all(inside.path());
    for stuck in files(&inside.path().join("originais")) {
        run("/usr/bin/chflags", &["nouchg"], &stuck);
    }
    assert!(reply.is_ok(), "guardar: {added:?}\nconserto: {reply:?}");
}

#[test]
fn an_added_protected_file_can_still_leave_the_library() {
    let (outside, inside) = (folder(), folder());
    let source = text(outside.path(), "protegido.txt", "contrato");
    run("/bin/chmod", &["+a", "everyone deny delete,write"], &source);
    let mut library = open(inside.path());
    let added = library.add(&source);
    run("/bin/chmod", &["-N"], &source);
    let reply = added.and_then(|added| {
        library.move_to_trash(&[added.item()])?;
        library.empty_trash(std::time::Duration::ZERO)
    });
    let stuck_files = files(&inside.path().join("originais"));
    for stuck in &stuck_files {
        run("/bin/chmod", &["-N"], stuck);
    }
    assert!(reply.is_ok(), "{reply:?}, sobrou {stuck_files:?}");
}

#[test]
fn an_odd_source_is_refused_without_leaving_a_trace() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let closed = text(outside.path(), "fechado.txt", "fechado");
    fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let broken = outside.path().join("quebrado");
    symlink("/nao/existe", &broken).unwrap();
    for source in [
        closed.as_path(),
        &broken,
        outside.path(),
        Path::new("/dev/null"),
        Path::new(""),
    ] {
        assert!(library.add(source).is_err(), "{source:?}");
    }
    assert!(files(&inside.path().join("originais")).is_empty());
    assert_eq!(library.reader().unwrap().total().unwrap(), 0);
}

#[test]
fn odd_names_get_in_and_are_found() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let long = "ã".repeat(120) + ".txt";
    for (number, name) in [
        "Ação: nº 1.txt",
        ".escondido",
        "sem extensão",
        "ponto.",
        "a.b.c.d",
        "linha\nnova.txt",
        "aspas \" e '.txt",
        "100%_certo.txt",
        "🐱🐶.txt",
        "  espaços  .txt",
        long.as_str(),
    ]
    .into_iter()
    .enumerate()
    {
        let source = text(outside.path(), name, &number.to_string());
        let item = library.add(&source).unwrap().item();
        let details = library.reader().unwrap().details(item).unwrap();
        assert_eq!(details.name, name);
        assert_eq!(
            fs::read_to_string(&details.original).unwrap(),
            number.to_string()
        );
    }
    let shortcut = outside.path().join("atalho.txt");
    symlink(outside.path().join("a.b.c.d"), &shortcut).unwrap();
    let item = library.add(&shortcut).unwrap().item();
    let original = library.original_path(item).unwrap();
    assert!(fs::symlink_metadata(original).unwrap().is_file());
    drop(library);
    assert_eq!(problems(inside.path()), []);
}

#[test]
fn a_file_that_grows_while_being_copied_gets_in_whole_or_not_at_all() {
    let (outside, inside) = (folder(), folder());
    let source = outside.path().join("crescendo.log");
    fs::write(&source, [1; 1_000_000]).unwrap();
    let mut library: Library = open(inside.path());
    let stop = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|rows| {
        let (source, stop) = (&source, &stop);
        rows.spawn(move || {
            use std::io::Write;
            let mut file = fs::OpenOptions::new().append(true).open(source).unwrap();
            for _ in 0..5_000 {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                file.write_all(&[2; 1024]).unwrap();
            }
        });
        for _ in 0..15 {
            let item = library.add(source).unwrap().item();
            let details = library.reader().unwrap().details(item).unwrap();
            assert_eq!(
                fs::metadata(&details.original).unwrap().len(),
                details.bytes
            );
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    drop(library);
    assert_eq!(problems(inside.path()), []);
}

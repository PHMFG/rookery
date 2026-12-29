mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use common::{add_text, files, folder, open};
use rookery_store::{Author, Effect, Error, Library, Reader, restore};
use rusqlite::Connection;
use tempfile::TempDir;

const NEWER: u32 = 99;
const KNOWN: u32 = 4;
const EFFECTS: [Effect; 2] = [Effect::DryRun, Effect::Apply];

type Contents = BTreeMap<PathBuf, Vec<u8>>;

struct Scene {
    inside: TempDir,
    outside: TempDir,
    day: PathBuf,
}

impl Scene {
    fn new() -> Self {
        let (inside, outside) = (folder(), folder());
        let mut library = open(inside.path());
        for number in 0..60 {
            add_text(&mut library, "a.txt", &format!("content {number}"));
        }
        let day = library
            .back_up_today()
            .expect("the database is backed up")
            .expect("it is the first of the day");
        library
            .back_up_to(&outside.path().join("backup"), &|_, _| {})
            .expect("the library is backed up");
        Self {
            inside,
            outside,
            day,
        }
    }

    fn root(&self) -> &Path {
        self.inside.path()
    }

    fn database(&self) -> PathBuf {
        self.root().join("rookery.db")
    }

    fn backups(&self) -> [PathBuf; 2] {
        [self.outside.path().join("backup"), self.day.clone()]
    }

    fn made_by_a_newer_version(self, minimum: u32) -> Self {
        let database = Connection::open(self.database()).expect("the database opens");
        set_version(&database, minimum);
        self
    }

    fn assert_refused_and_unchanged(&self, case: &str) {
        let before = contents(self.root());
        for backup in self.backups() {
            for effect in EFFECTS {
                let reply = restore(self.root(), &backup, effect, &|_, _| {});
                assert!(
                    matches!(
                        reply,
                        Err(Error::AppTooOld {
                            library: NEWER,
                            app: KNOWN
                        })
                    ),
                    "{case}, {effect:?}: {reply:?}"
                );
                assert_eq!(
                    changed_files(&before, &contents(self.root())),
                    Vec::<PathBuf>::new(),
                    "{case}, {effect:?}"
                );
            }
        }
    }

    fn assert_restores(&self, case: &str) {
        let [whole, _] = self.backups();
        for effect in EFFECTS {
            let reply = restore(self.root(), &whole, effect, &|_, _| {});
            assert!(reply.is_ok(), "{case}, {effect:?}: {reply:?}");
        }
        let total = Reader::open(self.root()).and_then(|reader| reader.total());
        assert!(matches!(total, Ok(60)), "{case}: {total:?}");
    }
}

fn set_version(database: &Connection, minimum: u32) {
    database
        .execute(
            "UPDATE version SET current = ?1, minimum = ?2",
            [NEWER, minimum],
        )
        .expect("the version is written");
}

fn changed_files(before: &Contents, after: &Contents) -> Vec<PathBuf> {
    before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .cloned()
        .collect()
}

fn contents(folder: &Path) -> Contents {
    files(folder)
        .into_iter()
        .map(|path| {
            let bytes = fs::read(&path).expect("the file can be read");
            (path, bytes)
        })
        .filter(|(path, bytes)| !is_only_sqlite_coordination(path, bytes))
        .collect()
}

fn is_only_sqlite_coordination(path: &Path, bytes: &[u8]) -> bool {
    let name = path.to_string_lossy();
    name.ends_with("-shm") || name.ends_with("-wal") && bytes.is_empty()
}

#[test]
fn restore_refuses_a_library_from_a_newer_version_with_the_answer_of_opening_it() {
    let scene = Scene::new().made_by_a_newer_version(NEWER);
    let opening = Library::open(scene.root(), Author::screen("test"))
        .map(drop)
        .unwrap_err();
    let [whole, _] = scene.backups();
    let restoring = restore(scene.root(), &whole, Effect::Apply, &|_, _| {}).unwrap_err();
    assert_eq!(restoring.to_string(), opening.to_string());
    scene.assert_refused_and_unchanged("it needs a newer program");
}

#[test]
fn restore_refuses_a_newer_format_even_when_this_version_can_open_it() {
    let scene = Scene::new().made_by_a_newer_version(KNOWN);
    drop(open(scene.root()));
    scene.assert_refused_and_unchanged("only the format is newer");
}

#[test]
fn restore_refuses_a_newer_library_while_the_newer_app_is_using_it() {
    let scene = Scene::new();
    let app = open(scene.root());
    let newer = Connection::open(scene.database()).unwrap();
    set_version(&newer, NEWER);
    let journal = fs::metadata(scene.root().join("rookery.db-wal")).unwrap();
    assert!(journal.len() > 0, "the version is still in the journal");
    scene.assert_refused_and_unchanged("in use");
    drop((newer, app));
}

#[test]
fn restore_refuses_a_damaged_library_when_its_newer_version_can_be_read() {
    let scene = Scene::new().made_by_a_newer_version(NEWER);
    let database = Connection::open(scene.database()).unwrap();
    let (page, size): (u64, usize) = database
        .query_row(
            "SELECT rootpage, (SELECT page_size FROM pragma_page_size)
             FROM sqlite_schema WHERE name = 'item'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(database);
    fs::File::options()
        .write(true)
        .open(scene.database())
        .unwrap()
        .write_all_at(&vec![7; size], (page - 1) * size as u64)
        .unwrap();
    scene.assert_refused_and_unchanged("damaged in another table");
}

#[test]
fn restore_brings_back_a_newer_library_whose_version_can_no_longer_be_read() {
    for content in [Some(vec![3; 60_000]), Some(Vec::new()), None] {
        let scene = Scene::new().made_by_a_newer_version(NEWER);
        let case = match &content {
            Some(bytes) => format!("{} bytes", bytes.len()),
            None => "missing".to_owned(),
        };
        match &content {
            Some(bytes) => fs::write(scene.database(), bytes).unwrap(),
            None => fs::remove_file(scene.database()).unwrap(),
        }
        scene.assert_restores(&case);
        let is_kept = files(&scene.root().join("backups"))
            .iter()
            .any(|path| Some(fs::read(path).unwrap()) == content);
        assert!(is_kept || content.is_none(), "{case}: it was not kept");
    }
}

#[test]
fn restore_brings_back_a_library_that_says_no_version() {
    for sql in ["DELETE FROM version", "DROP TABLE version"] {
        let scene = Scene::new().made_by_a_newer_version(NEWER);
        let database = Connection::open(scene.database()).unwrap();
        database.execute_batch(sql).unwrap();
        drop(database);
        scene.assert_restores(sql);
    }
}

#[test]
fn restore_changes_nothing_when_the_version_is_written_in_an_unknown_way() {
    let scene = Scene::new().made_by_a_newer_version(NEWER);
    let database = Connection::open(scene.database()).unwrap();
    database
        .execute_batch("ALTER TABLE version RENAME COLUMN minimum TO oldest")
        .unwrap();
    drop(database);
    let before = contents(scene.root());
    for effect in EFFECTS {
        let [whole, _] = scene.backups();
        let reply = restore(scene.root(), &whole, effect, &|_, _| {});
        assert!(matches!(reply, Err(Error::Database(_))), "{reply:?}");
        assert_eq!(
            changed_files(&before, &contents(scene.root())),
            Vec::<PathBuf>::new()
        );
    }
}

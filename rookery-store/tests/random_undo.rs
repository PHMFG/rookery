mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use common::{add_text, folder, open_as, text};
use rookery_store::{
    AnnotationId, Author, CheckDepth, Effect, Error, FolderId, ItemId, Library, OperationKind,
    PreparedFile, Problem, Query, QueryId, Rating, Spot, check,
};
use rusqlite::Connection;
use rusqlite::types::Value;

const TABLES: [(&str, &str); 8] = [
    ("item", "sequence"),
    ("folder", "hex(id)"),
    ("tag", "hex(id)"),
    ("item_folder", "item || ' ' || hex(folder)"),
    ("item_tag", "item || ' ' || hex(tag)"),
    (
        "item_version",
        "item || ' ' || hex(fingerprint) || ' ' || replaced_at",
    ),
    ("saved_query", "hex(id)"),
    ("annotation", "hex(id)"),
];
const NAMES: [&str; 6] = ["céu", "Ceu", "sea", "blue beach", "street", "cat"];

type RowKey = (&'static str, String, String);
type Snapshot = BTreeMap<RowKey, Value>;

struct RandomSource(u64);

impl RandomSource {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end
    }

    fn one<T: Copy>(&mut self, list: &[T]) -> Option<T> {
        (!list.is_empty()).then(|| list[self.below(list.len())])
    }

    fn point(&mut self) -> Spot {
        let mut side = || self.below(1001) as f32 / 1000.0;
        Spot::new(side(), side()).expect("the spot falls on the image")
    }

    fn pick_some<T: Copy>(&mut self, list: &[T]) -> Vec<T> {
        (0..=self.below(3)).filter_map(|_| self.one(list)).collect()
    }
}

struct World {
    items: Vec<ItemId>,
    folders: Vec<FolderId>,
    queries: Vec<QueryId>,
    annotations: Vec<AnnotationId>,
    contents: Vec<PreparedFile>,
}

fn take_snapshot(connection: &Connection) -> Snapshot {
    let mut snapshot = Snapshot::new();
    for (table, key) in TABLES {
        let mut query = connection
            .prepare(&format!("SELECT {key} || '', * FROM {table}"))
            .expect("the test sets up what it needs");
        let columns: Vec<String> = query.column_names().map(str::to_owned).collect();
        let mut thread_count = query.query([]).expect("the test sets up what it needs");
        while let Some(thread_index) = thread_count.next().expect("the test sets up what it needs")
        {
            for (position, column) in columns.iter().enumerate().skip(1) {
                snapshot.insert(
                    (
                        table,
                        thread_index.get(0).expect("the test sets up what it needs"),
                        column.clone(),
                    ),
                    thread_index
                        .get(position)
                        .expect("the test sets up what it needs"),
                );
            }
        }
    }
    snapshot
}

fn search_texts(connection: &Connection) -> Vec<(i64, String)> {
    connection
        .prepare("SELECT item, content FROM search_text ORDER BY item")
        .expect("the test sets up what it needs")
        .query_map([], |thread_index| {
            Ok((thread_index.get(0)?, thread_index.get(1)?))
        })
        .expect("the test sets up what it needs")
        .map(Result::unwrap)
        .collect()
}

fn edit(
    library: &mut Library,
    random: &mut RandomSource,
    world: &mut World,
) -> Result<&'static str, (&'static str, Error)> {
    let items = random.pick_some(&world.items);
    let item = items[0];
    let name = random.one(&NAMES).expect("the test sets up what it needs");
    let other_name = random.one(&NAMES).expect("the test sets up what it needs");
    let folder = random.one(&world.folders);
    let parent = random.one(&world.folders).filter(|_| random.below(4) > 0);
    let (kind, reply) = match (random.below(26), folder) {
        (0, _) => ("rename", library.rename(item, name)),
        (1, _) => ("set note", library.set_note(item, other_name)),
        (2, _) => {
            let stars = Rating::new(random.below(6) as u8).expect("the test sets up what it needs");
            ("rate", library.set_rating(&items, stars))
        }
        (3 | 4, _) => ("tag", library.add_tags(&items, &[name, other_name])),
        (5 | 6, _) => ("remove tag", library.remove_tag(&items, name)),
        (7, _) => ("rename tag", library.rename_tag(name, other_name)),
        (8, _) => ("move to Trash", library.move_to_trash(&items[..1])),
        (9 | 10, _) => ("put back", library.restore_from_trash(&items[..1])),
        (11, _) => {
            let new = random.below(world.contents.len());
            (
                "replace content",
                library.replace_content(item, &world.contents[new]),
            )
        }
        (12, _) => {
            let reply = library.save_query(name, &Query::default());
            ("save search", reply.map(|id| world.queries.push(id)))
        }
        (13, _) if !world.queries.is_empty() => {
            let query = random
                .one(&world.queries)
                .expect("the test sets up what it needs");
            ("delete search", library.delete_query(query))
        }
        (14, Some(folder)) => ("move folder", library.move_folder(folder, parent)),
        (15, Some(folder)) => ("delete folder", library.delete_folder(folder)),
        (16, Some(folder)) => ("put back folder", library.restore_folder(folder)),
        (17, Some(folder)) => ("add to folder", library.add_to_folder(&items, folder)),
        (18, Some(folder)) => (
            "remove from folder",
            library.remove_from_folder(&items, folder),
        ),
        (19, _) => {
            let names: Vec<_> = items.iter().copied().zip([name, other_name]).collect();
            ("rename many", library.rename_many(&names))
        }
        (20, _) => {
            let removed = random.one(&world.items).expect("there are items");
            ("merge", library.merge_duplicates(item, &[removed]))
        }
        (21 | 22, _) => {
            let reply = library.create_annotation(item, random.point(), name);
            (
                "create annotation",
                reply.map(|id| world.annotations.push(id)),
            )
        }
        (23..=25, _) if !world.annotations.is_empty() => {
            let annotation = random
                .one(&world.annotations)
                .expect("there are annotations");
            match random.below(3) {
                0 => (
                    "edit annotation",
                    library.edit_annotation(annotation, other_name),
                ),
                1 => (
                    "move annotation",
                    library.move_annotation(annotation, random.point()),
                ),
                _ => ("delete annotation", library.delete_annotation(annotation)),
            }
        }
        _ => {
            let reply = library.create_folder(name, parent);
            ("create folder", reply.map(|id| world.folders.push(id)))
        }
    };
    reply.map(|()| kind).map_err(|error| (kind, error))
}

fn world(root: &Path, library: &mut Library) -> World {
    let outside = folder();
    World {
        items: (0..6)
            .map(|number| add_text(library, &format!("{number}.txt"), &number.to_string()))
            .collect(),
        folders: Vec::new(),
        queries: Vec::new(),
        annotations: Vec::new(),
        contents: (0..4)
            .map(|number| {
                let source = text(outside.path(), "new.txt", &format!("version {number}"));
                Library::prepare(root, &source).expect("the test sets up what it needs")
            })
            .collect(),
    }
}

fn problems(root: &Path) -> Vec<Problem> {
    check(root, CheckDepth::Full, &|_, _| {})
        .expect("the test sets up what it needs")
        .problems
        .into_iter()
        .filter(|problem| !matches!(problem, Problem::UnregisteredFile { .. }))
        .collect()
}

fn differences(before: &Snapshot, after: &Snapshot) -> BTreeSet<RowKey> {
    before
        .keys()
        .chain(after.keys())
        .filter(|key| before.get(key) != after.get(key))
        .cloned()
        .collect()
}

fn on_many_threads(seeds: usize, prove: impl Fn(u64) + Sync) {
    let thread_count = 6;
    std::thread::scope(|scope| {
        for thread_index in 0..thread_count {
            let prove = &prove;
            scope.spawn(move || {
                for seed in (thread_index..seeds).step_by(thread_count) {
                    prove((seed as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                }
            });
        }
    });
}

fn check_state(
    database: &Connection,
    expected: &(Snapshot, Vec<(i64, String)>),
    direction: &str,
    kind: &str,
    done: OperationKind,
) {
    let now = take_snapshot(database);
    let changed = differences(&expected.0, &now);
    assert!(
        changed.is_empty(),
        "{direction} {kind} ({done:?}): {changed:?}"
    );
    assert_eq!(
        search_texts(database),
        expected.1,
        "{direction} {kind} ({done:?})"
    );
}

#[test]
fn a_single_app_undoes_everything_redoes_everything_and_undoes_again() {
    on_many_threads(60, |seed| {
        let inside = folder();
        let mut random = RandomSource(seed);
        let mut library = open_as(inside.path(), Author::screen("first"));
        let mut world = world(inside.path(), &mut library);
        let database = Connection::open(inside.path().join("rookery.db")).unwrap();
        let start = (take_snapshot(&database), search_texts(&database));
        let mut stages = vec![start];
        let mut operations = Vec::new();
        for _ in 0..60 {
            let before = take_snapshot(&database);
            match edit(&mut library, &mut random, &mut world) {
                Ok(kind) => {
                    stages.push((take_snapshot(&database), search_texts(&database)));
                    operations.push(kind);
                }
                Err((kind, error)) => {
                    assert!(!matches!(error, Error::Database(_)), "{kind}: {error:?}");
                    assert!(
                        take_snapshot(&database) == before,
                        "{kind} failed and changed something"
                    );
                }
            }
            if random.below(6) == 0 && stages.len() > 1 {
                let recovery = 1 + random.below(stages.len() - 1);
                for step in 1..=recovery {
                    let done = library.undo().unwrap();
                    let position = stages.len() - 1 - step;
                    check_state(
                        &database,
                        &stages[position],
                        "undo",
                        operations[position],
                        done,
                    );
                }
                for step in 1..=recovery {
                    let done = library.redo().unwrap();
                    let position = stages.len() - 1 - recovery + step;
                    check_state(
                        &database,
                        &stages[position],
                        "redo",
                        operations[position - 1],
                        done,
                    );
                }
            }
        }
        for _ in 0..2 {
            for position in (0..operations.len()).rev() {
                let reply = library.undo();
                assert!(reply.is_ok(), "undo {}: {reply:?}", operations[position]);
                assert!(
                    (take_snapshot(&database), search_texts(&database)) == stages[position],
                    "undo {}",
                    operations[position]
                );
            }
            for position in 0..operations.len() {
                let reply = library.redo();
                assert!(reply.is_ok(), "redo {}: {reply:?}", operations[position]);
                assert!(
                    (take_snapshot(&database), search_texts(&database)) == stages[position + 1],
                    "redo {}",
                    operations[position]
                );
            }
        }
        drop((library, database));
        let problems = problems(inside.path());
        assert!(problems.is_empty(), "{problems:?}");
    });
}

#[test]
fn undo_between_two_apps_does_not_change_a_value_only_the_other_wrote() {
    let gaps = std::sync::Mutex::new(BTreeMap::<String, usize>::new());
    let done = std::sync::atomic::AtomicUsize::new(0);
    on_many_threads(120, |seed| {
        let inside = folder();
        let mut random = RandomSource(seed);
        let mut apps = [
            open_as(inside.path(), Author::screen("first")),
            open_as(inside.path(), Author::screen("second")),
        ];
        let mut world = world(inside.path(), &mut apps[0]);
        let database = Connection::open(inside.path().join("rookery.db")).unwrap();
        let mut written = [
            BTreeMap::<RowKey, Vec<Option<Value>>>::new(),
            BTreeMap::new(),
        ];
        let mut before = take_snapshot(&database);
        for (key, value) in &before {
            written[0].insert(key.clone(), vec![Some(value.clone())]);
        }
        for _ in 0..80 {
            let turn = random.below(2);
            let recovery = match random.below(5) {
                0 => Some(("undo", apps[turn].undo())),
                1 => Some(("redo", apps[turn].redo())),
                _ => {
                    let _ = edit(&mut apps[turn], &mut random, &mut world);
                    None
                }
            };
            let after = take_snapshot(&database);
            let changed = differences(&before, &after);
            let by_other: BTreeSet<_> = changed
                .iter()
                .filter(|key| {
                    let current = before.get(key).cloned();
                    let wrote = |app: usize| {
                        written[app]
                            .get(key)
                            .is_some_and(|values| values.contains(&current))
                    };
                    wrote(1 - turn) && !wrote(turn)
                })
                .map(|(table, _, column)| format!("{table}.{column}"))
                .collect();
            match recovery {
                Some((direction, Ok(kind))) => {
                    done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    for column in by_other {
                        let missing =
                            format!("{direction} {kind:?} changed the other app's {column}");
                        *gaps.lock().unwrap().entry(missing).or_default() += 1;
                    }
                }
                Some((direction, Err(error))) => {
                    assert!(
                        changed.is_empty(),
                        "{direction} failed with {error:?} and changed something"
                    );
                }
                None => {}
            }
            for key in changed {
                let value = after.get(&key).cloned();
                written[turn].entry(key).or_default().push(value);
            }
            before = after;
            for missing in lost_folders(&database) {
                *gaps.lock().unwrap().entry(missing).or_default() += 1;
            }
        }
        drop((apps, database));
        let problems = problems(inside.path());
        if !problems.is_empty() {
            let missing = format!("check at the end: {problems:?}");
            *gaps.lock().unwrap().entry(missing).or_default() += 1;
        }
    });
    let gaps = gaps.into_inner().unwrap();
    assert!(gaps.is_empty(), "in {done:?} rounds: {gaps:#?}");
}

fn lost_folders(database: &Connection) -> Vec<String> {
    let pragmas = [
        (
            "live folder inside a folder in the Trash",
            "SELECT count(*) FROM folder JOIN folder AS parent ON parent.id = folder.parent
             WHERE folder.trashed_at IS NULL AND parent.trashed_at IS NOT NULL",
        ),
        (
            "folders in a cycle",
            "WITH RECURSIVE reachable (id) AS (
                 SELECT id FROM folder WHERE parent IS NULL
                 UNION SELECT folder.id FROM folder JOIN reachable ON folder.parent = reachable.id
             )
             SELECT count(*) FROM folder WHERE id NOT IN (SELECT id FROM reachable)",
        ),
    ];
    pragmas
        .into_iter()
        .filter(|(_, sql)| {
            database
                .query_row(sql, [], |thread_index| thread_index.get::<_, u32>(0))
                .expect("the test sets up what it needs")
                > 0
        })
        .map(|(missing, _)| missing.to_owned())
        .collect()
}

#[test]
fn without_undo_no_folder_is_lost() {
    on_many_threads(60, |seed| {
        let inside = folder();
        let mut random = RandomSource(seed);
        let mut apps = [
            open_as(inside.path(), Author::screen("first")),
            open_as(inside.path(), Author::screen("second")),
        ];
        let mut world = world(inside.path(), &mut apps[0]);
        let database = Connection::open(inside.path().join("rookery.db")).unwrap();
        for _ in 0..150 {
            let _ = edit(&mut apps[random.below(2)], &mut random, &mut world);
            assert_eq!(lost_folders(&database), [""; 0]);
        }
        drop((apps, database));
        let problems = problems(inside.path());
        assert!(problems.is_empty(), "{problems:?}");
    });
}

#[test]
fn random_dry_runs_do_not_change_the_database_and_reply_like_real_writes() {
    on_many_threads(60, |seed| {
        let inside = folder();
        let mut random = RandomSource(seed);
        let mut library = open_as(inside.path(), Author::screen("first"));
        let mut dry_run =
            open_as(inside.path(), Author::screen("first")).with_effect(Effect::DryRun);
        let mut world = world(inside.path(), &mut library);
        let stuck_files: Vec<ItemId> = library
            .add_prepared(&world.contents)
            .unwrap()
            .into_iter()
            .map(rookery_store::Added::item)
            .collect();
        assert_eq!(stuck_files.len(), world.contents.len());
        let database = Connection::open(inside.path().join("rookery.db")).unwrap();
        let count = || -> i64 {
            database
                .query_row(
                    "SELECT (SELECT count(*) FROM operation) * 1000000
                          + (SELECT count(*) FROM change) * 1000
                          + (SELECT sum(undone) FROM operation)",
                    [],
                    |thread_index| thread_index.get(0),
                )
                .unwrap()
        };
        for _ in 0..60 {
            let before = (take_snapshot(&database), search_texts(&database), count());
            let (plan, done) = match random.below(8) {
                0 => (
                    dry_run.undo().map_err(|error| error.to_string()),
                    library.undo().map_err(|error| error.to_string()),
                ),
                1 => {
                    let plan = dry_run.redo().map_err(|error| error.to_string());
                    assert!((take_snapshot(&database), search_texts(&database), count()) == before);
                    (plan, library.redo().map_err(|error| error.to_string()))
                }
                2 => {
                    let plan = dry_run.empty_trash(Duration::ZERO);
                    assert!((take_snapshot(&database), search_texts(&database), count()) == before);
                    let done = library.empty_trash(Duration::ZERO);
                    assert_eq!(plan.unwrap(), done.unwrap());
                    continue;
                }
                _ => {
                    let mut backup = RandomSource(random.0);
                    let (folders, queries) = (world.folders.len(), world.queries.len());
                    let plan = edit(&mut dry_run, &mut backup, &mut world);
                    world.folders.truncate(folders);
                    world.queries.truncate(queries);
                    assert!((take_snapshot(&database), search_texts(&database), count()) == before);
                    let done = edit(&mut library, &mut random, &mut world);
                    if matches!(done, Err((_, Error::MissingOriginal))) {
                        continue;
                    }
                    assert_eq!(
                        plan.map_err(|(kind, error)| format!("{kind}: {error}")),
                        done.map_err(|(kind, error)| format!("{kind}: {error}"))
                    );
                    continue;
                }
            };
            assert_eq!(plan, done);
        }
    });
}

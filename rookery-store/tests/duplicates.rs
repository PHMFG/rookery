mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::{add_text, folder, open, open_as, text};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage};
use rookery_store::{
    Added, Author, CheckDepth, Effect, Error, ItemDetails, ItemId, Library, OperationKind, Problem,
    ProgressFn, Query, Rating, Reader, Similarity, ThumbnailScope, check, repair,
};
use rusqlite::Connection;

const NO_PROGRESS: ProgressFn<'static> = &|_, _| {};
const MACOS_DISPLAY_P3: &str = "/System/Library/ColorSync/Profiles/Display P3.icc";

struct Camera {
    width: u32,
    height: u32,
    sideways: f32,
    film: [f32; 3],
}

const LARGE: Camera = Camera {
    width: 800,
    height: 600,
    sideways: 0.0,
    film: [1.0, 0.8, 0.5],
};

impl Camera {
    fn frame_shot(&self) -> RgbImage {
        RgbImage::from_fn(self.width, self.height, |x, y| {
            let x = (x as f32 + 0.5) / self.width as f32 + self.sideways;
            let y = (y as f32 + 0.5) / self.height as f32;
            let waves = (x * 11.0).sin() + (y * 7.0 + x * 5.0).cos() + (x * 31.0 + y * 23.0).sin();
            Rgb(self
                .film
                .map(|weight| (110.0 + 45.0 * waves * weight) as u8))
        })
    }

    fn photograph(&self, path: &Path) -> PathBuf {
        let mut data = Vec::new();
        self.frame_shot()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut data, 70))
            .expect("a foto de teste é escrita");
        fs::write(path, data).expect("a pasta temporária aceita escrita");
        path.to_path_buf()
    }

    fn photograph_in_display_p3(&self, path: &Path) -> PathBuf {
        let profile = fs::read(MACOS_DISPLAY_P3).expect("o macOS traz o perfil");
        let mut data = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut data, 90);
        encoder
            .set_icc_profile(profile)
            .expect("o JPEG aceita perfil");
        self.frame_shot()
            .write_with_encoder(encoder)
            .expect("a foto de teste é escrita");
        fs::write(path, data).expect("a pasta temporária aceita escrita");
        path.to_path_buf()
    }

    fn add(&self, library: &mut Library, name: &str) -> ItemId {
        let outside = folder();
        let photo = self.photograph(&outside.path().join(name));
        library.add(&photo).expect("a foto entra").item()
    }
}

fn as_heic(photo: &Path) -> PathBuf {
    let destination = photo.with_extension("heic");
    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", "heic"])
        .arg(photo)
        .arg("--out")
        .arg(&destination)
        .output()
        .expect("o macOS traz o sips");
    assert!(output.status.success(), "{output:?}");
    destination
}

fn groups(reader: &Reader) -> Vec<(Similarity, Vec<ItemId>)> {
    let groups = reader.duplicates().expect("a biblioteca abre");
    groups
        .into_iter()
        .map(|group| {
            let items = group.items.iter().map(|entry| {
                reader
                    .item_id(entry.sequence)
                    .expect("o item do grupo existe")
            });
            (group.similarity, items.collect())
        })
        .collect()
}

fn details(library: &Library, item: ItemId) -> ItemDetails {
    library
        .reader()
        .and_then(|reader| reader.details(item))
        .expect("o item existe")
}

#[test]
fn the_same_photo_in_two_sizes_lands_in_the_same_group() {
    let inside = folder();
    let mut library = open(inside.path());
    let small = Camera {
        width: 320,
        height: 240,
        ..LARGE
    };
    let small = small.add(&mut library, "pequena.jpg");
    let large = LARGE.add(&mut library, "grande.jpg");
    let reader = library.reader().unwrap();
    assert_eq!(groups(&reader), [(Similarity::Similar, vec![large, small])]);
}

#[test]
fn an_iphone_photo_in_heic_and_in_jpeg_lands_in_the_same_group() {
    let (inside, outside) = (folder(), folder());
    let mut library = open(inside.path());
    let colorful = Camera {
        film: [1.0, 0.1, -0.9],
        ..LARGE
    };
    let heic = as_heic(&colorful.photograph_in_display_p3(&outside.path().join("original.jpg")));
    let smaller = Camera {
        width: 400,
        height: 300,
        ..colorful
    }
    .photograph_in_display_p3(&outside.path().join("enviada.jpg"));
    let items = [heic, smaller].map(|photo| library.add(&photo).expect("a foto entra").item());
    assert_eq!(
        groups(&library.reader().unwrap()),
        [(Similarity::Similar, items.to_vec())]
    );
}

#[test]
fn another_photo_of_the_same_scene_is_not_the_same_photo() {
    let inside = folder();
    let mut library = open(inside.path());
    let others = [
        LARGE,
        Camera {
            sideways: 0.02,
            ..LARGE
        },
        Camera {
            film: [0.5, 0.8, 1.0],
            ..LARGE
        },
        Camera {
            width: 600,
            height: 600,
            ..LARGE
        },
    ];
    for (number, camera) in others.iter().enumerate() {
        camera.add(&mut library, &format!("{number}.jpg"));
    }
    let reader = library.reader().unwrap();
    assert_eq!(groups(&reader), []);
    assert_eq!(reader.total().unwrap(), 4);
}

#[test]
fn the_same_file_twice_is_two_items_and_one_original() {
    let (inside, outside) = (folder(), folder());
    let mut library = open(inside.path());
    let note = text(outside.path(), "nota.txt", "igual");
    let Added::New(first) = library.add(&note).unwrap() else {
        unreachable!("a biblioteca estava vazia")
    };
    let Added::Duplicate(second) = library.add(&note).unwrap() else {
        unreachable!("o arquivo já estava na biblioteca")
    };
    add_text(&mut library, "outra.txt", "diferente");
    let reader = library.reader().unwrap();
    assert_eq!(
        groups(&reader),
        [(Similarity::Identical, vec![first, second])]
    );
    assert_eq!(reader.summary().unwrap().originals, 2);
}

#[test]
fn at_the_same_size_the_oldest_item_comes_first() {
    let bright = LARGE;
    let dark = Camera {
        film: [0.98, 0.78, 0.48],
        ..LARGE
    };
    for cameras in [[&bright, &dark, &bright], [&dark, &bright, &dark]] {
        let inside = folder();
        let mut library = open(inside.path());
        let small = Camera {
            width: 400,
            height: 300,
            ..LARGE
        }
        .add(&mut library, "pequena.jpg");
        let mut items = cameras
            .map(|camera| camera.add(&mut library, "grande.jpg"))
            .to_vec();
        items.push(small);
        assert_eq!(
            groups(&library.reader().unwrap()),
            [(Similarity::Similar, items)]
        );
    }
}

#[test]
fn what_is_in_the_trash_does_not_count_as_duplicate() {
    let inside = folder();
    let mut library = open(inside.path());
    let backups = [
        add_text(&mut library, "a.txt", "igual"),
        add_text(&mut library, "b.txt", "igual"),
        LARGE.add(&mut library, "grande.jpg"),
        Camera {
            width: 400,
            height: 300,
            ..LARGE
        }
        .add(&mut library, "media.jpg"),
    ];
    let reader = library.reader().unwrap();
    assert_eq!(groups(&reader).len(), 2);
    library.move_to_trash(&[backups[0], backups[3]]).unwrap();
    assert_eq!(groups(&reader), []);
}

#[test]
fn merging_combines_the_organization_and_one_undo_reverts_it() {
    let inside = folder();
    let mut library = open(inside.path());
    let kept = add_text(&mut library, "a.txt", "igual");
    let removed = add_text(&mut library, "b.txt", "igual");
    let beach = library.create_folder("Praia", None).unwrap();
    let trip = library.create_folder("Viagem", None).unwrap();
    library.add_to_folder(&[kept, removed], beach).unwrap();
    library.add_to_folder(&[removed], trip).unwrap();
    library.add_tags(&[kept], &["mar"]).unwrap();
    library.add_tags(&[removed], &["mar", "sol"]).unwrap();
    library.set_note(kept, "de manhã").unwrap();
    library.set_note(removed, "com a família").unwrap();
    library.set_rating(&[removed], Rating::MAX).unwrap();
    library
        .set_source_url(removed, "https://exemplo.com")
        .unwrap();
    let before = (details(&library, kept), details(&library, removed));

    library.merge_duplicates(kept, &[kept, removed]).unwrap();
    let merged = details(&library, kept);
    assert_eq!(merged.name, "a.txt");
    assert_eq!(merged.folders, [beach, trip]);
    assert_eq!(merged.tags, ["mar", "sol"]);
    assert_eq!(merged.note, "de manhã\n\ncom a família");
    assert_eq!(merged.rating, Rating::MAX);
    assert_eq!(merged.source_url, "https://exemplo.com");
    assert!(merged.trashed_at.is_none());
    assert!(details(&library, removed).trashed_at.is_some());
    assert_eq!(groups(&library.reader().unwrap()), []);

    assert_eq!(library.undo().unwrap(), OperationKind::Merge);
    assert_eq!(
        (details(&library, kept), details(&library, removed)),
        before
    );
    assert_eq!(library.redo().unwrap(), OperationKind::Merge);
    assert_eq!(details(&library, kept), merged);
}

#[test]
fn merging_again_does_not_repeat_the_note() {
    let inside = folder();
    let mut library = open(inside.path());
    let items: Vec<_> = ["a.txt", "b.txt", "c.txt"]
        .map(|name| add_text(&mut library, name, "igual"))
        .into();
    for item in &items[1..] {
        library.set_note(*item, "mesma nota").unwrap();
    }
    library.merge_duplicates(items[0], &items).unwrap();
    assert_eq!(details(&library, items[0]).note, "mesma nota");
}

#[test]
fn a_note_that_is_only_a_piece_of_the_other_is_not_lost() {
    for (kept, removed, merged) in [
        (
            "Não usar na capa",
            "usar na capa",
            "Não usar na capa\n\nusar na capa",
        ),
        (
            "usar na capa",
            "Não usar na capa",
            "usar na capa\n\nNão usar na capa",
        ),
        ("mar\n\nsol", "sol", "mar\n\nsol"),
        ("sol", "mar\n\nsol", "mar\n\nsol"),
        ("mar\n\nsol\n\nlua", "mar\n\nsol", "mar\n\nsol\n\nlua"),
        ("", "mar", "mar"),
        ("mar", "", "mar"),
        ("", "", ""),
    ] {
        let inside = folder();
        let mut library = open(inside.path());
        let items = [("a.txt", kept), ("b.txt", removed)].map(|(name, note)| {
            let item = add_text(&mut library, name, "igual");
            library.set_note(item, note).unwrap();
            item
        });
        library.merge_duplicates(items[0], &items).unwrap();
        assert_eq!(details(&library, items[0]).note, merged);
        library.restore_from_trash(&items[1..]).unwrap();
        library.merge_duplicates(items[0], &items).unwrap();
        assert_eq!(details(&library, items[0]).note, merged);
        library.restore_from_trash(&items[1..]).unwrap();
        library.merge_duplicates(items[1], &items).unwrap();
        assert_eq!(details(&library, items[1]).note, merged);
    }
}

fn two_apps_and_two_identical_items(inside: &Path) -> (Library, Library, [ItemId; 2]) {
    let mut one = open_as(inside, Author::screen("um"));
    let two = open_as(inside, Author::screen("dois"));
    let items = ["a.txt", "b.txt"].map(|name| add_text(&mut one, name, "igual"));
    (one, two, items)
}

#[test]
fn redo_does_not_merge_over_what_another_app_wrote() {
    type Edit = fn(&mut Library, ItemId) -> Result<(), Error>;
    let edits: [Edit; 5] = [
        |library, item| library.add_tags(&[item], &["mar"]),
        |library, item| library.set_note(item, "do outro app"),
        |library, item| library.set_rating(&[item], Rating::MAX),
        |library, item| library.set_source_url(item, "https://exemplo.com"),
        |library, item| {
            let beach = library.create_folder("Praia", None)?;
            library.add_to_folder(&[item], beach)
        },
    ];
    for write in edits {
        for which in [0, 1] {
            let inside = folder();
            let (mut one, mut two, items) = two_apps_and_two_identical_items(inside.path());
            one.merge_duplicates(items[0], &items).unwrap();
            one.undo().unwrap();
            write(&mut two, items[which]).unwrap();
            let before = items.map(|item| details(&one, item));
            assert!(matches!(one.redo(), Err(Error::ChangedSince)));
            assert_eq!(items.map(|item| details(&one, item)), before);
            one.merge_duplicates(items[0], &items).unwrap();
        }
    }
}

#[test]
fn redo_does_not_merge_over_what_another_app_brought_back() {
    let inside = folder();
    let (mut one, mut two, items) = two_apps_and_two_identical_items(inside.path());
    two.add_tags(&items[1..], &["mar"]).unwrap();
    two.undo().unwrap();
    one.merge_duplicates(items[0], &items).unwrap();
    one.undo().unwrap();
    two.redo().unwrap();
    assert!(matches!(one.redo(), Err(Error::ChangedSince)));
    assert_eq!(details(&one, items[1]).tags, ["mar"]);
    assert!(details(&one, items[1]).trashed_at.is_none());
}

#[test]
fn redo_merges_when_the_other_app_touched_something_else() {
    let inside = folder();
    let (mut one, mut two, items) = two_apps_and_two_identical_items(inside.path());
    let foreign = add_text(&mut one, "c.txt", "outro");
    one.add_tags(&items[1..], &["sol"]).unwrap();
    one.merge_duplicates(items[0], &items).unwrap();
    one.undo().unwrap();
    one.undo().unwrap();
    two.add_tags(&[foreign], &["mar"]).unwrap();
    two.create_folder("Praia", None).unwrap();
    two.set_note(items[0], "engano").unwrap();
    two.undo().unwrap();
    assert_eq!(one.redo().unwrap(), OperationKind::AddTags);
    assert_eq!(one.redo().unwrap(), OperationKind::Merge);
    assert_eq!(details(&one, items[0]).tags, ["sol"]);
    assert!(details(&one, items[1]).trashed_at.is_some());
}

#[test]
fn nothing_is_merged_if_one_of_the_items_is_already_in_the_trash() {
    let inside = folder();
    let mut library = open(inside.path());
    let items: Vec<_> = ["a.txt", "b.txt", "c.txt"]
        .map(|name| add_text(&mut library, name, "igual"))
        .into();
    library.add_tags(&items[1..2], &["mar"]).unwrap();
    library.move_to_trash(&items[2..]).unwrap();
    for (kept, leave) in [(items[0], &items[1..]), (items[2], &items[..1])] {
        assert!(matches!(
            library.merge_duplicates(kept, leave),
            Err(Error::ItemNotFound)
        ));
    }
    assert!(details(&library, items[0]).tags.is_empty());
    assert_eq!(library.reader().unwrap().total().unwrap(), 2);
}

#[test]
fn without_signatures_only_identical_ones_show_up_until_prepared() {
    let inside = folder();
    let mut library = open(inside.path());
    LARGE.add(&mut library, "grande.jpg");
    let small = Camera {
        width: 400,
        height: 300,
        ..LARGE
    };
    small.add(&mut library, "pequena.jpg");
    add_text(&mut library, "a.txt", "igual");
    add_text(&mut library, "b.txt", "igual");
    drop(library);
    Connection::open(inside.path().join("miniaturas.db"))
        .unwrap()
        .execute_batch("DROP TABLE assinatura")
        .unwrap();
    let reader = Reader::open(inside.path()).unwrap();
    let identical_only = groups(&reader);
    assert_eq!(identical_only.len(), 1);
    assert_eq!(identical_only[0].0, Similarity::Identical);

    let mut dry_run = open(inside.path()).with_effect(Effect::DryRun);
    assert_eq!(dry_run.prepare_duplicates(NO_PROGRESS).unwrap(), 2);
    assert_eq!(groups(&reader).len(), 1);
    let mut library = open(inside.path());
    assert_eq!(library.prepare_duplicates(NO_PROGRESS).unwrap(), 2);
    assert_eq!(library.prepare_duplicates(NO_PROGRESS).unwrap(), 0);
    assert_eq!(groups(&reader).len(), 2);
}

fn corrupt_a_free_page(thumbnails: &Path) {
    let database = Connection::open(thumbnails).expect("o banco das miniaturas abre");
    database
        .execute_batch(
            "DROP TABLE assinatura;
             CREATE TABLE sobra (dados BLOB);
             INSERT INTO sobra VALUES (zeroblob(40000));
             DROP TABLE sobra;
             PRAGMA wal_checkpoint(TRUNCATE);",
        )
        .expect("o banco das miniaturas aceita escrita");
    drop(database);
    let mut data = fs::read(thumbnails).expect("o arquivo existe");
    let number = |position: usize| {
        u32::from_be_bytes([
            data[position],
            data[position + 1],
            data[position + 2],
            data[position + 3],
        ]) as usize
    };
    let (size, free) = (
        usize::from(u16::from_be_bytes([data[16], data[17]])),
        number(32),
    );
    assert!(free > 0, "há uma página livre");
    data[(free - 1) * size..free * size].fill(0xEE);
    fs::write(thumbnails, data).expect("a pasta temporária aceita escrita");
}

#[test]
fn thumbnails_with_a_corrupted_free_page_do_not_block_opening_or_adding() {
    let inside = folder();
    let mut library = open(inside.path());
    LARGE.add(&mut library, "grande.jpg");
    let equal = ["a.txt", "b.txt"].map(|name| add_text(&mut library, name, "igual"));
    drop(library);
    corrupt_a_free_page(&inside.path().join("miniaturas.db"));

    let mut library = open(inside.path());
    let reader = library.reader().unwrap();
    let large = reader.find(&Query::default()).unwrap();
    let with_thumbnail = large
        .iter()
        .filter(|entry| reader.thumbnail(entry.sequence).unwrap().is_some());
    assert_eq!(with_thumbnail.count(), 1);
    assert_eq!(groups(&reader), [(Similarity::Identical, equal.to_vec())]);
    assert!(matches!(
        library.prepare_duplicates(NO_PROGRESS),
        Err(Error::Database(_))
    ));
    Camera {
        width: 40,
        height: 30,
        ..LARGE
    }
    .add(&mut library, "nova.jpg");
    assert_eq!(reader.total().unwrap(), 4);

    drop((reader, library));
    let report = check(inside.path(), CheckDepth::Quick, NO_PROGRESS).unwrap();
    assert_eq!(report.problems, [Problem::DamagedThumbnails]);
    let maintenance = Author::maintenance("teste");
    repair(inside.path(), maintenance, Effect::Apply, NO_PROGRESS).unwrap();
    let mut library = open(inside.path());
    assert_eq!(library.prepare_duplicates(NO_PROGRESS).unwrap(), 0);
}

#[test]
fn the_signature_follows_the_thumbnail() {
    let inside = folder();
    let mut library = open(inside.path());
    let item = LARGE.add(&mut library, "grande.jpg");
    let signatures = || -> usize {
        Connection::open(inside.path().join("miniaturas.db"))
            .unwrap()
            .query_row("SELECT count(*) FROM assinatura", [], |row| row.get(0))
            .unwrap()
    };
    assert_eq!(signatures(), 1);
    library
        .rebuild_thumbnails(ThumbnailScope::All, NO_PROGRESS)
        .unwrap();
    assert_eq!(signatures(), 1);
    library.move_to_trash(&[item]).unwrap();
    library.empty_trash(Duration::ZERO).unwrap();
    assert_eq!(signatures(), 0);
}

mod common;

use std::fs;

use common::{add_text, files, folder, image, open, text};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
use rookery_store::{
    Added, Author, ChangeKind, Condition, Error, FileKind, Library, Query, Reader, THUMBNAIL_SIZE,
};

#[test]
fn the_original_stays_identical_to_what_came_in() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "cat.PNG", [200, 40, 10]);
    let mut library = open(inside.path());
    let added = library.add(&source).unwrap();
    let original = library.original_path(added.item()).unwrap();
    assert_eq!(fs::read(&source).unwrap(), fs::read(&original).unwrap());
    assert_eq!(original.extension().unwrap(), "png");
}

#[test]
fn duplicate_content_takes_no_extra_space() {
    let (outside, inside) = (folder(), folder());
    let first = image(outside.path(), "a.png", [1, 2, 3]);
    let second = image(outside.path(), "b.png", [1, 2, 3]);
    let mut library = open(inside.path());
    assert!(matches!(library.add(&first).unwrap(), Added::New(_)));
    assert!(matches!(library.add(&second).unwrap(), Added::Duplicate(_)));
    assert_eq!(files(&inside.path().join("originais")).len(), 1);
    assert_eq!(
        library
            .reader()
            .unwrap()
            .find(&Query::default())
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn the_index_has_dimensions_and_color_without_opening_the_image() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "a.png", [200, 40, 10]);
    let mut library = open(inside.path());
    library.add(&source).unwrap();
    let index = library.reader().unwrap().find(&Query::default()).unwrap();
    assert_eq!((index[0].width, index[0].height), (800, 400));
    assert_eq!(index[0].color, [200, 40, 10]);
}

#[test]
fn a_thumbnail_fits_the_maximum_side_and_keeps_the_ratio() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "a.png", [9, 9, 9]);
    let mut library = open(inside.path());
    library.add(&source).unwrap();
    let reader = library.reader().unwrap();
    let sequence = reader.find(&Query::default()).unwrap()[0].sequence;
    let thumbnail = image::load_from_memory(&reader.thumbnail(sequence).unwrap().unwrap()).unwrap();
    assert_eq!(
        (thumbnail.width(), thumbnail.height()),
        (THUMBNAIL_SIZE, THUMBNAIL_SIZE / 2)
    );
}

#[test]
fn the_thumbnail_of_a_transparent_image_stays_transparent() {
    let (outside, inside) = (folder(), folder());
    let source = outside.path().join("a.png");
    RgbaImage::from_pixel(300, 300, Rgba([255, 0, 0, 0]))
        .save(&source)
        .unwrap();
    let mut library = open(inside.path());
    library.add(&source).unwrap();
    let reader = library.reader().unwrap();
    let sequence = reader.find(&Query::default()).unwrap()[0].sequence;
    let thumbnail = image::load_from_memory(&reader.thumbnail(sequence).unwrap().unwrap()).unwrap();
    assert_eq!(thumbnail.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn a_damaged_file_gets_in_without_a_thumbnail() {
    let (outside, inside) = (folder(), folder());
    let source = outside.path().join("broken.jpg");
    fs::write(&source, b"this is not an image").unwrap();
    let mut library = open(inside.path());
    library.add(&source).unwrap();
    let reader = library.reader().unwrap();
    let sequence = reader.find(&Query::default()).unwrap()[0].sequence;
    assert_eq!(reader.thumbnail(sequence).unwrap(), None);
}

#[test]
fn a_file_that_does_not_exist_leaves_no_trace() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let error = library
        .add(&outside.path().join("vanished.png"))
        .unwrap_err();
    assert!(matches!(error, Error::File { .. }));
    assert!(files(&inside.path().join("originais")).is_empty());
    assert!(
        library
            .reader()
            .unwrap()
            .find(&Query::default())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn item_comes_back_from_trash_with_its_original() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "a.png", [5, 5, 5]);
    let mut library = open(inside.path());
    let item = library.add(&source).unwrap().item();
    let reader = library.reader().unwrap();
    library.move_to_trash(&[item]).unwrap();
    assert!(reader.find(&Query::default()).unwrap().is_empty());
    assert!(library.original_path(item).unwrap().exists());
    library.restore_from_trash(&[item]).unwrap();
    assert_eq!(reader.find(&Query::default()).unwrap().len(), 1);
}

#[test]
fn moving_to_the_trash_twice_reports_it() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "a.png", [5, 5, 5]);
    let mut library = open(inside.path());
    let item = library.add(&source).unwrap().item();
    library.move_to_trash(&[item]).unwrap();
    assert!(matches!(
        library.move_to_trash(&[item]),
        Err(Error::ItemNotFound)
    ));
}

#[test]
fn another_app_learns_what_changed_since_last_time() {
    let (outside, inside) = (folder(), folder());
    let source = image(outside.path(), "a.png", [5, 5, 5]);
    let mut first = open(inside.path());
    let other = open(inside.path()).reader().unwrap();
    let item = first.add(&source).unwrap().item();
    let seen_changes = other.changes_since(0).unwrap();
    assert_eq!(seen_changes.len(), 1);
    first.move_to_trash(&[item]).unwrap();
    let new_changes = other.changes_since(seen_changes[0].number).unwrap();
    assert_eq!(
        new_changes
            .iter()
            .map(|m| (m.item, m.kind))
            .collect::<Vec<_>>(),
        [(Some(item), ChangeKind::Trashed)]
    );
}

#[test]
fn a_sideways_phone_photo_shows_upright() {
    const ROTATE_90_DEGREES: [u8; 26] = [
        b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    let (outside, inside) = (folder(), folder());
    let source = outside.path().join("photo.jpg");
    let mut encoder = JpegEncoder::new(fs::File::create(&source).unwrap());
    encoder
        .set_exif_metadata(ROTATE_90_DEGREES.to_vec())
        .unwrap();
    RgbImage::from_pixel(80, 40, Rgb([9, 9, 9]))
        .write_with_encoder(encoder)
        .unwrap();
    let mut library = open(inside.path());
    library.add(&source).unwrap();
    let index = library.reader().unwrap().find(&Query::default()).unwrap();
    assert_eq!((index[0].width, index[0].height), (40, 80));
}

#[test]
fn opening_a_folder_that_vanished_does_not_create_another_library() {
    let outside = folder();
    let vanished = outside.path().join("disk/library");
    for reply in [
        Library::open(&vanished, Author::screen("test")).map(drop),
        Reader::open(&vanished).map(drop),
    ] {
        assert!(matches!(reply, Err(Error::LibraryNotFound { .. })));
    }
    assert!(!vanished.exists());
}

#[test]
fn a_library_is_not_created_among_other_files() {
    let busy = folder();
    text(busy.path(), "thesis.txt", "important");
    let reply = Library::open_or_create(busy.path(), Author::screen("test"));
    assert!(matches!(reply, Err(Error::FolderNotEmpty { .. })));
    assert_eq!(files(busy.path()).len(), 1);
}

#[test]
fn each_format_gets_in_with_the_right_kind_and_condition() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let cases = [
        (
            image(outside.path(), "a.png", [1, 1, 1]),
            FileKind::Image,
            Condition::Intact,
        ),
        (
            text(outside.path(), "b.jpg", "broken"),
            FileKind::Image,
            Condition::Damaged,
        ),
        (
            text(outside.path(), "c.heic", "no reader"),
            FileKind::Image,
            Condition::NoPreview,
        ),
        (
            text(outside.path(), "d.mp4", "film"),
            FileKind::Video,
            Condition::NoPreview,
        ),
        (
            text(outside.path(), "e.glb", "model"),
            FileKind::Model3d,
            Condition::NoPreview,
        ),
        (
            text(outside.path(), "f", "no name"),
            FileKind::Other,
            Condition::NoPreview,
        ),
    ];
    for (source, kind, condition) in cases {
        let item = library.add(&source).unwrap().item();
        let details = library.reader().unwrap().details(item).unwrap();
        assert_eq!(
            (details.kind, details.condition),
            (kind, condition),
            "{source:?}"
        );
        assert!(details.original.is_file());
    }
}

#[test]
fn same_content_under_another_extension_takes_a_single_file() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let jpg = text(outside.path(), "a.jpg", "same");
    let jpeg = text(outside.path(), "b.jpeg", "same");
    library.add(&jpg).unwrap();
    let item = library.add(&jpeg).unwrap().item();
    assert_eq!(files(&inside.path().join("originais")).len(), 1);
    assert!(library.original_path(item).unwrap().is_file());
}

#[test]
fn an_original_deleted_between_preparing_and_adding_is_refused() {
    let (outside, inside) = (folder(), folder());
    let mut library = open(inside.path());
    let source = text(outside.path(), "a.txt", "some");
    let prepared = Library::prepare(inside.path(), &source).unwrap();
    for original in files(&inside.path().join("originais")) {
        fs::remove_file(original).unwrap();
    }
    assert!(matches!(
        library.add_prepared([&prepared]),
        Err(Error::MissingOriginal)
    ));
    assert_eq!(library.reader().unwrap().total().unwrap(), 0);
}

#[test]
fn corrupted_thumbnails_do_not_block_opening() {
    let inside = folder();
    add_text(&mut open(inside.path()), "a.txt", "one");
    fs::write(inside.path().join("miniaturas.db"), [7; 9000]).unwrap();
    assert_eq!(open(inside.path()).reader().unwrap().total().unwrap(), 1);
}

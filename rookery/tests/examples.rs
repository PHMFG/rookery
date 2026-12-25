#[path = "../examples/album.rs"]
#[expect(
    dead_code,
    reason = "the test opens the window without going through main"
)]
mod album;
#[path = "../examples/start.rs"]
#[expect(
    dead_code,
    reason = "the test opens the window without going through main"
)]
mod start;

use gpui::TestAppContext;
use image::{Rgb, RgbImage};
use rookery::store::{Author, Library, Query, Reader};

#[gpui::test]
fn start_example_opens_a_window(cx: &mut TestAppContext) {
    cx.update(start::open);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
}

#[gpui::test]
fn complete_example_adds_the_photos_only_once(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (library, photos) = (folder.path().join("library"), folder.path().join("photos"));
    std::fs::create_dir(&photos).expect("the temporary folder is writable");
    for (name, color) in [("jay", [58, 95, 138]), ("kiskadee", [176, 138, 60])] {
        RgbImage::from_pixel(64, 48, Rgb(color))
            .save(photos.join(format!("{name}.png")))
            .expect("the temporary folder is writable");
    }
    cx.executor().allow_parking();
    for window_count in 1..=2 {
        cx.update(|cx| album::open(library.clone(), photos.clone(), cx));
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), window_count);
        let added = Reader::open(&library)
            .and_then(|reader| reader.count(&Query::default()))
            .expect("the example created the library");
        assert_eq!(added, 2);
    }
}

#[gpui::test]
fn complete_example_does_not_add_again_what_is_in_the_trash(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (library, photos) = (folder.path().join("library"), folder.path().join("photos"));
    std::fs::create_dir(&photos).expect("the temporary folder is writable");
    RgbImage::from_pixel(64, 48, Rgb([58, 95, 138]))
        .save(photos.join("jay.png"))
        .expect("the temporary folder is writable");
    cx.executor().allow_parking();
    cx.update(|cx| album::open(library.clone(), photos.clone(), cx));
    cx.run_until_parked();
    let items = Reader::open(&library)
        .and_then(|reader| reader.item_ids(&Query::default()))
        .expect("the example created the library");
    Library::open(&library, Author::screen("album"))
        .and_then(|mut library| library.move_to_trash(&items))
        .expect("the photo goes to Trash");
    cx.update(|cx| album::open(library.clone(), photos.clone(), cx));
    cx.run_until_parked();
    let summary = Reader::open(&library)
        .and_then(|reader| reader.summary())
        .expect("the library opens");
    assert_eq!((summary.items, summary.trashed), (0, 1));
}

#[gpui::test]
fn complete_example_does_not_add_the_photos_to_an_existing_library(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let (library, photos) = (folder.path().join("library"), folder.path().join("photos"));
    std::fs::create_dir(&photos).expect("the temporary folder is writable");
    RgbImage::from_pixel(64, 48, Rgb([58, 95, 138]))
        .save(photos.join("jay.png"))
        .expect("the temporary folder is writable");
    drop(
        Library::open_or_create(&library, Author::screen("other")).expect("the library is created"),
    );
    cx.executor().allow_parking();
    cx.update(|cx| album::open(library.clone(), photos.clone(), cx));
    cx.run_until_parked();
    let added = Reader::open(&library)
        .and_then(|reader| reader.total())
        .expect("the library opens");
    assert_eq!(added, 0);
}

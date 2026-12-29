mod arrival;

use std::path::Path;

use arrival::{Arrival, add_image, copied};
use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat, TestAppContext};
use rookery::store::{Author, Library};

const PIXELS: &[u8] = b"the bytes of an image";

fn image() -> Image {
    Image::from_bytes(ImageFormat::Png, PIXELS.to_vec())
}

#[gpui::test]
async fn a_copied_image_arrives_as_an_image(cx: &mut TestAppContext) {
    let mut item = ClipboardItem::new_image(&image());
    item.entries
        .push(ClipboardItem::new_string("jay".into()).entries.remove(0));
    cx.write_to_clipboard(item);
    let arrival = cx.update(|cx| copied(cx)).await;
    assert!(matches!(arrival, Some(Arrival::Image(copied)) if copied == image()));
}

#[gpui::test]
async fn copied_files_arrive_as_files(cx: &mut TestAppContext) {
    let file = Path::new("/tmp/jay.png");
    let paths = ExternalPaths([file.to_owned()].into_iter().collect());
    cx.write_to_clipboard(ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(paths)],
    });
    let arrival = cx.update(|cx| copied(cx)).await;
    assert!(matches!(arrival, Some(Arrival::Files(files)) if files == [file]));
}

#[gpui::test]
async fn copied_text_brings_nothing(cx: &mut TestAppContext) {
    cx.write_to_clipboard(ClipboardItem::new_string("jay".into()));
    assert!(cx.update(|cx| copied(cx)).await.is_none());
}

#[test]
fn a_pasted_image_becomes_an_item_with_the_same_bytes() {
    let folder = tempfile::tempdir().expect("the temporary folder is writable");
    let mut library = Library::open_or_create(folder.path(), Author::screen("album"))
        .expect("the library is created");
    let item = add_image(&mut library, &image()).expect("the image goes in");
    let details = library
        .reader()
        .and_then(|reader| reader.details(item))
        .expect("the item exists");
    assert!(details.name.starts_with("Pasted image 20"));
    assert_eq!(details.format, "png");
    let original = std::fs::read(details.original).expect("the original opens");
    assert_eq!(original, PIXELS);
}

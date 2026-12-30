use gpui::{App, ClipboardEntry, ClipboardItem, Image, ImageFormat};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

const TEXT: &str = "public.utf8-plain-text";
const IMAGES: [(ImageFormat, &str); 7] = [
    (ImageFormat::Png, "public.png"),
    (ImageFormat::Jpeg, "public.jpeg"),
    (ImageFormat::Webp, "org.webmproject.webp"),
    (ImageFormat::Gif, "com.compuserve.gif"),
    (ImageFormat::Svg, "public.svg-image"),
    (ImageFormat::Bmp, "com.microsoft.bmp"),
    (ImageFormat::Tiff, "public.tiff"),
];

pub fn read_clipboard(cx: &App) -> Option<ClipboardItem> {
    let copied = cx.read_from_clipboard()?;
    Some(with_image(copied, &NSPasteboard::generalPasteboard()))
}

fn with_image(mut copied: ClipboardItem, pasteboard: &NSPasteboard) -> ClipboardItem {
    if let [ClipboardEntry::String(text)] = copied.entries.as_slice()
        && let Some(image) = image_beside(text.text(), pasteboard)
    {
        copied.entries.insert(0, ClipboardEntry::Image(image));
    }
    copied
}

fn image_beside(text: &str, pasteboard: &NSPasteboard) -> Option<Image> {
    let types = pasteboard.types()?;
    let (format, name) = IMAGES
        .into_iter()
        .find(|(_, name)| types.containsObject(&NSString::from_str(name)))?;
    let is_same_copy = String::from_utf8_lossy(&bytes(pasteboard, TEXT)?) == text;
    if is_same_copy {
        Some(Image::from_bytes(format, bytes(pasteboard, name)?))
    } else {
        None
    }
}

fn bytes(pasteboard: &NSPasteboard, name: &str) -> Option<Vec<u8>> {
    let data = pasteboard.dataForType(&NSString::from_str(name))?;
    Some(data.to_vec())
}

#[cfg(test)]
mod tests {
    use std::ops::Deref;
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use gpui::ExternalPaths;
    use objc2::rc::Retained;
    use objc2_foundation::NSData;

    use super::*;

    const ADDRESS: &str = "https://example.com/jay.png";
    const PIXELS: &[u8] = b"the bytes of an image";

    static ONE_THREAD_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct PrivatePasteboard {
        pasteboard: Retained<NSPasteboard>,
        _turn: MutexGuard<'static, ()>,
    }

    impl Deref for PrivatePasteboard {
        type Target = NSPasteboard;

        fn deref(&self) -> &NSPasteboard {
            &self.pasteboard
        }
    }

    fn pasteboard_with(contents: &[(&str, &[u8])]) -> PrivatePasteboard {
        let turn = ONE_THREAD_AT_A_TIME
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        pasteboard.clearContents();
        for (name, bytes) in contents {
            let data = NSData::with_bytes(bytes);
            assert!(pasteboard.setData_forType(Some(&data), &NSString::from_str(name)));
        }
        PrivatePasteboard {
            pasteboard,
            _turn: turn,
        }
    }

    fn text() -> ClipboardItem {
        ClipboardItem::new_string(ADDRESS.into())
    }

    fn image(format: ImageFormat) -> ClipboardEntry {
        ClipboardEntry::Image(Image::from_bytes(format, PIXELS.to_vec()))
    }

    #[test]
    fn an_image_copied_with_its_address_arrives_before_the_text() {
        for (format, name) in IMAGES {
            let pasteboard = pasteboard_with(&[(TEXT, ADDRESS.as_bytes()), (name, PIXELS)]);
            let copied = with_image(text(), &pasteboard);
            let expected = [image(format), text().entries.remove(0)];
            assert_eq!(copied.entries, expected, "{name}");
        }
    }

    #[test]
    fn of_two_formats_the_one_that_opens_anywhere_wins() {
        let pasteboard = pasteboard_with(&[
            ("public.tiff", b"another"),
            (TEXT, ADDRESS.as_bytes()),
            ("public.png", PIXELS),
        ]);
        let copied = with_image(text(), &pasteboard);
        assert_eq!(copied.entries[0], image(ImageFormat::Png));
    }

    #[test]
    fn text_alone_stays_as_it_was() {
        let pasteboard = pasteboard_with(&[(TEXT, ADDRESS.as_bytes())]);
        assert_eq!(with_image(text(), &pasteboard), text());
    }

    #[test]
    fn an_image_of_another_copy_stays_out() {
        let pasteboard = pasteboard_with(&[(TEXT, b"something else"), ("public.png", PIXELS)]);
        assert_eq!(with_image(text(), &pasteboard), text());
    }

    #[test]
    fn copied_files_do_not_turn_into_their_icon() {
        let pasteboard = pasteboard_with(&[(TEXT, ADDRESS.as_bytes()), ("public.tiff", PIXELS)]);
        let mut files = text();
        let paths = ExternalPaths(["/tmp/jay.png".into()].into_iter().collect());
        files
            .entries
            .insert(0, ClipboardEntry::ExternalPaths(paths));
        assert_eq!(with_image(files.clone(), &pasteboard), files);
    }
}

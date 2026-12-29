use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::metadata::Orientation;
use image::{DynamicImage, Rgb, RgbImage};
use rookery_preview::{Drawing, Failure, open};
use tempfile::TempDir;

const LARGE: (u32, u32) = (4800, 3200);
const RED: [u8; 3] = [200, 30, 40];
const BLUE: [u8; 3] = [30, 60, 190];
const TOLERANCE: u8 = 12;

const BYTE: u16 = 1;
const TEXT: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const SIGNED_FRACTION: u16 = 10;
const ORIENTATION: u16 = 274;
const WHERE_PIXELS_START: u16 = 273;

struct Field {
    tag: u16,
    kind: u16,
    count: u32,
    value: Vec<u8>,
}

fn field(tag: u16, kind: u16, values: &[u32]) -> Field {
    let value = values
        .iter()
        .flat_map(|value| match kind {
            BYTE | TEXT => value.to_le_bytes()[..1].to_vec(),
            SHORT => value.to_le_bytes()[..2].to_vec(),
            _ => value.to_le_bytes().to_vec(),
        })
        .collect();
    let numbers_in_one = if kind == SIGNED_FRACTION { 2 } else { 1 };
    Field {
        tag,
        kind,
        count: small(values.len() / numbers_in_one),
        value,
    }
}

fn small(length: usize) -> u32 {
    u32::try_from(length).expect("the test photo is small")
}

fn tiff(mut fields: Vec<Field>, pixels: &[u8]) -> Vec<u8> {
    const HEADER: usize = 8;
    const ENTRY: usize = 12;
    fields.push(field(WHERE_PIXELS_START, LONG, &[0]));
    fields.sort_by_key(|field| field.tag);
    let values_start = HEADER + 2 + ENTRY * fields.len() + 4;
    let long_values: usize = fields
        .iter()
        .map(|field| field.value.len())
        .filter(|length| *length > 4)
        .sum();
    let pixels_start = small(values_start + long_values);
    let (mut entries, mut values) = (Vec::new(), Vec::new());
    for mut field in fields {
        if field.tag == WHERE_PIXELS_START {
            field.value = pixels_start.to_le_bytes().to_vec();
        }
        entries.extend(field.tag.to_le_bytes());
        entries.extend(field.kind.to_le_bytes());
        entries.extend(field.count.to_le_bytes());
        if field.value.len() > 4 {
            entries.extend(small(values_start + values.len()).to_le_bytes());
            values.extend(field.value);
        } else {
            field.value.resize(4, 0);
            entries.extend(field.value);
        }
    }
    let count = u16::try_from(entries.len() / ENTRY).expect("there are few fields");
    [
        b"II*\0\x08\0\0\0".as_slice(),
        &count.to_le_bytes(),
        &entries,
        &[0; 4],
        &values,
        pixels,
    ]
    .concat()
}

fn color_photo(image: &RgbImage, orientation: u8) -> Vec<u8> {
    let (width, height) = image.dimensions();
    let fields = vec![
        field(256, LONG, &[width]),
        field(257, LONG, &[height]),
        field(258, SHORT, &[8, 8, 8]),
        field(259, SHORT, &[1]),
        field(262, SHORT, &[2]),
        field(ORIENTATION, SHORT, &[orientation.into()]),
        field(277, SHORT, &[3]),
        field(278, LONG, &[height]),
        field(279, LONG, &[small(image.len())]),
    ];
    tiff(fields, image)
}

fn raw_photo((width, height): (u32, u32), orientation: u32) -> Vec<u8> {
    const COLOR_FILTER: u32 = 32803;
    let identity = [1, 1, 0, 1, 0, 1, 0, 1, 1, 1, 0, 1, 0, 1, 0, 1, 1, 1];
    let name: Vec<u32> = b"Test\0".iter().map(|letter| (*letter).into()).collect();
    let fields = vec![
        field(254, LONG, &[0]),
        field(256, LONG, &[width]),
        field(257, LONG, &[height]),
        field(258, SHORT, &[16]),
        field(259, SHORT, &[1]),
        field(262, SHORT, &[COLOR_FILTER]),
        field(271, TEXT, &name),
        field(272, TEXT, &name),
        field(ORIENTATION, SHORT, &[orientation]),
        field(277, SHORT, &[1]),
        field(278, LONG, &[height]),
        field(279, LONG, &[width * height * 2]),
        field(33421, SHORT, &[2, 2]),
        field(33422, BYTE, &[0, 1, 1, 2]),
        field(50706, BYTE, &[1, 4, 0, 0]),
        field(50708, TEXT, &name),
        field(50721, SIGNED_FRACTION, &identity),
        field(50778, SHORT, &[21]),
    ];
    let pixels = 30_000_u16
        .to_le_bytes()
        .repeat(usize::try_from(width * height).expect("the test photo is small"));
    tiff(fields, &pixels)
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("the temporary folder opens")
}

fn save(folder: &Path, name: &str, data: &[u8]) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, data).expect("the test file is written");
    path
}

fn convert(source: &Path, extension: &str) -> PathBuf {
    let target = source.with_extension(extension);
    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", extension])
        .arg(source)
        .arg("--out")
        .arg(&target)
        .output()
        .expect("macOS includes sips");
    assert!(output.status.success(), "{output:?}");
    target
}

fn half_red_half_blue((width, height): (u32, u32)) -> RgbImage {
    RgbImage::from_fn(width, height, |x, _| {
        Rgb(if x < width / 2 { RED } else { BLUE })
    })
}

fn is_close(color: [u8; 4], expected: [u8; 3]) -> bool {
    let [color @ .., _] = color;
    color
        .iter()
        .zip(expected)
        .all(|(channel, wanted)| channel.abs_diff(wanted) <= TOLERANCE)
}

fn sizes(drawing: &Drawing) -> [(u32, u32); 2] {
    [
        (drawing.width, drawing.height),
        (drawing.image.width(), drawing.image.height()),
    ]
}

#[test]
fn a_photo_larger_than_4096_opens_with_all_its_pixels() {
    let folder = folder();
    let png = folder.path().join("photo.png");
    half_red_half_blue(LARGE).save(&png).unwrap();
    for extension in ["heic", "tiff", "psd", "avif", "bmp"] {
        let drawing = open(&convert(&png, extension), u32::MAX).unwrap();
        assert_eq!(sizes(&drawing), [LARGE, LARGE], "{extension}");
        let pixels = drawing.image.to_rgba8();
        let (left, right) = (
            pixels.get_pixel(100, 1600).0,
            pixels.get_pixel(4700, 1600).0,
        );
        assert!(is_close(left, RED), "{extension}: {left:?}");
        assert!(is_close(right, BLUE), "{extension}: {right:?}");
    }
}

#[test]
fn a_raw_photo_opens_with_all_its_pixels_and_upright() {
    let folder = folder();
    let (width, height) = LARGE;
    for (orientation, upright) in [(1, LARGE), (6, (height, width))] {
        let path = save(folder.path(), "photo.dng", &raw_photo(LARGE, orientation));
        let drawing = open(&path, u32::MAX).unwrap();
        assert_eq!(sizes(&drawing), [upright, upright], "{orientation}");
    }
}

#[test]
fn a_photo_still_comes_out_with_the_side_asked_for() {
    let folder = folder();
    let png = folder.path().join("photo.png");
    half_red_half_blue(LARGE).save(&png).unwrap();
    let photo = convert(&png, "heic");
    for side in [256, 2048, 3000, 4096] {
        let drawing = open(&photo, side).unwrap();
        assert_eq!((drawing.width, drawing.height), LARGE, "{side}");
        assert_eq!(drawing.image.width(), side);
    }
}

#[test]
fn a_whole_photo_comes_upright_in_the_eight_orientations() {
    let folder = folder();
    let stored = RgbImage::from_fn(60, 40, |x, y| {
        Rgb([(x * 4) as u8, (y * 6) as u8, if x > y { 200 } else { 0 }])
    });
    for code in 1..=8 {
        let path = save(folder.path(), "photo.tiff", &color_photo(&stored, code));
        let drawing = open(&path, u32::MAX).unwrap();
        let mut upright = DynamicImage::from(stored.clone());
        upright.apply_orientation(Orientation::from_exif(code).unwrap());
        assert_eq!(sizes(&drawing)[1], (upright.width(), upright.height()));
        assert!(
            drawing.image.to_rgb8() == upright.to_rgb8(),
            "orientation {code}"
        );
    }
}

#[test]
fn a_broken_whole_photo_does_not_crash() {
    let folder = folder();
    let png = folder.path().join("photo.png");
    half_red_half_blue((600, 400)).save(&png).unwrap();
    let whole = fs::read(convert(&png, "heic")).unwrap();
    for end in (0..whole.len()).step_by(whole.len() / 40) {
        let _cut_photo_may_open_in_part =
            open(&save(folder.path(), "cut.heic", &whole[..end]), u32::MAX);
        let mut damaged = whole.clone();
        damaged[end] ^= 0xff;
        let _damaged_photo_may_open =
            open(&save(folder.path(), "damaged.heic", &damaged), u32::MAX);
    }
    for (name, data) in [("text.heic", b"not a photo".as_slice()), ("empty.dng", b"")] {
        let path = save(folder.path(), name, data);
        assert_eq!(open(&path, u32::MAX).err(), Some(Failure::NoPreview));
    }
}

#[test]
fn a_photo_that_does_not_fit_in_memory_is_refused() {
    let folder = folder();
    let mut photo = color_photo(&RgbImage::new(4, 4), 1);
    let claimed = 60_000_u32.to_le_bytes();
    for entry in [10, 22] {
        photo[entry + 8..entry + 12].copy_from_slice(&claimed);
    }
    let path = save(folder.path(), "huge.tiff", &photo);
    assert_eq!(open(&path, u32::MAX).err(), Some(Failure::NoPreview));
}

#[test]
fn a_document_asked_for_too_large_comes_out_smaller_and_not_empty() {
    let folder = folder();
    let page = b"%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 300]/Contents 4 0 R>>endobj
4 0 obj<</Length 28>>stream
1 0 0 rg 20 20 260 260 re f
endstream endobj
trailer<</Root 1 0 R/Size 5>>
%%EOF";
    let path = save(folder.path(), "page.pdf", page);
    let document = open(&path, u32::MAX).unwrap();
    assert_eq!(document.image.width().max(document.image.height()), 4096);
}

#[test]
fn a_drawing_asked_for_too_large_comes_out_smaller_and_not_empty() {
    let folder = folder();
    let square = br#"<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30"><rect width="30" height="30" fill="red"/></svg>"#;
    let path = save(folder.path(), "square.svg", square);
    for asked in [2048, 3500, u32::MAX] {
        let drawing = open(&path, asked).unwrap();
        let side = drawing.image.width();
        assert!([1024, 2048].contains(&side), "{side}");
    }
}

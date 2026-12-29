use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{
    DynamicImage, GrayImage, ImageBuffer, ImageDecoder, ImageEncoder, ImageReader, Luma, Rgb,
    RgbImage, Rgba, RgbaImage,
};
use rookery_preview::open;
use tempfile::TempDir;

const SIDE: u32 = 256;
const BAND: u32 = 64;
const PURE: [Pair; 4] = [
    Pair {
        in_p3: [234, 51, 35],
        in_srgb: [255, 0, 0],
    },
    Pair {
        in_p3: [117, 251, 76],
        in_srgb: [0, 255, 0],
    },
    Pair {
        in_p3: [0, 0, 245],
        in_srgb: [0, 0, 255],
    },
    Pair {
        in_p3: [128, 128, 128],
        in_srgb: [128, 128, 128],
    },
];
const PHOTOGRAPHIC: [Pair; 4] = [
    Pair {
        in_p3: [210, 160, 130],
        in_srgb: [219, 157, 125],
    },
    Pair {
        in_p3: [100, 150, 220],
        in_srgb: [83, 152, 226],
    },
    Pair {
        in_p3: [70, 110, 50],
        in_srgb: [56, 111, 41],
    },
    Pair {
        in_p3: [128, 128, 128],
        in_srgb: [128, 128, 128],
    },
];
const MACOS_PROFILES: &str = "/System/Library/ColorSync/Profiles";

struct Pair {
    in_p3: [u8; 3],
    in_srgb: [u8; 3],
}

fn folder() -> TempDir {
    tempfile::tempdir().expect("the temporary folder opens")
}

fn profile(name: &str) -> Vec<u8> {
    fs::read(Path::new(MACOS_PROFILES).join(name)).expect("macOS includes the common profiles")
}

fn display_p3() -> Vec<u8> {
    profile("Display P3.icc")
}

fn encode<'a, C: ImageEncoder>(
    image: &DynamicImage,
    profile: Option<&[u8]>,
    encoder: impl FnOnce(Cursor<&'a mut Vec<u8>>) -> C,
    data: &'a mut Vec<u8>,
) {
    let mut encoder = encoder(Cursor::new(data));
    if let Some(profile) = profile {
        encoder
            .set_icc_profile(profile.to_vec())
            .expect("the format accepts a profile");
    }
    image
        .write_with_encoder(encoder)
        .expect("the test image is written");
}

fn save(
    folder: &Path,
    name: &str,
    image: impl Into<DynamicImage>,
    profile: Option<&[u8]>,
) -> PathBuf {
    let (path, image) = (folder.join(name), image.into());
    let mut data = Vec::new();
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("jpg") => encode(
            &image,
            profile,
            |output| JpegEncoder::new_with_quality(output, 100),
            &mut data,
        ),
        Some("webp") => encode(&image, profile, WebPEncoder::new_lossless, &mut data),
        _ => encode(&image, profile, PngEncoder::new, &mut data),
    }
    fs::write(&path, data).expect("the test file is written");
    path
}

fn convert_with_macos(source: &Path, extension: &str) -> PathBuf {
    let target = source.with_extension(extension);
    let output = Command::new("/usr/bin/sips")
        .args(["-s", "format", extension, "-s", "formatOptions", "100"])
        .arg(source)
        .arg("--out")
        .arg(&target)
        .output()
        .expect("macOS includes sips");
    assert!(output.status.success(), "{output:?}");
    target
}

fn center_color(path: &Path) -> [u8; 4] {
    let image = open(path, SIDE).expect("the image opens").image;
    image
        .to_rgba8()
        .get_pixel(image.width() / 2, image.height() / 2)
        .0
}

fn is_close(color: [u8; 3], expected: [u8; 3], tolerance: u8) -> bool {
    color
        .iter()
        .zip(expected)
        .all(|(channel, wanted)| channel.abs_diff(wanted) <= tolerance)
}

fn assert_color(path: &Path, expected: [u8; 3], tolerance: u8) {
    let [color @ .., opacity] = center_color(path);
    assert!(
        is_close(color, expected, tolerance) && opacity == u8::MAX,
        "{}: got {color:?}, expected {expected:?}",
        path.display()
    );
}

fn all_colors() -> RgbImage {
    RgbImage::from_fn(64, 64, |x, y| {
        Rgb([x * 4, y * 4, (x + y) * 2].map(|channel| channel as u8))
    })
}

#[test]
fn display_p3_photo_shows_the_right_color_in_srgb() {
    let folder = folder();
    let profile = display_p3();
    for Pair { in_p3, in_srgb } in PURE.into_iter().chain(PHOTOGRAPHIC) {
        let photo = RgbImage::from_pixel(320, 240, Rgb(in_p3));
        for name in ["photo.jpg", "photo.png", "photo.webp"] {
            let path = save(folder.path(), name, photo.clone(), Some(&profile));
            assert_color(&path, in_srgb, 3);
        }
    }
}

#[test]
fn photo_drawn_by_macos_does_not_darken_for_having_a_vivid_color() {
    let folder = folder();
    let pairs: Vec<Pair> = PURE.into_iter().chain(PHOTOGRAPHIC).collect();
    let width = BAND * u32::try_from(pairs.len()).expect("there are few colors");
    let bands = RgbImage::from_fn(width, BAND, |x, _| Rgb(pairs[(x / BAND) as usize].in_p3));
    let png = save(folder.path(), "bands.png", bands, Some(&display_p3()));
    let cases = ["heic", "tiff"].map(|extension| [(extension, 1024), (extension, u32::MAX)]);
    for (extension, side) in cases.into_iter().flatten() {
        let drawing = open(&convert_with_macos(&png, extension), side).expect("the image opens");
        let image = drawing.image.into_rgb8();
        assert_eq!(image.dimensions(), (width, BAND));
        for (middle, pair) in (BAND / 2..).step_by(BAND as usize).zip(&pairs) {
            let Rgb(got) = *image.get_pixel(middle, BAND / 2);
            assert!(
                is_close(got, pair.in_srgb, 3),
                "{extension}, {side}: got {got:?}, expected {:?}",
                pair.in_srgb
            );
        }
    }
}

#[test]
fn transparency_and_16_bits_survive_the_conversion() {
    let folder = folder();
    let profile = display_p3();
    let red = Rgba([234, 51, 35, 90]);
    let path = save(
        folder.path(),
        "glass.png",
        RgbaImage::from_pixel(8, 8, red),
        Some(&profile),
    );
    let [channel, .., opacity] = center_color(&path);
    assert!(channel >= 252 && opacity == 90, "{channel} {opacity}");

    let background: ImageBuffer<Rgb<u16>, Vec<u16>> =
        ImageBuffer::from_pixel(8, 8, Rgb([234, 51, 35].map(|channel| channel * 257)));
    let path = save(folder.path(), "background.png", background, Some(&profile));
    assert_color(&path, [255, 0, 0], 3);
    let drawing = open(&path, SIDE).expect("the image opens");
    assert_eq!(drawing.image.color(), image::ColorType::Rgb16);
}

#[test]
fn gray_photo_follows_the_gray_profile() {
    let folder = folder();
    let gray = profile("Generic Gray Profile.icc");
    let photo = GrayImage::from_pixel(8, 8, Luma([128]));
    let path = save(folder.path(), "gray.png", photo, Some(&gray));
    assert_color(&path, [146, 146, 146], 2);
}

#[test]
fn srgb_or_profileless_image_comes_out_identical_pixel_by_pixel() {
    let folder = folder();
    for profile in [None, Some(profile("sRGB Profile.icc"))] {
        let path = save(folder.path(), "photo.png", all_colors(), profile.as_deref());
        let drawing = open(&path, SIDE).expect("the image opens");
        assert_eq!(drawing.image.into_rgb8(), all_colors());
    }
}

#[test]
fn profile_that_does_not_fit_the_image_is_ignored() {
    let folder = folder();
    let text = b"this describes no color at all".to_vec();
    for profile in [
        profile("Generic CMYK Profile.icc"),
        profile("Generic Gray Profile.icc"),
        profile("Generic Lab Profile.icc"),
        text,
        Vec::new(),
    ] {
        for name in ["photo.png", "photo.webp"] {
            let path = save(folder.path(), name, all_colors(), Some(&profile));
            let drawing = open(&path, SIDE).expect("the image opens");
            assert_eq!(drawing.image.into_rgb8(), all_colors(), "{name}");
        }
    }
}

#[test]
fn broken_profile_does_not_stop_the_image_from_opening() {
    let folder = folder();
    let photo = RgbImage::from_pixel(4, 4, Rgb([234, 51, 35]));
    let temporary = folder.path().join("from-macos.png");
    let heic = convert_with_macos(
        &save(
            folder.path(),
            "photo.png",
            photo.clone(),
            Some(&display_p3()),
        ),
        "heic",
    );
    rookery_macos::draw(&heic, &temporary, SIDE, std::time::Duration::from_secs(20))
        .expect("macOS draws the photo");
    let from_macos = ImageReader::open(&temporary)
        .expect("the macOS file exists")
        .into_decoder()
        .and_then(|mut reader| reader.icc_profile())
        .expect("the macOS file opens")
        .expect("macOS reports the profile of a Display P3 photo");
    for whole in [display_p3(), from_macos] {
        let step = whole.len().div_ceil(50);
        for offset in (0..whole.len()).step_by(step) {
            let mut altered = whole.clone();
            altered[offset] ^= 0xFF;
            for profile in [&altered, &whole[..offset].to_vec()] {
                let path = save(folder.path(), "damaged.png", photo.clone(), Some(profile));
                assert!(open(&path, SIDE).is_ok(), "byte {offset}");
            }
        }
    }
}

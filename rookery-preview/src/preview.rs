use std::fmt;
use std::iter;
use std::path::Path;
use std::time::Duration;

use image::imageops;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits, RgbaImage};
use rookery_macos::Bitmap;

use crate::{color, dimensions, gltf};

const DECODE_MEMORY_LIMIT: u64 = 512 * 1024 * 1024;
const LARGEST_SYSTEM_PREVIEW: u32 = 2048;
const LARGEST_DRAWING: u32 = 4096;
const SMALLER_DRAWINGS: [u32; 2] = [2048, 1024];
const TIMEOUT: Duration = Duration::from_secs(20);
const DECODED_HERE: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];
const RENDERED_HERE: [&str; 2] = ["glb", "gltf"];
const SYSTEM_PHOTOS: [&str; 14] = [
    "avif", "heic", "heif", "tif", "tiff", "bmp", "psd", "jxl", "raw", "dng", "cr2", "cr3", "nef",
    "arw",
];
const SYSTEM_DRAWINGS: [&str; 3] = ["svg", "ico", "icns"];
const SYSTEM_VIDEOS: [&str; 3] = ["mp4", "mov", "m4v"];
const SYSTEM_OTHERS: [&str; 17] = [
    "pdf", "ttf", "otf", "ttc", "obj", "stl", "usdz", "usd", "usdc", "ply", "docx", "xlsx", "pptx",
    "pages", "numbers", "key", "rtf",
];
const NEARLY_TRANSPARENT: u8 = 8;
const ACCEPTED_DIFFERENCE: f64 = 0.03;

#[derive(Debug)]
pub struct Drawing {
    pub image: DynamicImage,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    NoPreview,
    Damaged(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPreview => write!(f, "this type of file has no preview"),
            Self::Damaged(cause) => write!(f, "the file could not be read: {cause}"),
        }
    }
}

impl std::error::Error for Failure {}

pub fn open(path: &Path, side: u32) -> Result<Drawing, Failure> {
    rookery_report::catch_panic(|| open_by_extension(path, side))
        .unwrap_or_else(|| Err(Failure::Damaged("the image reader failed".to_owned())))
}

fn open_by_extension(path: &Path, side: u32) -> Result<Drawing, Failure> {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = extension.as_str();
    if RENDERED_HERE.contains(&extension) {
        return gltf::read(path)
            .and_then(|mesh| mesh.draw(side.min(LARGEST_DRAWING)))
            .map(|image| Drawing::from_image(image.into()))
            .ok_or(Failure::NoPreview);
    }
    if SYSTEM_PHOTOS.contains(&extension) && side > LARGEST_SYSTEM_PREVIEW {
        return whole_photo(path, side);
    }
    if SYSTEM_PHOTOS.contains(&extension) || SYSTEM_DRAWINGS.contains(&extension) {
        return from_system(path, side)
            .map(|drawing| drawing.with_dimensions(dimensions::of_image(path)));
    }
    if SYSTEM_VIDEOS.contains(&extension) {
        return from_system(path, side)
            .map(|drawing| drawing.with_dimensions(dimensions::of_video(path)));
    }
    if SYSTEM_OTHERS.contains(&extension) {
        return from_system(path, side).map(Drawing::without_margin);
    }
    match decode_here(path) {
        Ok(image) => Ok(Drawing::from_image(image)),
        Err(ImageError::Limits(_)) => Err(Failure::NoPreview),
        Err(cause) if DECODED_HERE.contains(&extension) => Err(Failure::Damaged(cause.to_string())),
        Err(_) => Err(Failure::NoPreview),
    }
}

fn decode_here(path: &Path) -> Result<DynamicImage, ImageError> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(DECODE_MEMORY_LIMIT);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let rotation = decoder.orientation()?;
    let profile = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder)?;
    if let Some(profile) = profile {
        color::convert_to_srgb(&mut image, &profile);
    }
    image.apply_orientation(rotation);
    Ok(image)
}

fn from_system(path: &Path, side: u32) -> Result<Drawing, Failure> {
    let side = side.min(LARGEST_DRAWING);
    let smaller = SMALLER_DRAWINGS.into_iter().filter(|next| *next < side);
    for side in iter::once(side).chain(smaller) {
        match rookery_macos::paint(path, side, TIMEOUT) {
            Ok(bitmap) => return into_image(bitmap).map(Drawing::from_image),
            Err(rookery_macos::Failure::NoPreview(_)) => {}
            Err(_) => break,
        }
    }
    Err(Failure::NoPreview)
}

fn whole_photo(path: &Path, side: u32) -> Result<Drawing, Failure> {
    let photo = rookery_macos::open_photo(path, side, DECODE_MEMORY_LIMIT)
        .map_err(|_| Failure::NoPreview)?;
    Ok(Drawing {
        width: photo.width,
        height: photo.height,
        image: into_image(photo.bitmap)?,
    })
}

fn into_image(bitmap: Bitmap) -> Result<DynamicImage, Failure> {
    RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.rgba)
        .map(DynamicImage::from)
        .ok_or(Failure::NoPreview)
}

impl Drawing {
    fn from_image(image: DynamicImage) -> Self {
        Self {
            width: image.width(),
            height: image.height(),
            image,
        }
    }

    fn with_dimensions(self, dimensions: Option<(u32, u32)>) -> Self {
        let (shown_width, shown_height) = (self.image.width(), self.image.height());
        let matches_shape = |(width, height): &(u32, u32)| {
            let one = f64::from(*width) * f64::from(shown_height);
            let other = f64::from(*height) * f64::from(shown_width);
            (one - other).abs() <= one.max(other) * ACCEPTED_DIFFERENCE
        };
        let matching = dimensions.and_then(|(width, height)| {
            [(width, height), (height, width)]
                .into_iter()
                .find(matches_shape)
        });
        match matching {
            Some((width, height)) => Self {
                width,
                height,
                ..self
            },
            None => self,
        }
    }

    fn without_margin(self) -> Self {
        if !self.image.color().has_alpha() {
            return self;
        }
        let image = self.image.to_rgba8();
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, pixel) in image.enumerate_pixels() {
            if pixel.0[3] > NEARLY_TRANSPARENT {
                (x0, y0) = (x0.min(x), y0.min(y));
                (x1, y1) = (x1.max(x), y1.max(y));
            }
        }
        if x0 > x1 {
            return self;
        }
        let clip = imageops::crop_imm(&image, x0, y0, x1 - x0 + 1, y1 - y0 + 1);
        Self::from_image(clip.to_image().into())
    }
}

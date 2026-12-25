use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageError};
use rookery_preview::Drawing;

use crate::colors::{self, Tone};
use crate::signature::Signature;
use crate::{Condition, Error, FileKind, Fingerprint, original};

pub const THUMBNAIL_SIZE: u32 = 256;
const RENDER_SIZE: u32 = 1024;
const QUALITY: u8 = 82;

#[derive(Debug)]
pub struct PreparedFile {
    pub(crate) fingerprint: Fingerprint,
    pub(crate) extension: String,
    pub(crate) bytes: u64,
    pub(crate) name: String,
    pub(crate) preview: Preview,
    pub(crate) in_library: bool,
}

#[derive(Debug)]
pub(crate) enum Preview {
    Ready(Box<Thumbnail>),
    NoneYet,
    Damaged,
}

#[derive(Debug)]
pub(crate) struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub color: u32,
    pub tones: Vec<Tone>,
    pub data: Vec<u8>,
    pub signature: Signature,
}

impl PreparedFile {
    pub const fn has_thumbnail(&self) -> bool {
        matches!(self.preview, Preview::Ready(_))
    }

    pub(crate) fn kind(&self) -> FileKind {
        match FileKind::from_extension(&self.extension) {
            FileKind::Other if self.has_thumbnail() => FileKind::Image,
            kind => kind,
        }
    }
}

impl Preview {
    pub const fn condition(&self) -> Condition {
        match self {
            Self::Ready(_) => Condition::Intact,
            Self::NoneYet => Condition::NoPreview,
            Self::Damaged => Condition::Damaged,
        }
    }

    pub const fn thumbnail(&self) -> Option<&Thumbnail> {
        match self {
            Self::Ready(thumbnail) => Some(thumbnail),
            Self::NoneYet | Self::Damaged => None,
        }
    }
}

pub(crate) fn prepare(folder: &Path, source: &Path) -> Result<PreparedFile, Error> {
    let backup = original::copy(folder, source)?;
    Ok(PreparedFile {
        preview: preview(&backup.path),
        fingerprint: backup.fingerprint,
        extension: backup.extension,
        bytes: backup.bytes,
        name: name(source),
        in_library: true,
    })
}

pub(crate) fn prepare_without_writing(source: &Path) -> Result<PreparedFile, Error> {
    let (fingerprint, bytes) = original::compute(source)?;
    Ok(PreparedFile {
        preview: preview(source),
        fingerprint,
        extension: original::extension(source),
        bytes,
        name: name(source),
        in_library: false,
    })
}

pub(crate) fn preview(path: &Path) -> Preview {
    let drawing = match rookery_preview::open(path, RENDER_SIZE) {
        Ok(drawing) => drawing,
        Err(rookery_preview::Failure::NoPreview) => return Preview::NoneYet,
        Err(rookery_preview::Failure::Damaged(_)) => return Preview::Damaged,
    };
    thumbnail(&drawing).map_or(Preview::Damaged, |ready| Preview::Ready(Box::new(ready)))
}

fn name(source: &Path) -> String {
    source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn thumbnail(drawing: &Drawing) -> Result<Thumbnail, ImageError> {
    let image = &drawing.image;
    let largest = image.width().max(image.height());
    let downscaled = if largest > THUMBNAIL_SIZE {
        &image.resize(THUMBNAIL_SIZE, THUMBNAIL_SIZE, FilterType::Triangle)
    } else {
        image
    };
    Ok(Thumbnail {
        width: drawing.width,
        height: drawing.height,
        color: average_color(downscaled),
        tones: colors::dominant_colors(downscaled),
        data: compress(downscaled)?,
        signature: Signature::from_image(downscaled),
    })
}

fn compress(image: &DynamicImage) -> Result<Vec<u8>, ImageError> {
    let mut data = Cursor::new(Vec::new());
    if image.color().has_alpha() {
        image
            .to_rgba8()
            .write_with_encoder(PngEncoder::new(&mut data))?;
    } else {
        image
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut data, QUALITY))?;
    }
    Ok(data.into_inner())
}

fn average_color(image: &DynamicImage) -> u32 {
    let image = image.to_rgba8();
    let (mut sum, mut total) = ([0_u64; 3], 0);
    for point in image.pixels() {
        let [red, green, blue, opacity] = point.0.map(u64::from);
        for (channel, value) in sum.iter_mut().zip([red, green, blue]) {
            *channel += value * opacity;
        }
        total += opacity;
    }
    pack_color(sum.map(|channel| (channel / total.max(1)) as u8))
}

pub(crate) const fn pack_color([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

pub(crate) const fn split_color(color: u32) -> [u8; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue]
}

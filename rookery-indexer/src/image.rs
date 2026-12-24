use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage};

use crate::Failure;

pub(crate) const PATCH_SIDE: u32 = 16;
pub(crate) const PATCHES_PER_BLOCK: u32 = 3;
const BLOCK_SIDE: u32 = PATCH_SIDE * PATCHES_PER_BLOCK;
const MAX_BLOCKS: u32 = 280;
const RENDER_SIZE: u32 = 1024;

pub struct DecodedImage {
    width: u32,
    height: u32,
    colors: Vec<u8>,
}

impl DecodedImage {
    pub fn open(path: &Path) -> Result<Self, Failure> {
        let rendering = rookery_preview::open(path, RENDER_SIZE)
            .map_err(|failure| Failure::Unreadable(failure.to_string()))?;
        let (width, height) = fitted_size(rendering.image.width(), rendering.image.height());
        let colors = flatten_onto_white(&rendering.image);
        let colors = image::imageops::resize(&colors, width, height, FilterType::CatmullRom);
        Ok(Self {
            width,
            height,
            colors: colors.into_raw(),
        })
    }

    pub(crate) const fn patch_grid(&self) -> (u32, u32) {
        (self.width / PATCH_SIDE, self.height / PATCH_SIDE)
    }

    pub fn colors(&self) -> &[u8] {
        &self.colors
    }
}

fn flatten_onto_white(image: &DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.to_rgb8();
    }
    let image = image.to_rgba8();
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [red, green, blue, opacity] = image.get_pixel(x, y).0.map(u32::from);
        let white = u32::from(u8::MAX);
        Rgb([red, green, blue]
            .map(|channel| ((channel * opacity + white * (white - opacity)) / white) as u8))
    })
}

fn fitted_size(width: u32, height: u32) -> (u32, u32) {
    let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let area = f64::from(MAX_BLOCKS * BLOCK_SIDE * BLOCK_SIDE);
    let factor = (area / (w * h)).sqrt() / f64::from(BLOCK_SIDE);
    let fitting = |side: f64| (side * factor).floor() as u32;
    let (columns, rows) = match (fitting(w), fitting(h)) {
        (0, _) => (1, ((h / w) as u32).min(MAX_BLOCKS)),
        (_, 0) => (((w / h) as u32).min(MAX_BLOCKS), 1),
        whole => whole,
    };
    (columns * BLOCK_SIDE, rows * BLOCK_SIDE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ratio_is_kept_and_the_area_fits_the_limit() {
        let (width, height) = fitted_size(4000, 3000);
        assert!(width * height <= MAX_BLOCKS * BLOCK_SIDE * BLOCK_SIDE);
        assert!((f64::from(width) / f64::from(height) - 4.0 / 3.0).abs() < 0.1);
    }

    #[test]
    fn a_very_thin_image_still_has_whole_blocks() {
        for (width, height) in [(1, 1), (10_000, 1), (1, 10_000), (1, 279), (65_535, 20)] {
            let (w, h) = fitted_size(width, height);
            assert!(w > 0 && h > 0, "{width}x{height} virou {w}x{h}");
            assert_eq!((w % BLOCK_SIDE, h % BLOCK_SIDE), (0, 0));
            assert!(w * h <= MAX_BLOCKS * BLOCK_SIDE * BLOCK_SIDE);
        }
    }

    #[test]
    fn a_file_that_is_not_an_image_is_unreadable() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("quebrada.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n quebrada").unwrap();
        assert!(matches!(
            DecodedImage::open(&path),
            Err(Failure::Unreadable(_))
        ));
        assert!(matches!(
            DecodedImage::open(&folder.path().join("nenhuma.png")),
            Err(Failure::Unreadable(_))
        ));
    }
}

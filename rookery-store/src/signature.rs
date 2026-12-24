use image::imageops::{self, FilterType};
use image::{DynamicImage, Rgb, RgbImage};
use rusqlite::ToSql;
use rusqlite::types::{Assign, FromSql, FromSqlResult, ValueRef};

const LIGHTNESS_SIDE: usize = 16;
const COLOR_SIDE: usize = 4;
const BLOCK_SIDE: usize = 4;
const LIGHTNESS_CELLS: usize = LIGHTNESS_SIDE * LIGHTNESS_SIDE;
const COLOR_CELLS: usize = 2 * COLOR_SIDE * COLOR_SIDE;
const SIGNATURE_LENGTH: usize = LIGHTNESS_CELLS + COLOR_CELLS;
const BLOCKS: usize = (LIGHTNESS_SIDE / BLOCK_SIDE).pow(2);
const CELLS_PER_BLOCK: i64 = (BLOCK_SIDE * BLOCK_SIDE) as i64;
const TRANSPARENT_BACKDROP: f32 = 128.0;
const NEUTRAL_COLOR: f32 = 128.0;

const MAX_PATTERN_DIFFERENCE_IN_HUNDREDTHS: i64 = 125;
const MAX_COLOR_DIFFERENCE: i64 = 4;
pub(crate) const MAX_LIGHTNESS_DIFFERENCE: u32 = 4 * LIGHTNESS_CELLS as u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signature([u8; SIGNATURE_LENGTH]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sketch {
    pub lightness: u32,
    blocks: [u16; BLOCKS],
}

impl Signature {
    pub fn from_image(image: &DynamicImage) -> Self {
        let image = over_background(image);
        let mut cells = [0; SIGNATURE_LENGTH];
        let (lightness_cells, colors) = cells.split_at_mut(LIGHTNESS_CELLS);
        for (home, point) in lightness_cells
            .iter_mut()
            .zip(downscale(&image, LIGHTNESS_SIDE).pixels())
        {
            *home = lightness(*point).round() as u8;
        }
        let (pairs, _) = colors.as_chunks_mut::<2>();
        for (pair, point) in pairs.iter_mut().zip(downscale(&image, COLOR_SIDE).pixels()) {
            let Rgb([red, _, blue]) = *point;
            *pair = [
                ink(blue, lightness(*point), 0.564),
                ink(red, lightness(*point), 0.713),
            ];
        }
        Self(cells)
    }

    pub fn sketch(&self) -> Sketch {
        let mut blocks = [0; BLOCKS];
        for (position, home) in self.0[..LIGHTNESS_CELLS].iter().enumerate() {
            let (row, column) = (position / LIGHTNESS_SIDE, position % LIGHTNESS_SIDE);
            let blocks_per_row = LIGHTNESS_SIDE / BLOCK_SIDE;
            let block = row / BLOCK_SIDE * blocks_per_row + column / BLOCK_SIDE;
            blocks[block] += u16::from(*home);
        }
        Sketch {
            lightness: blocks.iter().copied().map(u32::from).sum(),
            blocks,
        }
    }

    pub fn looks_like(&self, other: &Self) -> bool {
        let differences = |start: usize, end: usize| {
            self.0[start..end]
                .iter()
                .zip(&other.0[start..end])
                .map(|(one, other)| i64::from(*one) - i64::from(*other))
        };
        let color: i64 = differences(LIGHTNESS_CELLS, SIGNATURE_LENGTH)
            .map(|home| home * home)
            .sum();
        color <= MAX_COLOR_DIFFERENCE.pow(2) * COLOR_CELLS as i64
            && same_pattern(differences(0, LIGHTNESS_CELLS), LIGHTNESS_CELLS as i64, 1)
    }
}

impl Sketch {
    pub fn may_look_like(&self, other: &Self) -> bool {
        let differences = self
            .blocks
            .iter()
            .zip(&other.blocks)
            .map(|(one, other)| i64::from(*one) - i64::from(*other));
        self.lightness.abs_diff(other.lightness) <= MAX_LIGHTNESS_DIFFERENCE
            && same_pattern(differences, BLOCKS as i64, CELLS_PER_BLOCK)
    }
}

fn same_pattern(differences: impl Iterator<Item = i64>, count: i64, cells: i64) -> bool {
    let (sum, squares) = differences.fold((0, 0), |(sum, squares), difference| {
        (sum + difference, squares + difference * difference)
    });
    let variance = count * squares - sum * sum;
    variance * 100 * 100 <= (MAX_PATTERN_DIFFERENCE_IN_HUNDREDTHS * cells * count).pow(2)
}

fn over_background(image: &DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.to_rgb8();
    }
    let image = image.to_rgba8();
    RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let [red, green, blue, opacity] = image.get_pixel(x, y).0;
        let opacity = f32::from(opacity) / 255.0;
        Rgb([red, green, blue].map(|channel| {
            (f32::from(channel) * opacity + TRANSPARENT_BACKDROP * (1.0 - opacity)).round() as u8
        }))
    })
}

fn downscale(image: &RgbImage, side: usize) -> RgbImage {
    imageops::resize(image, side as u32, side as u32, FilterType::Triangle)
}

fn lightness(Rgb([red, green, blue]): Rgb<u8>) -> f32 {
    0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue)
}

fn ink(channel: u8, lightness: f32, weight: f32) -> u8 {
    (NEUTRAL_COLOR + weight * (f32::from(channel) - lightness)).round() as u8
}

impl ToSql for Signature {
    fn to_sql(&self, destination: Assign<'_>) -> rusqlite::Result<()> {
        destination.assign_transient_blob(self.0)
    }
}

impl FromSql for Signature {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        <[u8; SIGNATURE_LENGTH]>::column_result(value).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn sign(color: [u8; 3], paints: impl Fn(u32, u32) -> bool) -> Signature {
        let image = RgbImage::from_fn(64, 64, |x, y| {
            Rgb(if paints(x, y) { color } else { [120, 120, 120] })
        });
        Signature::from_image(&DynamicImage::ImageRgb8(image))
    }

    #[test]
    fn the_sketch_never_discards_what_is_similar() {
        for shift in 0..12 {
            for size in [3, 9, 27] {
                let one = sign([200, 180, 90], |x, y| (x + y) % size < size / 2);
                let other = sign([200, 180, 90], |x, y| (x + shift / 4 + y) % size < size / 2);
                if one.looks_like(&other) {
                    assert!(one.sketch().may_look_like(&other.sketch()));
                }
            }
        }
    }

    #[test]
    fn the_same_drawing_in_another_color_is_not_similar() {
        let stripes = |_: u32, y: u32| y % 16 < 8;
        let (red, blue) = (sign([200, 60, 60], stripes), sign([60, 83, 200], stripes));
        assert!(red.looks_like(&sign([200, 60, 60], stripes)));
        assert!(!red.looks_like(&blue));
    }

    #[test]
    fn a_black_drawing_and_a_white_drawing_on_transparency_are_different() {
        let clip = |color: u8| {
            let image = RgbaImage::from_fn(64, 64, |x, _| {
                Rgba([color, color, color, if x < 32 { 255 } else { 0 }])
            });
            Signature::from_image(&DynamicImage::ImageRgba8(image))
        };
        assert!(!clip(0).looks_like(&clip(255)));
        assert!(clip(0).looks_like(&clip(1)));
    }
}

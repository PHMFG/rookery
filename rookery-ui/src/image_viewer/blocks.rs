use std::f32::consts::FRAC_1_SQRT_2;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage, point, size};
use image::{DynamicImage, Frame, ImageBuffer, Pixel, Rgb, Rgba, RgbaImage};

const MAX_BASE_SIDE: u32 = 4096;
const MIN_LEVEL_SIDE: u32 = 256;
const ALMOST_EQUAL: f32 = 1.001;
const CORE_SIDE: u32 = 510;
const BORDER: u32 = 1;
const PLATE_SIDE: u32 = CORE_SIDE + 2 * BORDER;

pub(super) type ImageOpener = Arc<dyn Fn() -> Option<DynamicImage> + Send + Sync>;

pub(super) enum Points {
    WithoutOpacity(ImageBuffer<Rgb<u8>, Vec<u8>>),
    WithAlpha(RgbaImage),
}

impl Points {
    fn new(image: DynamicImage) -> Option<Self> {
        if image.width() == 0 || image.height() == 0 {
            return None;
        }
        Some(if image.color().has_alpha() {
            Self::WithAlpha(image.into_rgba8())
        } else {
            Self::WithoutOpacity(image.into_rgb8())
        })
    }

    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::WithoutOpacity(points) => points.dimensions(),
            Self::WithAlpha(points) => points.dimensions(),
        }
    }

    fn is_opaque(&self) -> bool {
        match self {
            Self::WithoutOpacity(_) => true,
            Self::WithAlpha(points) => points.pixels().all(|point| point[3] == u8::MAX),
        }
    }

    fn scaled_down(&self, side: u32) -> RgbaImage {
        let (width, height) = self.size();
        let largest = width.max(height);
        let scaled_side = |size: u32| {
            let scaled = u64::from(size) * u64::from(side.min(largest)) / u64::from(largest);
            (scaled as u32).max(1)
        };
        let (width, height) = (scaled_side(width), scaled_side(height));
        let mut scaled_down = match self {
            Self::WithoutOpacity(points) => scale_down(points, width, height),
            Self::WithAlpha(points) => scale_down(points, width, height),
        };
        for point in scaled_down.pixels_mut() {
            *point = blue_first(*point);
        }
        scaled_down
    }

    pub fn cut(&self, address: TileAddress) -> Arc<RenderImage> {
        let plate = match self {
            Self::WithoutOpacity(points) => cut_from(points, address),
            Self::WithAlpha(points) => bleed_color(cut_from(points, address)),
        };
        to_plate(plate)
    }
}

pub(super) fn open(open: &ImageOpener) -> Option<Points> {
    catch_unwind(AssertUnwindSafe(|| Points::new(open()?)))
        .ok()
        .flatten()
}

fn to_plate(points: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(vec![Frame::new(points)]))
}

fn blue_first(point: Rgba<u8>) -> Rgba<u8> {
    let Rgba([red, green, blue, opacity]) = point;
    Rgba([blue, green, red, opacity])
}

fn scale_down<P: Pixel<Subpixel = u8>>(
    points: &ImageBuffer<P, Vec<u8>>,
    width: u32,
    height: u32,
) -> RgbaImage {
    let range = |place: u32, new: u32, total: u32| {
        let start =
            |place: u32| (u64::from(place) * u64::from(total)).div_ceil(u64::from(new)) as u32;
        start(place)..start(place + 1)
    };
    RgbaImage::from_fn(width, height, |column, row| {
        average(
            points,
            range(column, width, points.width()),
            range(row, height, points.height()),
        )
    })
}

fn bleed_color(points: RgbaImage) -> RgbaImage {
    let around = |place: u32, total: u32| place.saturating_sub(1)..(place + 2).min(total);
    let mut extended = points.clone();
    for (x, y, point) in extended.enumerate_pixels_mut() {
        if point[3] == 0 {
            let columns = around(x, points.width());
            let rows = around(y, points.height());
            let Rgba([blue, green, red, _]) = average(&points, columns, rows);
            *point = Rgba([blue, green, red, 0]);
        }
    }
    extended
}

#[derive(Clone)]
pub(super) struct BaseLayer {
    levels: Vec<Arc<RenderImage>>,
    pub side: u32,
    pub size: (u32, u32),
    pub opaque: bool,
}

pub(super) fn base_side(on_screen: f32) -> u32 {
    (on_screen.ceil() as u32)
        .clamp(MIN_LEVEL_SIDE, MAX_BASE_SIDE)
        .next_multiple_of(MIN_LEVEL_SIDE)
}

impl BaseLayer {
    pub fn new(points: &Points, side: u32) -> Self {
        let opaque = points.is_opaque();
        let to_level = |points| to_plate(if opaque { points } else { bleed_color(points) });
        let mut level = points.scaled_down(side);
        let mut levels = Vec::new();
        while level.width().max(level.height()) > MIN_LEVEL_SIDE {
            let (width, height) = (level.width() / 2, level.height() / 2);
            let smallest = scale_down(&level, width.max(1), height.max(1));
            levels.push(to_level(std::mem::replace(&mut level, smallest)));
        }
        levels.push(to_level(level));
        Self {
            levels,
            side,
            size: points.size(),
            opaque,
        }
    }

    pub fn is_enough_for(&self, zoom: f32) -> bool {
        let (width, height) = self.size;
        let largest = width.max(height);
        largest <= self.side || zoom * largest as f32 <= self.side as f32 * ALMOST_EQUAL
    }

    pub fn can_grow(&self, side: u32) -> bool {
        side > self.side
    }

    pub fn level(&self, zoom: f32) -> Option<&Arc<RenderImage>> {
        let enough_zoom = zoom * self.size.0 as f32 * FRAC_1_SQRT_2;
        self.levels
            .iter()
            .rev()
            .find(|level| level.size(0).width.0 as f32 >= enough_zoom)
            .or(self.levels.first())
    }

    pub fn images(&self) -> impl Iterator<Item = Arc<RenderImage>> + '_ {
        self.levels.iter().cloned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct TileAddress {
    pub level: u32,
    pub column: u32,
    pub row: u32,
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub size: (u32, u32),
    pub place: Bounds<Pixels>,
}

impl Grid {
    pub fn level(zoom: f32) -> u32 {
        (1.0 / zoom).log2().round().max(0.0) as u32
    }

    pub fn in_view(&self, level: u32, area: Bounds<Pixels>, gap: u32) -> Vec<TileAddress> {
        let view = self.place.intersect(&area);
        if view.size.width <= Pixels::ZERO || view.size.height <= Pixels::ZERO {
            return Vec::new();
        }
        let axis = |from: f32, to: f32, points: u32| {
            let blocks = at_level(points, level).div_ceil(CORE_SIDE);
            let per_block = (CORE_SIDE << level) as f32 / points as f32;
            let first = ((from / per_block) as u32).saturating_sub(gap);
            let last = (to / per_block).ceil() as u32 + gap;
            first.min(blocks - 1)..last.clamp(1, blocks)
        };
        let fraction = |side: Pixels, start: Pixels, whole: Pixels| (side - start) / whole;
        let (origin, full_tile) = (self.place.origin, self.place.size);
        let columns = axis(
            fraction(view.left(), origin.x, full_tile.width),
            fraction(view.right(), origin.x, full_tile.width),
            self.size.0,
        );
        let rows = axis(
            fraction(view.top(), origin.y, full_tile.height),
            fraction(view.bottom(), origin.y, full_tile.height),
            self.size.1,
        );
        rows.flat_map(|row| {
            columns
                .clone()
                .map(move |column| TileAddress { level, column, row })
        })
        .collect()
    }

    pub fn core(&self, address: TileAddress) -> Bounds<Pixels> {
        let step = CORE_SIDE << address.level;
        let corner = |column: u32, row: u32| {
            let x = (column * step).min(self.size.0) as f32 / self.size.0 as f32;
            let y = (row * step).min(self.size.1) as f32 / self.size.1 as f32;
            self.place.origin + point(self.place.size.width * x, self.place.size.height * y)
        };
        Bounds::from_corners(
            corner(address.column, address.row),
            corner(address.column + 1, address.row + 1),
        )
    }

    pub fn plate(&self, address: TileAddress, plate: &RenderImage) -> Bounds<Pixels> {
        let core = self.core(address);
        let points = plate.size(0);
        let texel = |side: Pixels, points: i32| side / (points - 2 * BORDER as i32) as f32;
        let (column, row) = (
            texel(core.size.width, points.width.0),
            texel(core.size.height, points.height.0),
        );
        Bounds::new(
            core.origin - point(column, row) * BORDER as f32,
            size(column * points.width.0 as f32, row * points.height.0 as f32),
        )
    }
}

fn at_level(points: u32, level: u32) -> u32 {
    points.div_ceil(1 << level).max(1)
}

fn cut_from<P: Pixel<Subpixel = u8>>(
    points: &ImageBuffer<P, Vec<u8>>,
    address: TileAddress,
) -> RgbaImage {
    let level = address.level;
    let axis = |total: u32, block: u32| {
        let total = at_level(total, level);
        let start = block * CORE_SIDE;
        let core = CORE_SIDE.min(total - start);
        (0..core + 2 * BORDER)
            .map(move |place| (start + place).saturating_sub(BORDER).min(total - 1))
            .collect::<Vec<_>>()
    };
    let columns = axis(points.width(), address.column);
    let rows = axis(points.height(), address.row);
    let range = |place: u32, total: u32| place << level..((place + 1) << level).min(total);
    let mut plate = RgbaImage::new(columns.len() as u32, rows.len() as u32);
    for (destination, (row, column)) in plate.pixels_mut().zip(
        rows.iter()
            .flat_map(|row| columns.iter().map(move |column| (*row, *column))),
    ) {
        *destination = blue_first(average(
            points,
            range(column, points.width()),
            range(row, points.height()),
        ));
    }
    debug_assert!(plate.width() <= PLATE_SIDE && plate.height() <= PLATE_SIDE);
    plate
}

fn average<P: Pixel<Subpixel = u8>>(
    points: &ImageBuffer<P, Vec<u8>>,
    columns: Range<u32>,
    rows: Range<u32>,
) -> Rgba<u8> {
    let count = u64::from(columns.end - columns.start) * u64::from(rows.end - rows.start);
    if count == 1 {
        return points.get_pixel(columns.start, rows.start).to_rgba();
    }
    let channels = usize::from(P::CHANNEL_COUNT);
    let (mut sum, mut opacity) = ([0_u64; 3], 0_u64);
    let per_row = points.width() as usize * channels;
    for y in rows {
        let start = y as usize * per_row;
        let span = &points.as_raw()
            [start + columns.start as usize * channels..start + columns.end as usize * channels];
        for point in span.chunks_exact(channels) {
            let weight = point
                .get(3)
                .map_or(u64::from(u8::MAX), |weight| u64::from(*weight));
            for (sum, channel) in sum.iter_mut().zip(point) {
                *sum += u64::from(*channel) * weight;
            }
            opacity += weight;
        }
    }
    let divide = |sum: u64, por: u64| ((sum + por / 2) / por.max(1)) as u8;
    let [red, green, blue] = sum.map(|sum| divide(sum, opacity));
    Rgba([red, green, blue, divide(opacity, count)])
}

#[cfg(test)]
mod tests {
    use gpui::px;
    use image::RgbImage;

    use super::*;

    fn varied_image(width: u32, height: u32) -> Points {
        let points = RgbImage::from_fn(width, height, |x, y| Rgb(color(x, y)));
        Points::new(points.into()).unwrap()
    }

    fn color(x: u32, y: u32) -> [u8; 3] {
        [x as u8, y as u8, (x / 256 + y / 256 * 16) as u8]
    }

    fn at(plate: &RenderImage, column: u32, row: u32) -> [u8; 4] {
        let width = plate.size(0).width.0 as u32;
        let points = plate.as_bytes(0).unwrap().as_chunks::<4>().0;
        points[(row * width + column) as usize]
    }

    fn grid(width: u32, height: u32, zoom: f32) -> Grid {
        let place = size(px(width as f32 * zoom), px(height as f32 * zoom));
        Grid {
            size: (width, height),
            place: Bounds::new(point(px(-40.0), px(12.0)), place),
        }
    }

    #[test]
    fn actual_size_block_has_the_image_pixels_and_the_neighbor_border() {
        let points = varied_image(1100, 700);
        for (column, row) in [(0, 0), (1, 0), (2, 1)] {
            let block = points.cut(TileAddress {
                level: 0,
                column,
                row,
            });
            let size = block.size(0);
            for probe_y in [0, 1, size.height.0 as u32 - 1] {
                for probe_x in [0, 1, size.width.0 as u32 - 1] {
                    let x = (column * CORE_SIDE + probe_x).saturating_sub(1).min(1099);
                    let y = (row * CORE_SIDE + probe_y).saturating_sub(1).min(699);
                    let [red, green, blue] = color(x, y);
                    assert_eq!(at(&block, probe_x, probe_y), [blue, green, red, 255]);
                }
            }
        }
    }

    #[test]
    fn scaled_down_block_has_the_average_of_the_pixels_it_combines() {
        let mut points = RgbaImage::new(1027, 3);
        for (x, _, point) in points.enumerate_pixels_mut() {
            *point = Rgba([if x % 2 == 0 { 100 } else { 200 }, 40, 0, 80]);
        }
        let block = Points::new(points.into()).unwrap().cut(TileAddress {
            level: 1,
            column: 1,
            row: 0,
        });
        assert_eq!(block.size(0).width.0, 4 + 2);
        assert_eq!(at(&block, 1, 1), [0, 40, 150, 80]);
        assert_eq!(
            at(&block, 4, 2),
            [0, 40, 100, 80],
            "the leftover at the edge"
        );
    }

    #[test]
    fn transparent_pixel_takes_the_neighbor_color_so_the_edge_does_not_darken() {
        let points = RgbaImage::from_fn(600, 600, |x, _| {
            Rgba(if x < 300 { [240, 120, 60, 255] } else { [0; 4] })
        });
        let points = Points::new(points.into()).unwrap();
        let block = points.cut(TileAddress {
            level: 0,
            column: 0,
            row: 0,
        });
        let base = BaseLayer::new(&points, 1024);
        for (plate, first) in [(&block, 301), (&base.levels[0], 300)] {
            assert_eq!(at(plate, first - 1, 200), [60, 120, 240, 255]);
            assert_eq!(at(plate, first, 200), [60, 120, 240, 0]);
            assert_eq!(at(plate, first + 1, 200), [0; 4]);
        }
    }

    #[test]
    fn blocks_cover_the_image_without_gaps() {
        for zoom in [1.0, 0.5, 0.31] {
            let grid = grid(1500, 1100, zoom);
            let level = Grid::level(zoom);
            let all = grid.in_view(level, grid.place, 0);
            let area: f32 = all
                .iter()
                .map(|address| grid.core(*address).size)
                .map(|size| f32::from(size.width) * f32::from(size.height))
                .sum();
            let whole = 1500.0 * 1100.0 * zoom * zoom;
            assert!((area / whole - 1.0).abs() < 1e-4, "{area} of {whole}");
        }
    }

    #[test]
    fn at_actual_size_each_block_pixel_lands_on_one_screen_pixel() {
        let (points, grid) = (varied_image(1500, 1100), grid(1500, 1100, 1.0));
        for address in grid.in_view(0, grid.place, 0) {
            let block = points.cut(address);
            let plate = grid.plate(address, &block);
            let size = block.size(0);
            assert!((f32::from(plate.size.width) - size.width.0 as f32).abs() < 0.01);
            assert!((f32::from(plate.size.height) - size.height.0 as f32).abs() < 0.01);
        }
    }

    #[test]
    fn requests_only_the_blocks_that_show() {
        let grid = grid(20_000, 20_000, 1.0);
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(1000.0), px(600.0)));
        let in_view = grid.in_view(0, area, 0);
        assert_eq!(in_view.len(), 3 * 2);
        assert!(
            in_view
                .iter()
                .all(|block| grid.core(*block).intersects(&area))
        );
        let outside = Bounds::new(point(px(-900.0), px(0.0)), size(px(100.0), px(100.0)));
        assert!(grid.in_view(0, outside, 0).is_empty());
    }

    #[test]
    fn the_base_fits_on_the_gpu_and_has_a_level_for_each_size() {
        let base = BaseLayer::new(&varied_image(5000, 1000), 2048);
        assert_eq!(base.size, (5000, 1000));
        let width = |zoom| base.level(zoom).unwrap().size(0).width.0;
        assert_eq!(width(1.0), 2048);
        assert_eq!(width(0.3), 2048);
        assert_eq!(width(0.2), 1024);
        assert_eq!(width(0.01), 256);
        assert!(base.is_enough_for(0.4) && !base.is_enough_for(0.5));
        assert!(BaseLayer::new(&varied_image(300, 200), 512).is_enough_for(4.0));
    }

    #[test]
    fn base_side_follows_the_space_up_to_the_limit() {
        assert_eq!(base_side(0.0), 256);
        assert_eq!(base_side(1936.0), 2048);
        assert_eq!(base_side(2048.0), 2048);
        assert_eq!(base_side(6016.0), 4096);
    }

    #[test]
    fn empty_image_or_one_that_crashes_the_reader_does_not_open() {
        let is_empty: ImageOpener = Arc::new(|| Some(DynamicImage::new_rgb8(0, 3)));
        assert!(open(&is_empty).is_none());
        let crashes: ImageOpener = Arc::new(|| panic!("damaged file"));
        assert!(open(&crashes).is_none());
    }

    #[test]
    fn transparent_pixel_does_not_weigh_on_the_neighbors_color() {
        let points = RgbaImage::from_fn(2048, 2048, |x, _| {
            Rgba(if x % 2 == 0 {
                [240, 120, 60, 255]
            } else {
                [0; 4]
            })
        });
        let points = Points::new(points.into()).unwrap();
        let block = points.cut(TileAddress {
            level: 1,
            column: 0,
            row: 0,
        });
        let base = BaseLayer::new(&points, 1024);
        for plate in base.levels.iter().chain([&block]) {
            assert_eq!(at(plate, 100, 100), [60, 120, 240, 128]);
        }
    }
}

use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use gpui::{Bounds, Pixels, RenderImage, point, px, size};
use image::{ColorType, DynamicImage, Frame, ImageDecoder, ImageReader, RgbaImage};

const SIDE: usize = 256;
const BORDER: usize = 1;
const BYTES_PER_PLATE_PIXEL: usize = 4;
const PLATE_ROW_BYTES: usize = SIDE * BYTES_PER_PLATE_PIXEL;
const MIN_CROP: Pixels = px(1.0);

#[derive(Clone)]
pub(crate) struct Thumbnail {
    pub plate: Arc<RenderImage>,
    width: Span,
    height: Span,
}

impl Thumbnail {
    pub fn plate_covering(&self, place: Bounds<Pixels>) -> Bounds<Pixels> {
        let ratio = self.height.points as f32 / self.width.points as f32;
        self.plate_at(cover(place, ratio))
    }

    fn plate_at(&self, place: Bounds<Pixels>) -> Bounds<Pixels> {
        let column = place.size.width / self.width.visible_count as f32;
        let row = place.size.height / self.height.visible_count as f32;
        Bounds::new(
            place.origin - point(column, row) * BORDER as f32,
            size(column * SIDE as f32, row * SIDE as f32),
        )
    }
}

pub(crate) fn cover(place: Bounds<Pixels>, height_per_width: f32) -> Bounds<Pixels> {
    let room = place.size;
    let width = room.width.max(room.height / height_per_width);
    let whole = size(width, width * height_per_width);
    let excess = (whole.width - room.width).max(whole.height - room.height);
    if excess < MIN_CROP {
        return place;
    }
    Bounds::centered_at(place.center(), whole)
}

#[derive(Clone, Copy)]
struct Span {
    start: usize,
    points: usize,
    visible_count: usize,
}

impl Span {
    fn new(points: u32) -> Option<Self> {
        let points = points as usize;
        match points {
            0 => None,
            _ if points + 2 * BORDER <= SIDE => Some(Self {
                start: BORDER,
                points,
                visible_count: points,
            }),
            _ if points <= SIDE => Some(Self {
                start: 0,
                points,
                visible_count: points - 2 * BORDER,
            }),
            _ => None,
        }
    }

    fn source(self, place: usize) -> usize {
        place.saturating_sub(self.start).min(self.points - 1)
    }
}

pub(crate) fn open(data: &[u8]) -> Option<Thumbnail> {
    catch_unwind(AssertUnwindSafe(|| decode(data)))
        .ok()
        .flatten()
}

fn decode(data: &[u8]) -> Option<Thumbnail> {
    let decoder = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (width, height) = decoder.dimensions();
    let bytes_per_pixel = match decoder.color_type() {
        ColorType::Rgb8 if width.max(height) as usize <= SIDE => 3,
        ColorType::Rgba8 if width.max(height) as usize <= SIDE => 4,
        _ => return scale_down(decoder),
    };
    to_plate((width, height), bytes_per_pixel, |points| {
        decoder.read_image(points).ok()
    })
}

fn scale_down(decoder: impl ImageDecoder) -> Option<Thumbnail> {
    let points = DynamicImage::from_decoder(decoder)
        .ok()?
        .thumbnail(SIDE as u32, SIDE as u32)
        .into_rgba8();
    to_plate(points.dimensions(), BYTES_PER_PLATE_PIXEL, |place| {
        place.copy_from_slice(points.as_raw());
        Some(())
    })
}

fn to_plate(
    (width, height): (u32, u32),
    bytes_per_pixel: usize,
    read: impl FnOnce(&mut [u8]) -> Option<()>,
) -> Option<Thumbnail> {
    let (width, height) = (Span::new(width)?, Span::new(height)?);
    let mut plate = RgbaImage::new(SIDE as u32, SIDE as u32);
    let points = plate.as_mut();
    let bytes_per_row = width.points * bytes_per_pixel;
    let write_start = points.len() - bytes_per_row * height.points;
    read(&mut points[write_start..])?;
    let mut row = [0; PLATE_ROW_BYTES];
    for number in 0..height.points {
        let source = write_start + number * bytes_per_row;
        row[..bytes_per_row].copy_from_slice(&points[source..source + bytes_per_row]);
        let destination = (height.start + number) * PLATE_ROW_BYTES;
        spread(
            &row[..bytes_per_row],
            bytes_per_pixel,
            width,
            &mut points[destination..destination + PLATE_ROW_BYTES],
        );
    }
    let filled = height.start..height.start + height.points;
    for number in (0..SIDE).filter(|number| !filled.contains(number)) {
        let source = (height.start + height.source(number)) * PLATE_ROW_BYTES;
        points.copy_within(source..source + PLATE_ROW_BYTES, number * PLATE_ROW_BYTES);
    }
    Some(Thumbnail {
        plate: Arc::new(RenderImage::new(vec![Frame::new(plate)])),
        width,
        height,
    })
}

fn spread(source: &[u8], bytes_per_pixel: usize, width: Span, destination: &mut [u8]) {
    let (places, _) = destination.as_chunks_mut::<BYTES_PER_PLATE_PIXEL>();
    for (column, place) in places.iter_mut().enumerate() {
        let point = &source[width.source(column) * bytes_per_pixel..][..bytes_per_pixel];
        let opacity = point.get(3).copied().unwrap_or(u8::MAX);
        *place = [point[2], point[1], point[0], opacity];
    }
}

#[cfg(test)]
mod tests {
    use image::{ImageFormat, Rgba};

    use super::*;

    impl Span {
        fn middle(self) -> f32 {
            BORDER as f32 + self.visible_count as f32 / 2.0
        }
    }

    const SIZES: [(u32, u32); 8] = [
        (1, 1),
        (16, 16),
        (73, 51),
        (254, 100),
        (255, 256),
        (256, 100),
        (30, 256),
        (256, 256),
    ];

    fn png(width: u32, height: u32) -> Vec<u8> {
        encode(
            &DynamicImage::ImageRgba8(varied_image(width, height))
                .into_rgb8()
                .into(),
        )
    }

    fn varied_image(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([x as u8, y as u8, (x + y) as u8, (x ^ y) as u8])
        })
    }

    fn encode(image: &DynamicImage) -> Vec<u8> {
        let mut data = Cursor::new(Vec::new());
        image.write_to(&mut data, ImageFormat::Png).unwrap();
        data.into_inner()
    }

    #[test]
    fn damaged_data_does_not_crash_the_app() {
        assert!(open(b"isto nao e uma imagem").is_none());
    }

    #[test]
    fn every_thumbnail_takes_the_same_plate() {
        for (width, height) in [(256, 100), (30, 256), (1000, 400)] {
            let thumbnail = open(&png(width, height)).unwrap();
            let size = thumbnail.plate.size(0);
            assert_eq!((size.width.0, size.height.0), (256, 256));
        }
    }

    #[test]
    fn each_photo_pixel_lands_in_the_right_color_and_the_border_repeats_the_nearest() {
        for (width, height) in SIZES {
            for with_alpha in [false, true] {
                let photo = varied_image(width, height);
                let data = if with_alpha {
                    encode(&photo.clone().into())
                } else {
                    png(width, height)
                };
                let thumbnail = open(&data).unwrap();
                let points = thumbnail.plate.as_bytes(0).unwrap();
                let near = |place: usize, start: usize, total: u32| {
                    (place.saturating_sub(start) as u32).min(total - 1)
                };
                for (number, point) in points.as_chunks::<4>().0.iter().enumerate() {
                    let x = near(number % SIDE, thumbnail.width.start, width);
                    let y = near(number / SIDE, thumbnail.height.start, height);
                    let Rgba([red, green, blue, opacity]) = *photo.get_pixel(x, y);
                    let opacity = if with_alpha { opacity } else { 255 };
                    assert_eq!(*point, [blue, green, red, opacity]);
                }
            }
        }
    }

    #[test]
    fn a_photo_never_touches_its_neighbor_in_video_memory() {
        for (width, height) in SIZES {
            let thumbnail = open(&png(width, height)).unwrap();
            for axis in [thumbnail.width, thumbnail.height] {
                assert!(BORDER + axis.visible_count < SIDE);
                assert!(axis.points - axis.visible_count <= 2 * BORDER);
            }
        }
    }

    #[test]
    fn a_small_photo_appears_whole() {
        let thumbnail = open(&png(16, 16)).unwrap();
        assert_eq!(thumbnail.width.visible_count, 16);
        assert_eq!(thumbnail.height.visible_count, 16);
    }

    #[test]
    fn plate_grows_so_the_photo_fits_the_place_and_the_border_stays_outside() {
        let thumbnail = open(&png(128, 64)).unwrap();
        let place = Bounds::new(point(px(5.0), px(7.0)), size(px(256.0), px(64.0)));
        let plate = thumbnail.plate_at(place);
        assert_eq!(plate.origin, point(px(3.0), px(6.0)));
        assert_eq!(plate.size, size(px(512.0), px(256.0)));
    }

    #[test]
    fn in_a_differently_shaped_tile_the_photo_is_cropped_not_distorted() {
        for (width, height) in [(256, 100), (30, 200), (128, 128)] {
            let thumbnail = open(&png(width, height)).unwrap();
            let tile = Bounds::new(point(px(5.0), px(7.0)), size(px(180.0), px(180.0)));
            let plate = thumbnail.plate_covering(tile);
            let distorted = (plate.size.width / plate.size.height - 1.0).abs();
            assert!(distorted <= 2.0 * BORDER as f32 / (SIDE - 2 * BORDER) as f32);
            assert!(plate.contains(&tile.origin) && plate.contains(&tile.bottom_right()));
            let photo_start = plate.origin
                + point(
                    plate.size.width * (thumbnail.width.middle() / SIDE as f32),
                    plate.size.height * (thumbnail.height.middle() / SIDE as f32),
                );
            let offset = photo_start - tile.center();
            assert!(offset.x.abs() < px(0.01) && offset.y.abs() < px(0.01));
        }
    }

    #[test]
    fn in_a_frame_of_its_own_shape_the_photo_shows_whole() {
        let thumbnail = open(&png(256, 171)).unwrap();
        for width in [120.0, 183.3, 320.0] {
            let height = f32::round(width * 2.0 / 3.0);
            let place = Bounds::new(point(px(5.0), px(7.0)), size(px(width), px(height)));
            assert_eq!(thumbnail.plate_covering(place), thumbnail.plate_at(place));
        }
    }
}

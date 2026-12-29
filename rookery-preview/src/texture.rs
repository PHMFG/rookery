use std::io::Cursor;

use image::imageops::{self, FilterType};
use image::{
    ColorType, DynamicImage, ImageBuffer, ImageDecoder, ImageReader, Pixel, Rgb, Rgba, RgbaImage,
};
use rookery_macos::Block;

const TEXTURE_SIDE: u32 = 1024;
const LARGEST_TEXTURE: u64 = 512 * 1024 * 1024;

pub(crate) fn open_texture(data: &[u8]) -> Option<RgbaImage> {
    let decoder = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    if decoder.total_bytes() > LARGEST_TEXTURE {
        return None;
    }
    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    if width.max(height) <= TEXTURE_SIDE || ![ColorType::Rgb8, ColorType::Rgba8].contains(&color) {
        return DynamicImage::from_decoder(decoder).ok().map(reduced);
    }
    let mut pixels = Block::zeroed(usize::try_from(decoder.total_bytes()).ok()?)?;
    decoder.read_image(&mut pixels).ok()?;
    let reduced = if color == ColorType::Rgb8 {
        reduce::<Rgb<u8>>(width, height, &pixels)?.into()
    } else {
        reduce::<Rgba<u8>>(width, height, &pixels)?.into()
    };
    Some(DynamicImage::into_rgba8(reduced))
}

fn reduced(image: DynamicImage) -> RgbaImage {
    if image.width().max(image.height()) > TEXTURE_SIDE {
        image
            .resize(TEXTURE_SIDE, TEXTURE_SIDE, FilterType::Triangle)
            .into_rgba8()
    } else {
        image.into_rgba8()
    }
}

fn reduce<P: Pixel<Subpixel = u8> + 'static>(
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Option<ImageBuffer<P, Vec<u8>>> {
    let image: ImageBuffer<P, &[u8]> = ImageBuffer::from_raw(width, height, pixels)?;
    let ratio = f64::from(TEXTURE_SIDE) / f64::from(width.max(height));
    let side = |length: u32| ((f64::from(length) * ratio).round() as u32).max(1);
    Some(imageops::resize(
        &image,
        side(width),
        side(height),
        FilterType::Triangle,
    ))
}

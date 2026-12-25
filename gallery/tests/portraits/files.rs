use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use gif::{DisposalMethod, Encoder, Frame};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{RgbImage, Rgba, RgbaImage, imageops};

const SAME_AS_BEFORE: Rgba<u8> = Rgba([0, 0, 0, 0]);
const MOST_FAITHFUL: i32 = 1;
const QUALITY: u8 = 90;
const TIMES_SMALLER: usize = 2;
const CENTISECONDS_PER_THREE_BEATS: usize = 10;

fn create(file: &Path) -> BufWriter<File> {
    BufWriter::new(File::create(file).expect("a pasta das imagens aceita escrita"))
}

pub(crate) fn save_image(image: &RgbaImage, folder: &Path, name: &str) {
    let image = image::DynamicImage::ImageRgba8(image.clone()).into_rgb8();
    let (png, jpg) = (to_png(&image), to_jpg(&image));
    let (data, extension, other_extension) = if jpg.len() * TIMES_SMALLER < png.len() {
        (jpg, "jpg", "png")
    } else {
        (png, "png", "jpg")
    };
    let _was_missing = fs::remove_file(folder.join(format!("{name}.{other_extension}")));
    fs::write(folder.join(format!("{name}.{extension}")), data)
        .expect("a pasta das imagens aceita escrita");
}

fn to_png(image: &RgbImage) -> Vec<u8> {
    let mut data = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut data, CompressionType::Best, FilterType::Adaptive);
    image
        .write_with_encoder(encoder)
        .expect("a imagem cabe em PNG");
    data
}

fn to_jpg(image: &RgbImage) -> Vec<u8> {
    let mut data = Vec::new();
    image
        .write_with_encoder(JpegEncoder::new_with_quality(&mut data, QUALITY))
        .expect("a imagem cabe em JPEG");
    data
}

pub(crate) fn save_gif(frames: &[RgbaImage], file: &Path) {
    let (width, height) = frames[0].dimensions();
    let (width, height) = (width as u16, height as u16);
    let mut encoder =
        Encoder::new(create(file), width, height, &[]).expect("a pasta das imagens aceita escrita");
    let mut before = None;
    for equal in frames.chunk_by(|one, other| one == other) {
        let frame = &equal[0];
        let new = before.map_or_else(|| frame.clone(), |before| only_changes(before, frame));
        let gif_frame = Frame {
            delay: (equal.len() * CENTISECONDS_PER_THREE_BEATS / 3) as u16,
            dispose: DisposalMethod::Keep,
            ..Frame::from_rgba_speed(width, height, &mut new.into_raw(), MOST_FAITHFUL)
        };
        encoder
            .write_frame(&gif_frame)
            .expect("o quadro cabe em GIF");
        before = Some(frame);
    }
}

fn only_changes(before: &RgbaImage, now: &RgbaImage) -> RgbaImage {
    RgbaImage::from_fn(now.width(), now.height(), |x, y| {
        let pixel = now.get_pixel(x, y);
        if before.get_pixel(x, y) == pixel {
            SAME_AS_BEFORE
        } else {
            *pixel
        }
    })
}

pub(crate) fn trim_bottom(image: &RgbaImage, margin: u32) -> RgbaImage {
    let background = image.get_pixel(0, image.height() - 1);
    let last = image
        .rows()
        .rposition(|row| row.into_iter().any(|pixel| pixel != background))
        .unwrap_or_default() as u32;
    let height = (last + 1 + margin).min(image.height());
    imageops::crop_imm(image, 0, 0, image.width(), height).to_image()
}

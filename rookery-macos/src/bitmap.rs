use std::ptr;

use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, kCGColorSpaceSRGB,
};

const CHANNELS: usize = 4;
const BITS_PER_CHANNEL: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    pub(crate) fn in_srgb(image: &CGImage) -> Option<Self> {
        let width = u32::try_from(CGImage::width(Some(image))).ok()?;
        let height = u32::try_from(CGImage::height(Some(image))).ok()?;
        Self::draw(width, height, |context| {
            CGContext::draw_image(Some(context), whole_area(width, height), Some(image));
        })
    }

    #[expect(
        unsafe_code,
        reason = "macOS paints into memory we own, of the exact size the request describes"
    )]
    pub(crate) fn draw(width: u32, height: u32, paint: impl FnOnce(&CGContext)) -> Option<Self> {
        let (columns, rows) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
        let bytes_per_row = columns.checked_mul(CHANNELS)?;
        let mut rgba = vec![0; bytes_per_row.checked_mul(rows)?];
        let srgb = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
        let context = unsafe {
            CGBitmapContextCreate(
                ptr::from_mut(rgba.as_mut_slice()).cast(),
                columns,
                rows,
                BITS_PER_CHANNEL,
                bytes_per_row,
                Some(&srgb),
                CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
            )
        }?;
        paint(&context);
        drop(context);
        unpremultiply_alpha(&mut rgba);
        Some(Self {
            width,
            height,
            rgba,
        })
    }
}

pub(crate) fn whole_area(width: u32, height: u32) -> CGRect {
    CGRect {
        origin: CGPoint::ZERO,
        size: CGSize {
            width: f64::from(width),
            height: f64::from(height),
        },
    }
}

fn unpremultiply_alpha(rgba: &mut [u8]) {
    let (pixels, _) = rgba.as_chunks_mut::<CHANNELS>();
    for [color @ .., alpha] in pixels {
        let alpha = u16::from(*alpha);
        if (1..u16::from(u8::MAX)).contains(&alpha) {
            for channel in color {
                let straight = (u16::from(*channel) * u16::from(u8::MAX) + alpha / 2) / alpha;
                *channel = straight.min(u16::from(u8::MAX)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::unpremultiply_alpha;

    #[test]
    fn color_returns_to_its_value_from_before_transparency() {
        let mut pixels = [100, 50, 0, 128, 7, 7, 7, 255, 0, 0, 0, 0];
        unpremultiply_alpha(&mut pixels);
        assert_eq!(pixels, [199, 100, 0, 128, 7, 7, 7, 255, 0, 0, 0, 0]);
    }
}

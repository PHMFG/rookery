use std::path::Path;

use objc2::rc::autoreleasepool;
use objc2_core_foundation::{
    CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType, CFURL, CGAffineTransform,
};
use objc2_core_graphics::{CGContext, CGImage, CGInterpolationQuality};
use objc2_image_io::{CGImageSource, kCGImagePropertyOrientation, kCGImageSourceShouldCache};

use crate::{Bitmap, Failure};

const BYTES_PER_PIXEL: u64 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Photo {
    pub bitmap: Bitmap,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Size {
    width: u32,
    height: u32,
}

pub fn open_photo(source: &Path, side: u32, max_bytes: u64) -> Result<Photo, Failure> {
    autoreleasepool(|_| {
        let file = PhotoFile::open(source)
            .ok_or_else(|| Failure::NoPreview("the system does not read this photo".to_owned()))?;
        let whole = file.rotation.turn(file.stored);
        if whole.bytes() > max_bytes {
            return Err(Failure::NoPreview("the photo is too large".to_owned()));
        }
        let shown = whole.fit_in(side);
        let bitmap = Bitmap::draw(shown.width, shown.height, |context| {
            file.draw(context, shown);
        })
        .ok_or_else(|| Failure::NoPreview("there is no room for the photo".to_owned()))?;
        Ok(Photo {
            bitmap,
            width: whole.width,
            height: whole.height,
        })
    })
}

struct PhotoFile {
    image: CFRetained<CGImage>,
    stored: Size,
    rotation: Rotation,
}

impl PhotoFile {
    #[expect(
        unsafe_code,
        reason = "the macOS photo reader only has C calls, and every value given to it has the type it documents"
    )]
    fn open(source: &Path) -> Option<Self> {
        let url = CFURL::from_file_path(source)?;
        let reader = unsafe { CGImageSource::with_url(&url, None) }?;
        let first = unsafe { reader.primary_image_index() };
        let keep_no_copy: CFRetained<CFDictionary<CFString, CFType>> = CFDictionary::from_slices(
            &[unsafe { kCGImageSourceShouldCache }],
            &[CFBoolean::new(false).as_ref()],
        );
        let image = unsafe { reader.image_at_index(first, Some(keep_no_copy.as_opaque())) }?;
        let properties = unsafe { reader.properties_at_index(first, None) }?;
        let properties: &CFDictionary<CFString, CFType> =
            unsafe { properties.cast_unchecked::<CFString, CFType>() };
        let rotation = properties
            .get(unsafe { kCGImagePropertyOrientation })
            .and_then(|value| value.downcast_ref::<CFNumber>()?.as_i32());
        Some(Self {
            stored: Size {
                width: u32::try_from(CGImage::width(Some(&image))).ok()?,
                height: u32::try_from(CGImage::height(Some(&image))).ok()?,
            },
            rotation: Rotation::from_exif(rotation.unwrap_or(1)),
            image,
        })
    }

    fn draw(&self, context: &CGContext, shown: Size) {
        let before_turning = self.rotation.turn(shown);
        CGContext::set_interpolation_quality(Some(context), CGInterpolationQuality::High);
        CGContext::concat_ctm(Some(context), self.rotation.transform(before_turning));
        CGContext::draw_image(
            Some(context),
            crate::bitmap::whole_area(before_turning.width, before_turning.height),
            Some(&self.image),
        );
    }
}

impl Size {
    fn bytes(self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * BYTES_PER_PIXEL
    }

    fn fit_in(self, side: u32) -> Self {
        let longest = self.width.max(self.height);
        if longest <= side {
            return self;
        }
        let reduce = |length: u32| {
            let reduced = f64::from(length) * f64::from(side) / f64::from(longest);
            (reduced.round() as u32).max(1)
        };
        Self {
            width: reduce(self.width),
            height: reduce(self.height),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rotation {
    quarter_turned: bool,
    flips_x: bool,
    flips_y: bool,
}

impl Rotation {
    fn from_exif(code: i32) -> Self {
        let (quarter_turned, flips_x, flips_y) = match code {
            2 => (false, true, false),
            3 => (false, true, true),
            4 => (false, false, true),
            5 => (true, true, true),
            6 => (true, false, true),
            7 => (true, false, false),
            8 => (true, true, false),
            _ => (false, false, false),
        };
        Self {
            quarter_turned,
            flips_x,
            flips_y,
        }
    }

    const fn turn(self, size: Size) -> Size {
        if self.quarter_turned {
            Size {
                width: size.height,
                height: size.width,
            }
        } else {
            size
        }
    }

    fn transform(self, drawn: Size) -> CGAffineTransform {
        let shown = self.turn(drawn);
        let direction = |flips: bool| if flips { -1.0 } else { 1.0 };
        let start = |flips: bool, length: u32| if flips { f64::from(length) } else { 0.0 };
        let (x, y) = (direction(self.flips_x), direction(self.flips_y));
        let (a, b, c, d) = if self.quarter_turned {
            (0.0, y, x, 0.0)
        } else {
            (x, 0.0, 0.0, y)
        };
        CGAffineTransform {
            a,
            b,
            c,
            d,
            tx: start(self.flips_x, shown.width),
            ty: start(self.flips_y, shown.height),
        }
    }
}

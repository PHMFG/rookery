use std::marker::PhantomData;
use std::ptr;

use objc2::runtime::ProtocolObject;
use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFType, CGPoint, CGRect, CGSize,
    kCFAllocatorNull,
};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext, CGImage,
    CGImageAlphaInfo, CGInterpolationQuality, kCGColorSpaceSRGB,
};
use objc2_image_io::{
    CGImageSource, kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceShouldCache,
    kCGImageSourceThumbnailMaxPixelSize,
};
use objc2_metal::{
    MTLBlitCommandEncoder, MTLBuffer, MTLCommandBuffer, MTLCommandEncoder, MTLCommandQueue,
    MTLDevice, MTLOrigin, MTLPixelFormat, MTLResourceOptions, MTLSize, MTLStorageMode, MTLTexture,
    MTLTextureDescriptor, MTLTextureUsage,
};

use super::gpu::{Gpu, Object};

const LARGEST_SIDE: usize = 1024;
const ROOM_FOR_ALL: usize = 32 * LARGEST_SIDE * LARGEST_SIDE;
const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_END: &[u8] = b"IEND";
const BYTES_PER_PIXEL: usize = 4;
const ROW_STEP: usize = 256;
const LARGEST_WHOLE_IMAGE: usize = 512 * 1024 * 1024;

struct Pixels {
    memory: Object<dyn MTLBuffer>,
    width: usize,
    height: usize,
    row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Opacity {
    Ignored,
    Kept,
}

struct ImageFile<'data> {
    source: CFRetained<CGImageSource>,
    _data: PhantomData<&'data [u8]>,
}

pub fn is_whole_image(data: &[u8]) -> bool {
    ImageFile::new(data).is_some_and(|file| file.has_an_image())
}

pub(super) fn largest_side(textures: usize) -> usize {
    let mut side = LARGEST_SIDE;
    while side > 1 && textures.saturating_mul(side * side) > ROOM_FOR_ALL {
        side /= 2;
    }
    side
}

pub(super) fn read(
    gpu: &Gpu,
    data: &[u8],
    opacity: Opacity,
    side: usize,
) -> Option<Object<dyn MTLTexture>> {
    let image = ImageFile::new(data)?.open(opacity, side)?;
    let (width, height) = reduced(&image, side);
    let pixels = Pixels::new(gpu, width, height)?;
    pixels.draw(&image)?;
    pixels.upload(gpu)
}

#[expect(
    unsafe_code,
    reason = "the memory was just asked for, with these four bytes"
)]
pub(super) fn white(gpu: &Gpu) -> Option<Object<dyn MTLTexture>> {
    let pixels = Pixels::new(gpu, 1, 1)?;
    unsafe {
        pixels
            .memory
            .contents()
            .cast::<[u8; BYTES_PER_PIXEL]>()
            .write([u8::MAX; 4])
    };
    pixels.upload(gpu)
}

impl<'data> ImageFile<'data> {
    #[expect(
        unsafe_code,
        reason = "the lifetime keeps the data in place while the image source reads it"
    )]
    fn new(data: &'data [u8]) -> Option<Self> {
        if is_cut_png(data) {
            return None;
        }
        let length = isize::try_from(data.len()).ok()?;
        let data =
            unsafe { CFData::with_bytes_no_copy(None, data.as_ptr(), length, kCFAllocatorNull) }?;
        Some(Self {
            source: unsafe { CGImageSource::with_data(&data, None) }?,
            _data: PhantomData,
        })
    }

    #[expect(
        unsafe_code,
        reason = "there are no options, and the image is let go right here"
    )]
    fn has_an_image(&self) -> bool {
        unsafe { self.source.image_at_index(0, None) }.is_some()
    }

    #[expect(unsafe_code, reason = "the options have the types macOS documents")]
    fn open(&self, opacity: Opacity, side: usize) -> Option<CFRetained<CGImage>> {
        let side = CFNumber::new_i32(i32::try_from(side).ok()?);
        let options = unsafe {
            CFDictionary::<CFType, CFType>::from_slices(
                &[
                    kCGImageSourceCreateThumbnailFromImageAlways.as_ref(),
                    kCGImageSourceThumbnailMaxPixelSize.as_ref(),
                    kCGImageSourceShouldCache.as_ref(),
                ],
                &[
                    CFBoolean::new(true).as_ref(),
                    side.as_ref(),
                    CFBoolean::new(false).as_ref(),
                ],
            )
        };
        let options = Some(options.as_opaque());
        let solid = (opacity == Opacity::Ignored)
            .then(|| without_opacity(&*unsafe { self.source.image_at_index(0, options) }?))
            .flatten();
        let image = solid.or_else(|| unsafe { self.source.thumbnail_at_index(0, options) })?;
        let space = srgb()?;
        let without_profile = CGImage::new_copy_with_color_space(Some(&image), Some(&space));
        Some(without_profile.unwrap_or(image))
    }
}

fn is_cut_png(data: &[u8]) -> bool {
    let Some(mut rest) = data.strip_prefix(PNG_START) else {
        return false;
    };
    loop {
        let Some((length, after)) = rest.split_first_chunk() else {
            return true;
        };
        if after.starts_with(PNG_END) {
            return false;
        }
        let name_and_check = PNG_END.len() + size_of::<u32>();
        let next = (u32::from_be_bytes(*length) as usize).saturating_add(name_and_check);
        let Some(after) = after.get(next..) else {
            return true;
        };
        rest = after;
    }
}

#[expect(
    unsafe_code,
    reason = "the new image reads the same pixels in the same shape, and only stops looking at the opacity"
)]
fn without_opacity(image: &CGImage) -> Option<CFRetained<CGImage>> {
    let image = Some(image);
    let skipped = match CGImage::alpha_info(image) {
        CGImageAlphaInfo::Last => CGImageAlphaInfo::NoneSkipLast,
        CGImageAlphaInfo::First => CGImageAlphaInfo::NoneSkipFirst,
        _ => return None,
    };
    let (height, row) = (CGImage::height(image), CGImage::bytes_per_row(image));
    if row.checked_mul(height)? > LARGEST_WHOLE_IMAGE {
        return None;
    }
    let kept = CGImage::bitmap_info(image).0 & !CGBitmapInfo::AlphaInfoMask.0;
    unsafe {
        CGImage::new(
            CGImage::width(image),
            height,
            CGImage::bits_per_component(image),
            CGImage::bits_per_pixel(image),
            row,
            CGImage::color_space(image).as_deref(),
            CGBitmapInfo(kept | skipped.0),
            CGImage::data_provider(image).as_deref(),
            ptr::null(),
            true,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}

fn reduced(image: &CGImage, largest: usize) -> (usize, usize) {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let longest = width.max(height).max(1);
    let side = |length: usize| {
        if longest > largest {
            (length * largest / longest).max(1)
        } else {
            length
        }
    };
    (side(width), side(height))
}

#[expect(
    unsafe_code,
    reason = "the name of the color space is a constant of macOS"
)]
fn srgb() -> Option<CFRetained<CGColorSpace>> {
    CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
}

impl Pixels {
    fn new(gpu: &Gpu, width: usize, height: usize) -> Option<Self> {
        let row = (width * BYTES_PER_PIXEL).next_multiple_of(ROW_STEP);
        let memory = gpu.device.newBufferWithLength_options(
            row * height.max(1),
            MTLResourceOptions::StorageModeShared,
        )?;
        Some(Self {
            memory,
            width,
            height,
            row,
        })
    }

    #[expect(
        unsafe_code,
        reason = "the canvas has `row * height` bytes, starts empty, and is gone before the memory is used again"
    )]
    fn draw(&self, image: &CGImage) -> Option<()> {
        let context = unsafe {
            CGBitmapContextCreate(
                self.memory.contents().as_ptr(),
                self.width,
                self.height,
                8,
                self.row,
                Some(&*srgb()?),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }?;
        let whole = CGRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(self.width as f64, self.height as f64),
        );
        CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::High);
        CGContext::draw_image(Some(&context), whole, Some(image));
        Some(())
    }

    #[expect(
        unsafe_code,
        reason = "the copy has the size of the texture and of the memory, both made here"
    )]
    fn upload(&self, gpu: &Gpu) -> Option<Object<dyn MTLTexture>> {
        let size = MTLSize {
            width: self.width,
            height: self.height,
            depth: 1,
        };
        let description = MTLTextureDescriptor::new();
        let levels = self.width.max(self.height).checked_ilog2()? as usize + 1;
        unsafe {
            description.setWidth(size.width);
            description.setHeight(size.height);
            description.setMipmapLevelCount(levels);
        }
        description.setPixelFormat(MTLPixelFormat::RGBA8Unorm);
        description.setStorageMode(MTLStorageMode::Private);
        description.setUsage(MTLTextureUsage::ShaderRead);
        let texture = gpu.device.newTextureWithDescriptor(&description)?;
        let work = gpu.queue.commandBuffer()?;
        let copy = work.blitCommandEncoder()?;
        let memory: &ProtocolObject<dyn MTLBuffer> = &self.memory;
        unsafe {
            copy.copyFromBuffer_sourceOffset_sourceBytesPerRow_sourceBytesPerImage_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
                memory, 0, self.row, self.row * self.height, size, &texture, 0, 0,
                MTLOrigin { x: 0, y: 0, z: 0 },
            );
        }
        if levels > 1 {
            copy.generateMipmapsForTexture(&texture);
        }
        copy.endEncoding();
        work.commit();
        Some(texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_textures_share_the_room_of_thirty_two() {
        let sides = [0, 1, 32, 33, 128, 129, usize::MAX].map(largest_side);
        assert_eq!(sides, [1024, 1024, 1024, 512, 512, 256, 1]);
    }
}

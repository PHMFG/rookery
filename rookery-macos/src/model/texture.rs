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

const SIDE: usize = 1024;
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

pub(super) fn read(gpu: &Gpu, data: &[u8], opacity: Opacity) -> Option<Object<dyn MTLTexture>> {
    let image = open(data, opacity)?;
    let (width, height) = reduced(&image);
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

#[expect(
    unsafe_code,
    reason = "the data outlives the image source, and the options have the types macOS documents"
)]
fn open(data: &[u8], opacity: Opacity) -> Option<CFRetained<CGImage>> {
    let length = isize::try_from(data.len()).ok()?;
    let data =
        unsafe { CFData::with_bytes_no_copy(None, data.as_ptr(), length, kCFAllocatorNull) }?;
    let source = unsafe { CGImageSource::with_data(&data, None) }?;
    let side = CFNumber::new_i32(SIDE as i32);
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
        .then(|| without_opacity(&*unsafe { source.image_at_index(0, options) }?))
        .flatten();
    let image = solid.or_else(|| unsafe { source.thumbnail_at_index(0, options) })?;
    let space = srgb()?;
    let without_profile = CGImage::new_copy_with_color_space(Some(&image), Some(&space));
    Some(without_profile.unwrap_or(image))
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

fn reduced(image: &CGImage) -> (usize, usize) {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let longest = width.max(height).max(1);
    let side = |length: usize| {
        if longest > SIDE {
            (length * SIDE / longest).max(1)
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

use std::ptr::{NonNull, null_mut};
use std::slice;

use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFType};
use objc2_core_video::{
    CVMetalTexture, CVMetalTextureCache, CVMetalTextureGetTexture, CVPixelBuffer,
    CVPixelBufferCreate, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
    CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVMetalTextureUsage,
    kCVPixelBufferIOSurfacePropertiesKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
    kCVReturnSuccess,
};
use objc2_metal::{
    MTLCommandBuffer, MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTexture, MTLTextureDescriptor,
    MTLTextureType, MTLTextureUsage,
};

use super::gpu::{CHROMA, DEPTH, Gpu, LUMA, Object, PICTURE, SAMPLES, missing};
use crate::{Bitmap, Failure};

const LARGEST_SIDE: u32 = 4096;
const FRAMES: usize = 3;

#[derive(Clone, Debug)]
pub struct ModelFrame(CFRetained<CVPixelBuffer>);

impl From<ModelFrame> for CFRetained<CVPixelBuffer> {
    fn from(frame: ModelFrame) -> Self {
        frame.0
    }
}

pub(super) struct Targets {
    pub samples: Object<dyn MTLTexture>,
    pub depth: Object<dyn MTLTexture>,
    pub picture: Object<dyn MTLTexture>,
    pub slots: Vec<Slot>,
    pub size: (u32, u32),
}

pub(super) struct Slot {
    pub frame: ModelFrame,
    pub luma: Object<dyn MTLTexture>,
    pub chroma: Object<dyn MTLTexture>,
    pub work: Option<Object<dyn MTLCommandBuffer>>,
    _planes: [CFRetained<CVMetalTexture>; 2],
}

impl Targets {
    pub fn fitting((width, height): (u32, u32)) -> (u32, u32) {
        let longest = width.max(height).max(LARGEST_SIDE);
        let side = |length: u32| {
            let reduced = f64::from(length) * f64::from(LARGEST_SIDE) / f64::from(longest);
            (reduced.round() as u32).max(2).next_multiple_of(2)
        };
        (side(width), side(height))
    }

    pub fn new(gpu: &Gpu, size: (u32, u32)) -> Result<Self, Failure> {
        let size = Self::fitting(size);
        let drawn = MTLTextureUsage::RenderTarget;
        let texture = |format, samples, storage, usage| {
            target(gpu, size, format, samples, storage, usage)
                .ok_or_else(|| missing("a place to draw"))
        };
        let cache = cache(gpu).ok_or_else(|| missing("a place for the frames"))?;
        let slots = (0..FRAMES)
            .map(|_| Slot::new(&cache, size).ok_or_else(|| missing("a frame")))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            samples: texture(PICTURE, SAMPLES, gpu.passing_storage, drawn)?,
            depth: texture(DEPTH, SAMPLES, gpu.passing_storage, drawn)?,
            picture: texture(
                PICTURE,
                1,
                MTLStorageMode::Private,
                drawn | MTLTextureUsage::ShaderRead,
            )?,
            slots,
            size,
        })
    }
}

#[expect(
    unsafe_code,
    reason = "the size and the samples are within what Metal accepts"
)]
fn target(
    gpu: &Gpu,
    (width, height): (u32, u32),
    format: MTLPixelFormat,
    samples: usize,
    storage: MTLStorageMode,
    usage: MTLTextureUsage,
) -> Option<Object<dyn MTLTexture>> {
    let description = MTLTextureDescriptor::new();
    unsafe {
        description.setWidth(width as usize);
        description.setHeight(height as usize);
        if samples > 1 {
            description.setTextureType(MTLTextureType::Type2DMultisample);
            description.setSampleCount(samples);
        }
    }
    description.setPixelFormat(format);
    description.setStorageMode(storage);
    description.setUsage(usage);
    gpu.device.newTextureWithDescriptor(&description)
}

#[expect(
    unsafe_code,
    reason = "macOS writes the new cache in the place given, and its owner becomes this function"
)]
fn cache(gpu: &Gpu) -> Option<CFRetained<CVMetalTextureCache>> {
    let mut cache = null_mut();
    unsafe {
        CVMetalTextureCache::create(None, None, &gpu.device, None, NonNull::from(&mut cache));
        NonNull::new(cache).map(|cache| CFRetained::from_raw(cache))
    }
}

impl Slot {
    #[expect(
        unsafe_code,
        reason = "macOS writes the new frame in the place given, and its owner becomes this function"
    )]
    fn new(cache: &CVMetalTextureCache, (width, height): (u32, u32)) -> Option<Self> {
        let nothing = CFDictionary::<CFType, CFType>::empty();
        let mut frame = null_mut();
        let frame = unsafe {
            let attributes =
                CFDictionary::from_slices(&[kCVPixelBufferIOSurfacePropertiesKey], &[&*nothing]);
            let result = CVPixelBufferCreate(
                None,
                width as usize,
                height as usize,
                kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
                Some(attributes.as_opaque()),
                NonNull::from(&mut frame),
            );
            if result != kCVReturnSuccess {
                return None;
            }
            CFRetained::from_raw(NonNull::new(frame)?)
        };
        let planes = [
            plane(cache, &frame, 0, LUMA, (width, height))?,
            plane(cache, &frame, 1, CHROMA, (width / 2, height / 2))?,
        ];
        Some(Self {
            luma: CVMetalTextureGetTexture(&planes[0])?,
            chroma: CVMetalTextureGetTexture(&planes[1])?,
            frame: ModelFrame(frame),
            work: None,
            _planes: planes,
        })
    }
}

#[expect(
    unsafe_code,
    reason = "the plane exists in this format of frame, with this size, and its owner becomes this function"
)]
fn plane(
    cache: &CVMetalTextureCache,
    frame: &CVPixelBuffer,
    number: usize,
    format: MTLPixelFormat,
    (width, height): (u32, u32),
) -> Option<CFRetained<CVMetalTexture>> {
    let usage = MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead;
    let usage = CFNumber::new_i64(i64::try_from(usage.0).ok()?);
    let mut plane = null_mut();
    unsafe {
        let options = CFDictionary::from_slices(&[kCVMetalTextureUsage], &[&*usage]);
        CVMetalTextureCache::create_texture_from_image(
            None,
            cache,
            frame,
            Some(options.as_opaque()),
            format,
            width as usize,
            height as usize,
            number,
            NonNull::from(&mut plane),
        );
        NonNull::new(plane).map(|plane| CFRetained::from_raw(plane))
    }
}

impl ModelFrame {
    pub fn dimensions(&self) -> (u32, u32) {
        let side = |pixels: usize| u32::try_from(pixels).unwrap_or(LARGEST_SIDE);
        (
            side(CVPixelBufferGetWidth(&self.0)),
            side(CVPixelBufferGetHeight(&self.0)),
        )
    }

    #[expect(
        unsafe_code,
        reason = "the frame stays locked while it is read, and each row is inside its plane"
    )]
    pub fn to_bitmap(&self) -> Option<Bitmap> {
        let frame = &*self.0;
        let (width, height) = (CVPixelBufferGetWidth(frame), CVPixelBufferGetHeight(frame));
        let only_reading = CVPixelBufferLockFlags::ReadOnly;
        let mut rgba = Vec::with_capacity(width * height * 4);
        unsafe {
            if CVPixelBufferLockBaseAddress(frame, only_reading) != kCVReturnSuccess {
                return None;
            }
            let plane = |number, rows| {
                let row = CVPixelBufferGetBytesPerRowOfPlane(frame, number);
                let start = NonNull::new(CVPixelBufferGetBaseAddressOfPlane(frame, number))?;
                Some((
                    slice::from_raw_parts(start.as_ptr().cast::<u8>(), row * rows),
                    row,
                ))
            };
            if let (Some((luma, row)), Some((chroma, chroma_row))) =
                (plane(0, height), plane(1, height / 2))
            {
                for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
                    let color = y / 2 * chroma_row + x / 2 * 2;
                    rgba.extend(to_rgba(luma[y * row + x], chroma[color], chroma[color + 1]));
                }
            }
            CVPixelBufferUnlockBaseAddress(frame, only_reading);
        }
        (!rgba.is_empty()).then_some(Bitmap {
            width: u32::try_from(width).ok()?,
            height: u32::try_from(height).ok()?,
            rgba,
        })
    }
}

fn to_rgba(luma: u8, blue: u8, red: u8) -> [u8; 4] {
    let [luma, blue, red] = [luma, blue, red].map(|value| f32::from(value) / 255.0);
    let (blue, red) = (blue - 0.5, red - 0.5);
    let to_byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [
        to_byte(luma + 1.402 * red),
        to_byte(luma - 0.344_14 * blue - 0.714_14 * red),
        to_byte(luma + 1.772 * blue),
        u8::MAX,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_larger_than_the_limit_keeps_its_shape() {
        for (area, drawn) in [
            ((0, 1), (2, 2)),
            ((801, 600), (802, 600)),
            ((4096, 4096), (4096, 4096)),
            ((5120, 2880), (4096, 2304)),
            ((6016, 3384), (4096, 2304)),
            ((1400, 5120), (1120, 4096)),
        ] {
            assert_eq!(Targets::fitting(area), drawn, "{area:?}");
        }
    }
}

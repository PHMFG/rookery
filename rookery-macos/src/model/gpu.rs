use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{
    MTLCommandQueue, MTLCompareFunction, MTLCreateSystemDefaultDevice, MTLDepthStencilDescriptor,
    MTLDepthStencilState, MTLDevice, MTLGPUFamily, MTLLibrary, MTLPixelFormat,
    MTLRenderPipelineDescriptor, MTLRenderPipelineState, MTLStorageMode,
};

use crate::Failure;

pub(super) const SAMPLES: usize = 4;
pub(super) const PICTURE: MTLPixelFormat = MTLPixelFormat::BGRA8Unorm;
pub(super) const DEPTH: MTLPixelFormat = MTLPixelFormat::Depth32Float;
pub(super) const LUMA: MTLPixelFormat = MTLPixelFormat::R8Unorm;
pub(super) const CHROMA: MTLPixelFormat = MTLPixelFormat::RG8Unorm;

pub(super) type Object<T> = Retained<ProtocolObject<T>>;

pub(super) struct Gpu {
    pub device: Object<dyn MTLDevice>,
    pub queue: Object<dyn MTLCommandQueue>,
    pub model: Object<dyn MTLRenderPipelineState>,
    pub luma: Object<dyn MTLRenderPipelineState>,
    pub chroma: Object<dyn MTLRenderPipelineState>,
    pub nearest_wins: Object<dyn MTLDepthStencilState>,
    pub passing_storage: MTLStorageMode,
}

pub(super) fn gpu() -> Result<&'static Gpu, Failure> {
    static GPU: OnceLock<Result<Gpu, Failure>> = OnceLock::new();
    GPU.get_or_init(Gpu::new).as_ref().map_err(Clone::clone)
}

pub(super) fn missing(what: &str) -> Failure {
    Failure::NotDrawable(format!("the graphics card did not give {what}"))
}

impl Gpu {
    fn new() -> Result<Self, Failure> {
        let device = MTLCreateSystemDefaultDevice().ok_or_else(|| missing("itself"))?;
        let source = NSString::from_str(include_str!("shader.metal"));
        let library = device
            .newLibraryWithSource_options_error(&source, None)
            .map_err(|error| Failure::NotDrawable(error.localizedDescription().to_string()))?;
        let pipeline = |corner, color, format, samples| {
            pipeline(&device, &library, [corner, color], format, samples)
        };
        let nearest = MTLDepthStencilDescriptor::new();
        nearest.setDepthCompareFunction(MTLCompareFunction::Less);
        nearest.setDepthWriteEnabled(true);
        Ok(Self {
            queue: device.newCommandQueue().ok_or_else(|| missing("a queue"))?,
            model: pipeline("model_vertex", "model_fragment", PICTURE, SAMPLES)?,
            luma: pipeline("whole_vertex", "luma_fragment", LUMA, 1)?,
            chroma: pipeline("whole_vertex", "chroma_fragment", CHROMA, 1)?,
            nearest_wins: device
                .newDepthStencilStateWithDescriptor(&nearest)
                .ok_or_else(|| missing("a depth test"))?,
            passing_storage: if device.supportsFamily(MTLGPUFamily::Apple2) {
                MTLStorageMode::Memoryless
            } else {
                MTLStorageMode::Private
            },
            device,
        })
    }
}

fn pipeline(
    device: &ProtocolObject<dyn MTLDevice>,
    library: &ProtocolObject<dyn MTLLibrary>,
    [corner, color]: [&str; 2],
    format: MTLPixelFormat,
    samples: usize,
) -> Result<Object<dyn MTLRenderPipelineState>, Failure> {
    let function = |name: &str| library.newFunctionWithName(&NSString::from_str(name));
    let description = MTLRenderPipelineDescriptor::new();
    description.setVertexFunction(function(corner).as_deref());
    description.setFragmentFunction(function(color).as_deref());
    description.setRasterSampleCount(samples);
    first_color(&description).setPixelFormat(format);
    if samples > 1 {
        description.setDepthAttachmentPixelFormat(DEPTH);
    }
    device
        .newRenderPipelineStateWithDescriptor_error(&description)
        .map_err(|error| Failure::NotDrawable(error.localizedDescription().to_string()))
}

#[expect(unsafe_code, reason = "every list of colors has a first place")]
fn first_color(
    description: &MTLRenderPipelineDescriptor,
) -> Retained<objc2_metal::MTLRenderPipelineColorAttachmentDescriptor> {
    unsafe { description.colorAttachments().objectAtIndexedSubscript(0) }
}

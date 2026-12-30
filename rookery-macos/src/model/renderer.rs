use std::ptr::NonNull;

use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLClearColor, MTLCommandBuffer, MTLCommandBufferStatus, MTLCommandEncoder, MTLCommandQueue,
    MTLIndexType, MTLLoadAction, MTLPrimitiveType, MTLRenderCommandEncoder,
    MTLRenderPassColorAttachmentDescriptor, MTLRenderPassDescriptor, MTLRenderPipelineState,
    MTLStoreAction, MTLTexture,
};

use super::gpu::{Gpu, gpu, missing};
use super::shape::Shape;
use super::targets::{ModelFrame, Targets};
use super::{ModelCamera, ModelMesh, ModelPart};
use crate::Failure;

type Scene = (ModelCamera, [u8; 3]);
type Work = ProtocolObject<dyn MTLCommandBuffer>;

pub struct ModelRenderer {
    gpu: &'static Gpu,
    shape: Shape,
    targets: Targets,
    next: usize,
    shown: Option<usize>,
    scene: Option<Scene>,
}

#[expect(
    unsafe_code,
    reason = "Metal lets another thread use its objects, and `&mut self` keeps them with one at a time"
)]
unsafe impl Send for ModelRenderer {}

impl ModelRenderer {
    pub fn prepare() -> Result<(), Failure> {
        autoreleasepool(|_| gpu().map(|_| ()))
    }

    pub fn new(
        mesh: &ModelMesh,
        size: (u32, u32),
        wanted: impl Fn() -> bool,
    ) -> Result<Self, Failure> {
        autoreleasepool(|_| {
            let gpu = gpu()?;
            Ok(Self {
                gpu,
                shape: Shape::new(gpu, mesh, &wanted)?,
                targets: Targets::new(gpu, size)?,
                next: 0,
                shown: None,
                scene: None,
            })
        })
    }

    pub fn resize(&mut self, size: (u32, u32)) -> Result<bool, Failure> {
        if Targets::fitting(size) == self.targets.size {
            return Ok(false);
        }
        self.targets = autoreleasepool(|_| Targets::new(self.gpu, size))?;
        (self.next, self.shown, self.scene) = (0, None, None);
        Ok(true)
    }

    pub fn frame(&mut self, camera: ModelCamera, background: [u8; 3]) -> Option<ModelFrame> {
        autoreleasepool(|_| {
            self.collect();
            let scene = (camera, background);
            let free = self.free_slot().filter(|_| self.scene != Some(scene));
            if free.is_some_and(|slot| self.draw(scene, slot).is_some()) {
                self.scene = Some(scene);
            }
            self.shown
                .map(|shown| self.targets.slots[shown].frame.clone())
        })
    }

    pub fn finished_frame(
        &mut self,
        camera: ModelCamera,
        background: [u8; 3],
    ) -> Result<ModelFrame, Failure> {
        for _ in 0..=self.targets.slots.len() {
            let frame = self.frame(camera, background);
            if self.scene == Some((camera, background)) && !self.is_drawing() {
                return frame.ok_or_else(|| missing("the frame"));
            }
            for slot in &self.targets.slots {
                if let Some(work) = &slot.work {
                    work.waitUntilCompleted();
                }
            }
        }
        Err(missing("the frame"))
    }

    pub fn is_drawing(&self) -> bool {
        self.targets.slots.iter().any(|slot| slot.work.is_some())
    }

    fn collect(&mut self) {
        let count = self.targets.slots.len();
        for number in (0..count).map(|step| (self.next + step) % count) {
            let slot = &mut self.targets.slots[number];
            let Some(status) = slot.work.as_ref().map(|work| work.status()) else {
                continue;
            };
            if status == MTLCommandBufferStatus::Completed {
                (slot.work, self.shown) = (None, Some(number));
            } else if status == MTLCommandBufferStatus::Error {
                (slot.work, self.scene) = (None, None);
            }
        }
    }

    fn free_slot(&self) -> Option<usize> {
        let count = self.targets.slots.len();
        (0..count)
            .map(|step| (self.next + step) % count)
            .find(|slot| self.targets.slots[*slot].work.is_none() && self.shown != Some(*slot))
    }

    fn draw(&mut self, (camera, background): Scene, number: usize) -> Option<()> {
        let work = self.gpu.queue.commandBuffer()?;
        self.draw_model(&work, &camera, background)?;
        let slot = &self.targets.slots[number];
        self.copy(&work, &slot.luma, &self.gpu.luma)?;
        self.copy(&work, &slot.chroma, &self.gpu.chroma)?;
        work.commit();
        self.targets.slots[number].work = Some(work);
        self.next = (number + 1) % self.targets.slots.len();
        Some(())
    }

    #[expect(
        unsafe_code,
        reason = "`Shape` checked that every triangle is inside the lists, and the values have the shape the shader declares"
    )]
    fn draw_model(&self, work: &Work, camera: &ModelCamera, background: [u8; 3]) -> Option<()> {
        let pass = MTLRenderPassDescriptor::new();
        let [red, green, blue] = background.map(|channel| f64::from(channel) / 255.0);
        let color = first_color(&pass);
        color.setTexture(Some(&self.targets.samples));
        color.setResolveTexture(Some(&self.targets.picture));
        color.setLoadAction(MTLLoadAction::Clear);
        color.setStoreAction(MTLStoreAction::MultisampleResolve);
        color.setClearColor(MTLClearColor {
            red,
            green,
            blue,
            alpha: 1.0,
        });
        let depth = pass.depthAttachment();
        depth.setTexture(Some(&self.targets.depth));
        depth.setLoadAction(MTLLoadAction::Clear);
        depth.setClearDepth(1.0);
        depth.setStoreAction(MTLStoreAction::DontCare);
        let encoder = work.renderCommandEncoderWithDescriptor(&pass)?;
        encoder.setRenderPipelineState(&self.gpu.model);
        encoder.setDepthStencilState(Some(&self.gpu.nearest_wins));
        unsafe {
            encoder.setVertexBuffer_offset_atIndex(Some(&self.shape.vertices), 0, 0);
            encoder.setVertexBytes_length_atIndex(
                NonNull::from(camera).cast(),
                size_of::<ModelCamera>(),
                1,
            );
        }
        for (part, texture) in &self.shape.parts {
            self.draw_part(&encoder, part, texture);
        }
        encoder.endEncoding();
        Some(())
    }

    #[expect(
        unsafe_code,
        reason = "`Shape` checked that the part is inside the list of triangles"
    )]
    fn draw_part(
        &self,
        encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
        part: &ModelPart,
        texture: &ProtocolObject<dyn MTLTexture>,
    ) {
        const CORNERS: usize = 3;
        const NOWHERE: f32 = -1.0;
        if part.triangles.is_empty() {
            return;
        }
        let hole_below = part.hole_below.unwrap_or(NOWHERE);
        unsafe {
            encoder.setFragmentBytes_length_atIndex(
                NonNull::from(&part.color).cast(),
                size_of_val(&part.color),
                0,
            );
            encoder.setFragmentTexture_atIndex(Some(texture), 0);
            encoder.setFragmentBytes_length_atIndex(
                NonNull::from(&hole_below).cast(),
                size_of_val(&hole_below),
                1,
            );
            encoder.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                MTLPrimitiveType::Triangle,
                part.triangles.len() * CORNERS,
                MTLIndexType::UInt32,
                &self.shape.triangles,
                part.triangles.start * CORNERS * size_of::<u32>(),
            );
        }
    }

    #[expect(
        unsafe_code,
        reason = "the shader makes the three corners by itself, and reads one texture"
    )]
    fn copy(
        &self,
        work: &Work,
        plane: &ProtocolObject<dyn MTLTexture>,
        pipeline: &ProtocolObject<dyn MTLRenderPipelineState>,
    ) -> Option<()> {
        let pass = MTLRenderPassDescriptor::new();
        let color = first_color(&pass);
        color.setTexture(Some(plane));
        color.setLoadAction(MTLLoadAction::DontCare);
        color.setStoreAction(MTLStoreAction::Store);
        let encoder = work.renderCommandEncoderWithDescriptor(&pass)?;
        encoder.setRenderPipelineState(pipeline);
        unsafe {
            encoder.setFragmentTexture_atIndex(Some(&self.targets.picture), 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 3);
        }
        encoder.endEncoding();
        Some(())
    }
}

#[expect(unsafe_code, reason = "every list of colors has a first place")]
fn first_color(pass: &MTLRenderPassDescriptor) -> Retained<MTLRenderPassColorAttachmentDescriptor> {
    unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use objc2_metal::MTLCommandBuffer;

    use super::ModelRenderer;
    use crate::block::Block;
    use crate::{ModelCamera, ModelMesh};

    #[test]
    fn errors_of_the_graphics_card_do_not_stop_the_next_frames() {
        let mesh = ModelMesh {
            vertices: Arc::new(Block::zeroed(1).unwrap()),
            triangles: Arc::new(Block::zeroed(1).unwrap()),
            parts: Vec::new(),
            textures: Vec::new(),
        };
        let camera = |step: u8| ModelCamera {
            place: [[f32::from(step); 4]; 3],
            turn: [[0.0; 4]; 3],
        };
        for errors in 1..=4 {
            let mut renderer = ModelRenderer::new(&mesh, (64, 64), || true).unwrap();
            renderer.finished_frame(camera(0), [0; 3]).unwrap();
            for error in 1..=errors {
                renderer.frame(camera(error), [0; 3]);
                for slot in &mut renderer.targets.slots {
                    if let Some(lost) = slot.work.take() {
                        lost.waitUntilCompleted();
                    }
                }
                renderer.scene = None;
            }
            let after = renderer.finished_frame(camera(9), [0; 3]);
            assert!(after.is_ok(), "{errors} errors: {after:?}");
        }
    }
}

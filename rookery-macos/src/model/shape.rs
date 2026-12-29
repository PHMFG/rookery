use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2_metal::{MTLBuffer, MTLDevice, MTLResourceOptions};

use super::gpu::{Gpu, Object, missing};
use super::{ModelMesh, ModelPart};
use crate::Failure;
use crate::block::{Block, Plain};

pub(super) struct Shape {
    pub vertices: Object<dyn MTLBuffer>,
    pub triangles: Object<dyn MTLBuffer>,
    pub parts: Vec<ModelPart>,
}

impl Shape {
    pub fn new(gpu: &Gpu, mesh: &ModelMesh, wanted: &dyn Fn() -> bool) -> Result<Self, Failure> {
        let last = mesh.triangles.iter().flatten().max();
        let vertices = mesh.vertices.len();
        let fits = |part: &ModelPart| {
            part.triangles.start <= part.triangles.end && part.triangles.end <= mesh.triangles.len()
        };
        if last.is_none_or(|last| *last as usize >= vertices) || !mesh.parts.iter().all(fits) {
            return Err(Failure::NotDrawable(
                "a triangle points outside the model".to_owned(),
            ));
        }
        if !wanted() {
            return Err(Failure::NotDrawable("it was given up".to_owned()));
        }
        Ok(Self {
            vertices: share(gpu, &mesh.vertices)?,
            triangles: share(gpu, &mesh.triangles)?,
            parts: mesh.parts.clone(),
        })
    }
}

#[expect(
    unsafe_code,
    reason = "the pages are whole, nobody writes to a shared block, and the buffer keeps it alive until the graphics card lets go"
)]
fn share<T: Plain>(gpu: &Gpu, block: &Arc<Block<T>>) -> Result<Object<dyn MTLBuffer>, Failure> {
    let (start, bytes) = block.pages();
    let owner = Arc::clone(block);
    let let_go = RcBlock::new(move |_: NonNull<c_void>, _: usize| {
        let _alive_until_here = &owner;
    });
    unsafe {
        gpu.device
            .newBufferWithBytesNoCopy_length_options_deallocator(
                start,
                bytes,
                MTLResourceOptions::StorageModeShared,
                Some(&let_go),
            )
    }
    .ok_or_else(|| missing("memory for the model"))
}

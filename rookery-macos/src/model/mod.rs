mod gpu;
mod renderer;
mod shape;
mod targets;

use std::ops::Range;
use std::sync::Arc;

use crate::block::{Block, ModelVertex};

pub use renderer::ModelRenderer;
pub use targets::ModelFrame;

pub struct ModelMesh {
    pub vertices: Arc<Block<ModelVertex>>,
    pub triangles: Arc<Block<[u32; 3]>>,
    pub parts: Vec<ModelPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelPart {
    pub triangles: Range<usize>,
    pub color: [f32; 4],
    pub hole_below: Option<f32>,
}

pub type CameraRow = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct ModelCamera {
    pub place: [CameraRow; 3],
    pub turn: [CameraRow; 3],
}

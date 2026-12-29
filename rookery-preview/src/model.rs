use std::ops::Range;
use std::path::Path;

use image::RgbaImage;
use rookery_macos::{Block, ModelVertex};

use crate::bytes::Bytes;
use crate::preview::LARGEST_DRAWING;
use crate::{Failure, gltf};

pub(crate) type Wanted<'a> = &'a dyn Fn() -> bool;

pub struct Model {
    pub(crate) vertices: Block<ModelVertex>,
    pub(crate) triangles: Block<[u32; 3]>,
    pub(crate) parts: Vec<Part>,
    pub(crate) finishes: Vec<Finish>,
    pub(crate) textures: Vec<Option<Bytes>>,
}

pub(crate) struct Part {
    pub triangles: Range<usize>,
    pub finish: Option<usize>,
}

pub(crate) struct Finish {
    pub color: [f32; 4],
    pub texture: Option<usize>,
    pub hole_below: Option<f32>,
}

impl Model {
    pub fn open(path: &Path, wanted: impl Fn() -> bool) -> Result<Self, Failure> {
        rookery_report::catch_panic(|| gltf::read(path, &wanted))
            .flatten()
            .ok_or(Failure::NoPreview)
    }

    pub fn draw(&self, side: u32) -> Result<RgbaImage, Failure> {
        if side == 0 {
            return Err(Failure::NoPreview);
        }
        rookery_report::catch_panic(|| self.paint(side.min(LARGEST_DRAWING)))
            .flatten()
            .ok_or(Failure::NoPreview)
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }
}

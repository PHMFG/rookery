use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use image::RgbaImage;
use rookery_macos::{Block, ModelMesh, ModelPart, ModelVertex};

use crate::bytes::Bytes;
use crate::mesh::GRAY;
use crate::preview::LARGEST_DRAWING;
use crate::{Failure, ModelStand, ball, gltf};

pub(crate) type Wanted<'a> = &'a dyn Fn() -> bool;

pub struct Model {
    pub(crate) vertices: Arc<Block<ModelVertex>>,
    pub(crate) triangles: Arc<Block<[u32; 3]>>,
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

    pub fn from_texture(path: &Path, wanted: impl Fn() -> bool) -> Result<Self, Failure> {
        Bytes::read(path, &wanted)
            .filter(|data| rookery_macos::is_whole_image(data))
            .and_then(ball::with_texture)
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

    pub fn stand(&self) -> Result<ModelStand, Failure> {
        ModelStand::new(self).ok_or(Failure::NoPreview)
    }

    pub fn mesh(&self) -> ModelMesh<'_> {
        let part = |part: &Part| {
            let finish = part.finish.and_then(|number| self.finishes.get(number));
            let [red, green, blue] = GRAY;
            ModelPart {
                triangles: part.triangles.clone(),
                color: finish.map_or([red, green, blue, 1.0], |finish| finish.color),
                texture: finish.and_then(|finish| finish.texture),
                hole_below: finish.and_then(|finish| finish.hole_below),
            }
        };
        ModelMesh {
            vertices: Arc::clone(&self.vertices),
            triangles: Arc::clone(&self.triangles),
            parts: self.parts.iter().map(part).collect(),
            textures: self.textures.iter().map(Option::as_deref).collect(),
        }
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }
}

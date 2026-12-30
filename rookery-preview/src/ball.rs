use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use rookery_macos::{Block, ModelVertex};

use crate::bytes::Bytes;
use crate::gltf::HALF_OPAQUE;
use crate::model::{Finish, Model, Part};

const ROWS: usize = 48;
const COLUMNS: usize = 96;
const TIMES_AROUND: f32 = 2.0;

pub(crate) fn with_texture(texture: Bytes) -> Option<Model> {
    let mut vertices = Block::zeroed((ROWS + 1) * (COLUMNS + 1))?;
    for (number, vertex) in vertices.iter_mut().enumerate() {
        let down = (number / (COLUMNS + 1)) as f32 / ROWS as f32;
        let around = (number % (COLUMNS + 1)) as f32 / COLUMNS as f32;
        let ((from_axis, height), (sin, cos)) = ((down * PI).sin_cos(), (around * TAU).sin_cos());
        let place = [-from_axis * cos, height, from_axis * sin];
        *vertex = ModelVertex {
            position: place,
            normal: place,
            uv: [around * TIMES_AROUND, down],
            color: [1.0; 3],
        };
    }
    let mut triangles = Block::zeroed(2 * ROWS * COLUMNS)?;
    for (number, pair) in triangles.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let first = number / COLUMNS * (COLUMNS + 1) + number % COLUMNS;
        let [a, b] = [first, first + COLUMNS + 1].map(|corner| corner as u32);
        *pair = [[a, b, a + 1], [a + 1, b, b + 1]];
    }
    Some(Model {
        parts: vec![Part {
            triangles: 0..triangles.len(),
            finish: Some(0),
        }],
        vertices: Arc::new(vertices),
        triangles: Arc::new(triangles),
        finishes: vec![Finish {
            color: [1.0; 4],
            texture: Some(0),
            hole_below: Some(HALF_OPAQUE),
        }],
        textures: vec![Some(texture)],
    })
}

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use image::{Rgba, RgbaImage};
use rookery_macos::{Block, ModelVertex};

use crate::matrix::{Matrix, cross, unit_vector};
use crate::model::Model;
use crate::texture::open_texture;

pub(crate) const YAW: f32 = -0.6;
pub(crate) const PITCH: f32 = 0.35;
pub(crate) const FILL_RATIO: f32 = 0.94;
const SAMPLES_PER_PIXEL: u32 = 2;
const AMBIENT_LIGHT: f32 = 0.6;
const MAIN_LIGHT: f32 = 0.7;
const LIGHT_DIRECTION: [f32; 3] = [-0.4, 0.65, 0.65];
pub(crate) const GRAY: [f32; 3] = [0.6; 3];
const NO_NORMAL: [f32; 3] = [0.0; 3];

struct Surface {
    color: [f32; 4],
    texture: Option<Rc<RgbaImage>>,
    hole_below: Option<f32>,
}

struct Triangle<'a> {
    vertices: [&'a ModelVertex; 3],
    viewed: [[f32; 3]; 3],
}

impl Model {
    pub(crate) fn paint(&self, side: u32) -> Option<RgbaImage> {
        let camera = Matrix::camera(YAW, PITCH);
        let mut viewed = Block::zeroed(self.vertices.len())?;
        for (viewed, vertex) in viewed.iter_mut().zip(self.vertices.iter()) {
            *viewed = camera.point(vertex.position);
        }
        let framing = Framing::around(self, &viewed, side * SAMPLES_PER_PIXEL)?;
        let mut canvas = Canvas::new(framing.width, framing.height)?;
        let surfaces = self.surfaces();
        for part in &self.parts {
            let surface = part
                .finish
                .and_then(|number| surfaces.get(number)?.as_ref());
            for corners in self.triangles.get(part.triangles.clone())? {
                let corners = corners.map(|corner| corner as usize);
                let triangle = Triangle {
                    vertices: corners.map(|corner| &self.vertices[corner]),
                    viewed: corners.map(|corner| viewed[corner]),
                };
                triangle.paint(surface, camera, &framing, &mut canvas);
            }
        }
        Some(canvas.downsample())
    }

    fn surfaces(&self) -> Vec<Option<Surface>> {
        let used: BTreeSet<usize> = self.parts.iter().filter_map(|part| part.finish).collect();
        let mut opened: BTreeMap<usize, Option<Rc<RgbaImage>>> = BTreeMap::new();
        let mut texture = |number: usize| {
            opened
                .entry(number)
                .or_insert_with(|| open_texture(self.textures.get(number)?.as_ref()?).map(Rc::new))
                .clone()
        };
        self.finishes
            .iter()
            .enumerate()
            .map(|(number, finish)| {
                used.contains(&number).then(|| Surface {
                    color: finish.color,
                    texture: finish.texture.and_then(&mut texture),
                    hole_below: finish.hole_below,
                })
            })
            .collect()
    }
}

impl Triangle<'_> {
    fn paint(
        &self,
        surface: Option<&Surface>,
        camera: Matrix,
        framing: &Framing,
        canvas: &mut Canvas,
    ) {
        let points = self.viewed.map(|point| framing.on_canvas(point));
        let [a, b, c] = points;
        let area = edge_function(a, b, c);
        let Some(face) = unit_vector(cross(
            minus(self.viewed[1], self.viewed[0]),
            minus(self.viewed[2], self.viewed[0]),
        )) else {
            return;
        };
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let normals = self.vertices.map(|vertex| {
            if vertex.normal == NO_NORMAL {
                face
            } else {
                camera.direction(vertex.normal)
            }
        });
        let (columns, rows) = canvas.covered_ranges(points);
        for y in rows {
            for x in columns.clone() {
                let here = [x as f32 + 0.5, y as f32 + 0.5, 0.0];
                let weights = [
                    edge_function(b, c, here) / area,
                    edge_function(c, a, here) / area,
                    edge_function(a, b, here) / area,
                ];
                if weights.iter().any(|weight| *weight < 0.0) {
                    continue;
                }
                let depth = blend(weights, points.map(|[_, _, z]| [z]))[0];
                if depth <= canvas.depth_at(x, y) {
                    continue;
                }
                let Some(color) = surface_color(surface, weights, self.vertices) else {
                    continue;
                };
                canvas.put(x, y, depth, shade(color, blend(weights, normals)));
            }
        }
    }
}

struct Framing {
    corner: [f32; 2],
    scale: f32,
    width: u32,
    height: u32,
}

impl Framing {
    fn around(model: &Model, viewed: &[[f32; 3]], side: u32) -> Option<Self> {
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for corner in model.triangles.iter().flatten() {
            let point = viewed[*corner as usize];
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let size = [max[0] - min[0], max[1] - min[1]];
        let longest = size[0].max(size[1]);
        if !longest.is_finite() || longest <= 0.0 {
            return None;
        }
        let scale = side as f32 * FILL_RATIO / longest;
        let margin = side as f32 * (1.0 - FILL_RATIO);
        let in_samples = |length: f32| ((length * scale + margin) as u32).clamp(1, side);
        let (width, height) = (in_samples(size[0]), in_samples(size[1]));
        Some(Self {
            corner: [
                min[0] - (width as f32 / scale - size[0]) / 2.0,
                max[1] + (height as f32 / scale - size[1]) / 2.0,
            ],
            scale,
            width,
            height,
        })
    }

    fn on_canvas(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        [
            (x - self.corner[0]) * self.scale,
            (self.corner[1] - y) * self.scale,
            z,
        ]
    }
}

struct Canvas {
    width: u32,
    height: u32,
    colors: Block<[u8; 3]>,
    depths: Block<f32>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Option<Self> {
        let pixel_count = width as usize * height as usize;
        let mut depths = Block::zeroed(pixel_count)?;
        depths.fill(f32::NEG_INFINITY);
        Some(Self {
            width,
            height,
            colors: Block::zeroed(pixel_count)?,
            depths,
        })
    }

    fn covered_ranges(
        &self,
        points: [[f32; 3]; 3],
    ) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
        let span = |axis: usize, end: u32| {
            let values = points.map(|point| point[axis]);
            let min = values.into_iter().fold(f32::MAX, f32::min).max(0.0);
            let max = values.into_iter().fold(0.0, f32::max);
            min as u32..(max.ceil() as u32).min(end)
        };
        (span(0, self.width), span(1, self.height))
    }

    const fn index_of(&self, x: u32, y: u32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    fn depth_at(&self, x: u32, y: u32) -> f32 {
        self.depths[self.index_of(x, y)]
    }

    fn put(&mut self, x: u32, y: u32, depth: f32, color: [u8; 3]) {
        let index = self.index_of(x, y);
        self.depths[index] = depth;
        self.colors[index] = color;
    }

    fn downsample(&self) -> RgbaImage {
        let side = SAMPLES_PER_PIXEL;
        let (width, height) = ((self.width / side).max(1), (self.height / side).max(1));
        RgbaImage::from_fn(width, height, |x, y| {
            let (mut sum, mut filled) = ([0_u32; 3], 0);
            for (dx, dy) in (0..side).flat_map(|dx| (0..side).map(move |dy| (dx, dy))) {
                let (x, y) = (x * side + dx, y * side + dy);
                if x >= self.width || y >= self.height || self.depth_at(x, y).is_infinite() {
                    continue;
                }
                let color = self.colors[self.index_of(x, y)];
                for (channel, value) in sum.iter_mut().zip(color) {
                    *channel += u32::from(value);
                }
                filled += 1;
            }
            let [red, green, blue] = sum.map(|channel| (channel / filled.max(1)) as u8);
            let opacity = (filled * u32::from(u8::MAX) / (side * side)) as u8;
            Rgba([red, green, blue, opacity])
        })
    }
}

fn surface_color(
    surface: Option<&Surface>,
    weights: [f32; 3],
    vertices: [&ModelVertex; 3],
) -> Option<[f32; 3]> {
    let vertex_color = blend(weights, vertices.map(|vertex| vertex.color));
    let Some(surface) = surface else {
        return Some(times(vertex_color, GRAY));
    };
    let [red, green, blue, mut opacity] = surface.color;
    let mut color = times(vertex_color, [red, green, blue]);
    if let Some(texture) = &surface.texture {
        let uv = blend(weights, vertices.map(|vertex| vertex.uv));
        let [r, g, b, a] = texel(texture, uv);
        color = times(
            color,
            [r, g, b].map(|channel| linear(f32::from(channel) / 255.0)),
        );
        opacity *= f32::from(a) / 255.0;
    }
    surface
        .hole_below
        .is_none_or(|limit| opacity >= limit)
        .then_some(color)
}

fn texel(texture: &RgbaImage, [u, v]: [f32; 2]) -> [u8; 4] {
    let wrap = |value: f32, end: u32| {
        let value = if value.is_finite() {
            value.rem_euclid(1.0)
        } else {
            0.0
        };
        ((value * end as f32) as u32).min(end - 1)
    };
    texture
        .get_pixel(wrap(u, texture.width()), wrap(v, texture.height()))
        .0
}

fn shade(color: [f32; 3], normal: [f32; 3]) -> [u8; 3] {
    let normal = unit_vector(normal).unwrap_or([0.0, 0.0, 1.0]);
    let turned = if normal[2] < 0.0 {
        normal.map(|value| -value)
    } else {
        normal
    };
    let light = unit_vector(LIGHT_DIRECTION).unwrap_or([0.0, 0.0, 1.0]);
    let facing: f32 = turned.iter().zip(light).map(|(a, b)| a * b).sum();
    let brightness = AMBIENT_LIGHT + MAIN_LIGHT * facing.max(0.0);
    color.map(|channel| (to_srgb(channel * brightness) * 255.0).round() as u8)
}

fn linear(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

fn blend<const N: usize>(weights: [f32; 3], values: [[f32; N]; 3]) -> [f32; N] {
    let mut sum = [0.0; N];
    for (weight, value) in weights.into_iter().zip(values) {
        for (total, part) in sum.iter_mut().zip(value) {
            *total += weight * part;
        }
    }
    sum
}

fn times(one: [f32; 3], other: [f32; 3]) -> [f32; 3] {
    [one[0] * other[0], one[1] * other[1], one[2] * other[2]]
}

fn minus(one: [f32; 3], other: [f32; 3]) -> [f32; 3] {
    [one[0] - other[0], one[1] - other[1], one[2] - other[2]]
}

fn edge_function(a: [f32; 3], b: [f32; 3], point: [f32; 3]) -> f32 {
    (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
}

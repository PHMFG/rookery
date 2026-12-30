use std::path::Path;
use std::sync::Arc;

use rookery_macos::{Block, ModelVertex};
use serde_json::Value;

use crate::accessor::{Accessor, index, size};
use crate::bytes::Bytes;
use crate::matrix::{Matrix, unit_vector};
use crate::model::{Finish, Model, Part, Wanted};

const FILE_HEADER: usize = 12;
const CHUNK_HEADER: usize = 8;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BINARY_CHUNK: u32 = 0x004E_4942;
const MAX_DEPTH: usize = 64;
const MAX_VISITS: usize = 1_000_000;
const MAX_TRIANGLES: usize = 6_000_000;
const CORNERS: usize = 3;
const ROWS_BETWEEN_QUESTIONS: usize = 4_096;
pub(crate) const HALF_OPAQUE: f32 = 0.5;
const COMPRESSIONS: [&str; 2] = ["KHR_draco_mesh_compression", "EXT_meshopt_compression"];
const TRIANGLE_STRIP: u64 = 5;
const TRIANGLE_FAN: u64 = 6;
const TRIANGLES: u64 = 4;

pub(crate) fn read(path: &Path, wanted: Wanted) -> Option<Model> {
    let data = Bytes::read(path, wanted)?;
    let (text, binary) = split_chunks(&data)?;
    let description: Value = serde_json::from_slice(&text).ok()?;
    let required = description["extensionsRequired"].as_array();
    let compressed = required.is_some_and(|names| {
        names
            .iter()
            .filter_map(Value::as_str)
            .any(|name| COMPRESSIONS.contains(&name))
    });
    if compressed {
        return None;
    }
    Document::new(&description, binary, wanted)?.build()
}

fn split_chunks(data: &Bytes) -> Option<(Bytes, Option<Bytes>)> {
    if !data.starts_with(b"glTF") {
        return Some((data.clone(), None));
    }
    let (mut text, mut binary) = (None, None);
    let mut rest = data.from(FILE_HEADER)?;
    while rest.len() >= CHUNK_HEADER {
        let size = usize::try_from(whole(rest.get(..4)?)?).ok()?;
        let chunk = rest.part(CHUNK_HEADER, size)?;
        match whole(rest.get(4..CHUNK_HEADER)?)? {
            JSON_CHUNK => text = Some(chunk),
            BINARY_CHUNK => binary = Some(chunk),
            _ => {}
        }
        rest = rest.from(CHUNK_HEADER + size)?;
    }
    Some((text?, binary))
}

fn whole(bytes: &[u8]) -> Option<u32> {
    bytes.try_into().ok().map(u32::from_le_bytes)
}

struct Document<'a> {
    description: &'a Value,
    buffers: Vec<Bytes>,
    wanted: Wanted<'a>,
}

struct Primitive<'a> {
    part: &'a Value,
    transform: Matrix,
    positions: Accessor,
    indices: Option<Accessor>,
    order: Order,
}

#[derive(Default)]
struct Plan<'a> {
    primitives: Vec<Primitive<'a>>,
    visits: usize,
    parts: usize,
    vertices: usize,
    triangles: usize,
}

impl<'a> Document<'a> {
    fn new(description: &'a Value, binary: Option<Bytes>, wanted: Wanted<'a>) -> Option<Self> {
        let mut buffers = Vec::new();
        for buffer in description["buffers"].as_array()? {
            buffers.push(match buffer["uri"].as_str() {
                Some(uri) => Bytes::from_data_uri(uri)?,
                None => binary.clone()?,
            });
        }
        Some(Self {
            description,
            buffers,
            wanted,
        })
    }

    fn build(&self) -> Option<Model> {
        let scene = self.description["scene"].as_u64().unwrap_or(0);
        let roots = &self.description["scenes"][usize::try_from(scene).ok()?]["nodes"];
        let mut plan = Plan::default();
        for root in roots.as_array()? {
            self.visit(root, Matrix::IDENTITY, 0, &mut plan)?;
        }
        if plan.triangles == 0 {
            return None;
        }
        let mut vertices = Block::zeroed(plan.vertices)?;
        let mut triangles = Block::zeroed(plan.triangles)?;
        let mut parts = Vec::with_capacity(plan.primitives.len());
        let (mut first_vertex, mut first_triangle) = (0, 0);
        for primitive in &plan.primitives {
            let next_vertex = first_vertex + primitive.vertices();
            let next_triangle = first_triangle + primitive.triangles();
            let range = first_triangle..next_triangle;
            self.fill_vertices(primitive, vertices.get_mut(first_vertex..next_vertex)?)?;
            let first = u32::try_from(first_vertex).ok()?;
            self.fill_triangles(primitive, first, triangles.get_mut(range.clone())?)?;
            parts.push(Part {
                triangles: range,
                finish: primitive.part.get("material").and_then(index),
            });
            (first_vertex, first_triangle) = (next_vertex, next_triangle);
        }
        Some(Model {
            vertices: Arc::new(vertices),
            triangles: Arc::new(triangles),
            parts,
            finishes: self.finishes(),
            textures: self.textures(),
        })
    }

    fn visit(
        &self,
        number: &Value,
        parent_transform: Matrix,
        depth: usize,
        plan: &mut Plan<'a>,
    ) -> Option<()> {
        plan.visits += 1;
        if depth > MAX_DEPTH || plan.visits > MAX_VISITS {
            return None;
        }
        let node = self.description["nodes"].get(index(number)?)?;
        let transform = parent_transform.times(node_transform(node));
        if let Some(mesh_index) = node.get("mesh") {
            let skinned = node.get("skin").is_some();
            let transform = if skinned { Matrix::IDENTITY } else { transform };
            let parts = &self.description["meshes"][index(mesh_index)?]["primitives"];
            for part in parts.as_array()? {
                self.plan_primitive(part, transform, plan)?;
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            self.visit(child, transform, depth + 1, plan)?;
        }
        Some(())
    }

    fn plan_primitive(
        &self,
        part: &'a Value,
        transform: Matrix,
        plan: &mut Plan<'a>,
    ) -> Option<()> {
        self.ask(plan.parts)?;
        plan.parts += 1;
        let positions = self.accessor(part["attributes"].get("POSITION")?)?;
        let indices = match part.get("indices") {
            Some(indices) => Some(self.accessor(indices)?),
            None => None,
        };
        let primitive = Primitive {
            part,
            transform,
            positions,
            indices,
            order: Order::from_mode(part["mode"].as_u64().unwrap_or(TRIANGLES)),
        };
        if primitive.triangles() == 0 {
            return Some(());
        }
        plan.vertices += primitive.vertices();
        plan.triangles += primitive.triangles();
        plan.primitives.push(primitive);
        (plan.triangles <= MAX_TRIANGLES).then_some(())
    }

    fn fill_vertices(&self, primitive: &Primitive, vertices: &mut [ModelVertex]) -> Option<()> {
        let read = |name: &str| self.accessor(primitive.part["attributes"].get(name)?);
        let (normals, uvs, colors) = (read("NORMAL"), read("TEXCOORD_0"), read("COLOR_0"));
        for (number, vertex) in vertices.iter_mut().enumerate() {
            self.ask(number)?;
            let row = primitive.row_of(number)?;
            *vertex = ModelVertex {
                position: primitive.transform.point(primitive.positions.row(row)?),
                normal: normals
                    .as_ref()
                    .and_then(|normals| normals.row(row))
                    .and_then(|normal| unit_vector(primitive.transform.direction(normal)))
                    .unwrap_or_default(),
                uv: uvs
                    .as_ref()
                    .and_then(|uvs| uvs.row(row))
                    .unwrap_or_default(),
                color: colors
                    .as_ref()
                    .and_then(|colors| colors.row(row))
                    .unwrap_or([1.0; 3]),
            };
        }
        Some(())
    }

    fn fill_triangles(
        &self,
        primitive: &Primitive,
        first: u32,
        triangles: &mut [[u32; 3]],
    ) -> Option<()> {
        let vertices = u32::try_from(primitive.vertices()).ok()?;
        for (number, triangle) in triangles.iter_mut().enumerate() {
            self.ask(number)?;
            for (side, corner) in triangle.iter_mut().enumerate() {
                let vertex = if primitive.has_a_vertex_for_each_corner() {
                    u32::try_from(CORNERS * number + side).ok()?
                } else {
                    primitive.row_at(number, side)?
                };
                *corner = (vertex < vertices).then(|| first + vertex)?;
            }
        }
        Some(())
    }

    fn ask(&self, row: usize) -> Option<()> {
        (!row.is_multiple_of(ROWS_BETWEEN_QUESTIONS) || (self.wanted)()).then_some(())
    }

    fn finishes(&self) -> Vec<Finish> {
        self.description["materials"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|material| {
                let base = &material["pbrMetallicRoughness"];
                let factor = base["baseColorFactor"].as_array();
                let channel = |channel: usize| {
                    factor
                        .and_then(|factor| factor.get(channel)?.as_f64())
                        .map_or(1.0, |value| value as f32)
                };
                Finish {
                    color: [0, 1, 2, 3].map(channel),
                    texture: index(&base["baseColorTexture"]["index"]),
                    hole_below: hole_below(material),
                }
            })
            .collect()
    }

    fn textures(&self) -> Vec<Option<Bytes>> {
        self.description["textures"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|texture| self.texture(texture))
            .collect()
    }

    fn texture(&self, texture: &Value) -> Option<Bytes> {
        let webp_source = &texture["extensions"]["EXT_texture_webp"]["source"];
        let number = index(webp_source).or_else(|| index(&texture["source"]))?;
        let image = &self.description["images"][number];
        match image["uri"].as_str() {
            Some(uri) => Bytes::from_data_uri(uri),
            None => self.view_bytes(&image["bufferView"]),
        }
    }

    fn view_bytes(&self, view: &Value) -> Option<Bytes> {
        let view = self.description["bufferViews"].get(index(view)?)?;
        let buffer = self.buffers.get(index(&view["buffer"])?)?;
        buffer.part(size(&view["byteOffset"]), size(&view["byteLength"]))
    }

    fn accessor(&self, accessor: &Value) -> Option<Accessor> {
        let accessor = self.description["accessors"].get(index(accessor)?)?;
        let view = &accessor["bufferView"];
        let bytes = self.view_bytes(view)?;
        Accessor::new(
            accessor,
            &self.description["bufferViews"][index(view)?],
            &bytes,
        )
    }
}

impl Primitive<'_> {
    fn triangles(&self) -> usize {
        let corners = self
            .indices
            .as_ref()
            .map_or_else(|| self.positions.rows(), Accessor::rows);
        self.order.triangles(corners)
    }

    fn vertices(&self) -> usize {
        self.positions.rows().min(CORNERS * self.triangles())
    }

    fn has_a_vertex_for_each_corner(&self) -> bool {
        self.vertices() < self.positions.rows()
    }

    fn row_of(&self, vertex: usize) -> Option<usize> {
        if self.has_a_vertex_for_each_corner() {
            let row = self.row_at(vertex / CORNERS, vertex % CORNERS)?;
            usize::try_from(row).ok()
        } else {
            Some(vertex)
        }
    }

    fn row_at(&self, triangle: usize, corner: usize) -> Option<u32> {
        let place = self.order.corners(triangle)[corner];
        match &self.indices {
            Some(indices) => indices.index(place),
            None => u32::try_from(place).ok(),
        }
    }
}

#[derive(Clone, Copy)]
enum Order {
    Apart,
    Strip,
    Fan,
    NoTriangles,
}

impl Order {
    const fn from_mode(mode: u64) -> Self {
        match mode {
            TRIANGLES => Self::Apart,
            TRIANGLE_STRIP => Self::Strip,
            TRIANGLE_FAN => Self::Fan,
            _ => Self::NoTriangles,
        }
    }

    const fn triangles(self, corners: usize) -> usize {
        match self {
            Self::Apart => corners / CORNERS,
            Self::Strip | Self::Fan => corners.saturating_sub(2),
            Self::NoTriangles => 0,
        }
    }

    const fn corners(self, triangle: usize) -> [usize; CORNERS] {
        match self {
            Self::Apart => [3 * triangle, 3 * triangle + 1, 3 * triangle + 2],
            Self::Strip if triangle % 2 == 1 => [triangle + 1, triangle, triangle + 2],
            Self::Strip | Self::NoTriangles => [triangle, triangle + 1, triangle + 2],
            Self::Fan => [0, triangle + 1, triangle + 2],
        }
    }
}

fn node_transform(node: &Value) -> Matrix {
    let list = |name: &str, padrao: &[f32]| -> Vec<f32> {
        node[name]
            .as_array()
            .map(|values| {
                values
                    .iter()
                    .map(|value| value.as_f64().unwrap_or(0.0) as f32)
                    .collect()
            })
            .filter(|values: &Vec<f32>| values.len() == padrao.len())
            .unwrap_or_else(|| padrao.to_vec())
    };
    if node.get("matrix").is_some() {
        return Matrix::from_columns(&list("matrix", &[0.0; 16]));
    }
    Matrix::compose(
        &list("translation", &[0.0; 3]),
        &list("rotation", &[0.0, 0.0, 0.0, 1.0]),
        &list("scale", &[1.0; 3]),
    )
}

fn hole_below(material: &Value) -> Option<f32> {
    match material["alphaMode"].as_str()? {
        "MASK" => material["alphaCutoff"]
            .as_f64()
            .map_or(Some(HALF_OPAQUE), |cutoff| Some(cutoff as f32)),
        "BLEND" => Some(HALF_OPAQUE),
        _ => None,
    }
}

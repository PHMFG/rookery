use std::path::Path;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::{RgbaImage, imageops};
use serde_json::Value;

use crate::matrix::{Matrix, unit_vector};
use crate::mesh::{Finish, Mesh, Triangle, Vertex};

const FILE_HEADER: usize = 12;
const CHUNK_HEADER: usize = 8;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BINARY_CHUNK: u32 = 0x004E_4942;
const MAX_DEPTH: usize = 64;
const MAX_TRIANGLES: usize = 6_000_000;
const TEXTURE_SIDE: u32 = 1024;
const COMPRESSIONS: [&str; 2] = ["KHR_draco_mesh_compression", "EXT_meshopt_compression"];
const TRIANGLE_STRIP: u64 = 5;
const TRIANGLE_FAN: u64 = 6;
const TRIANGLES: u64 = 4;

pub(crate) fn read(path: &Path) -> Option<Mesh> {
    let data = std::fs::read(path).ok()?;
    let (text, binary) = split_chunks(&data)?;
    let description: Value = serde_json::from_slice(text).ok()?;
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
    Document::new(&description, binary)?.build()
}

fn split_chunks(data: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    if !data.starts_with(b"glTF") {
        return Some((data, None));
    }
    let (mut text, mut binary) = (None, None);
    let mut rest = data.get(FILE_HEADER..)?;
    while rest.len() >= CHUNK_HEADER {
        let (header, after) = rest.split_at(CHUNK_HEADER);
        let size = usize::try_from(whole(header.get(..4)?)?).ok()?;
        let chunk = after.get(..size)?;
        match whole(header.get(4..)?)? {
            JSON_CHUNK => text = Some(chunk),
            BINARY_CHUNK => binary = Some(chunk),
            _ => {}
        }
        rest = after.get(size..)?;
    }
    Some((text?, binary))
}

fn whole(bytes: &[u8]) -> Option<u32> {
    bytes.try_into().ok().map(u32::from_le_bytes)
}

struct Document<'a> {
    description: &'a Value,
    buffers: Vec<Vec<u8>>,
}

impl<'a> Document<'a> {
    fn new(description: &'a Value, binary: Option<&[u8]>) -> Option<Self> {
        let mut buffers = Vec::new();
        for buffer in description["buffers"].as_array()? {
            buffers.push(match buffer["uri"].as_str() {
                Some(uri) => decode_data_uri(uri)?,
                None => binary?.to_vec(),
            });
        }
        Some(Self {
            description,
            buffers,
        })
    }

    fn build(&self) -> Option<Mesh> {
        let mut mesh = Mesh {
            vertices: Vec::new(),
            triangles: Vec::new(),
            finishes: self.finishes(),
        };
        let scene = self.description["scene"].as_u64().unwrap_or(0);
        let roots = &self.description["scenes"][usize::try_from(scene).ok()?]["nodes"];
        for root in roots.as_array()? {
            self.visit(root, Matrix::IDENTITY, 0, &mut mesh)?;
        }
        (!mesh.triangles.is_empty()).then_some(mesh)
    }

    fn visit(
        &self,
        number: &Value,
        parent_transform: Matrix,
        depth: usize,
        mesh: &mut Mesh,
    ) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        let node = self.description["nodes"].get(index(number)?)?;
        let transform = parent_transform.times(node_transform(node));
        if let Some(mesh_index) = node.get("mesh") {
            let skinned = node.get("skin").is_some();
            let transform = if skinned { Matrix::IDENTITY } else { transform };
            let parts = &self.description["meshes"][index(mesh_index)?]["primitives"];
            for part in parts.as_array()? {
                self.append_primitive(part, transform, mesh)?;
            }
        }
        for child in node["children"].as_array().into_iter().flatten() {
            self.visit(child, transform, depth + 1, mesh)?;
        }
        Some(())
    }

    fn append_primitive(&self, part: &Value, transform: Matrix, mesh: &mut Mesh) -> Option<()> {
        let attributes = &part["attributes"];
        let positions = self.numbers(attributes.get("POSITION")?)?;
        let read = |name: &str| {
            attributes
                .get(name)
                .and_then(|accessor| self.numbers(accessor))
        };
        let (normals, uvs, colors) = (read("NORMAL"), read("TEXCOORD_0"), read("COLOR_0"));
        let first = mesh.vertices.len();
        for number in 0..positions.rows() {
            mesh.vertices.push(Vertex {
                position: transform.point(positions.columns(number)?),
                normal: normals
                    .as_ref()
                    .and_then(|normals| normals.columns(number))
                    .and_then(|normal| unit_vector(transform.direction(normal))),
                uv: uvs
                    .as_ref()
                    .and_then(|uvs| uvs.columns(number))
                    .unwrap_or_default(),
                color: colors
                    .as_ref()
                    .and_then(|colors| colors.columns(number))
                    .unwrap_or([1.0; 3]),
            });
        }
        let order = match part.get("indices") {
            Some(indices) => self.indices(indices)?,
            None => (0..positions.rows()).collect(),
        };
        let mode = part["mode"].as_u64().unwrap_or(TRIANGLES);
        let finish = part.get("material").and_then(index);
        for corners in in_triples(&order, mode) {
            if mesh.triangles.len() >= MAX_TRIANGLES
                || corners.iter().any(|corner| *corner >= positions.rows())
            {
                return None;
            }
            mesh.triangles.push(Triangle {
                corners: corners.map(|corner| first + corner),
                finish,
            });
        }
        Some(())
    }

    fn finishes(&self) -> Vec<Finish> {
        let textures: Vec<Option<RgbaImage>> = self.description["textures"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|texture| self.texture(texture))
            .collect();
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
                    texture: index(&base["baseColorTexture"]["index"])
                        .and_then(|number| textures.get(number)?.clone()),
                }
            })
            .collect()
    }

    fn texture(&self, texture: &Value) -> Option<RgbaImage> {
        let webp_source = &texture["extensions"]["EXT_texture_webp"]["source"];
        let number = index(webp_source).or_else(|| index(&texture["source"]))?;
        let image = &self.description["images"][number];
        let data = match image["uri"].as_str() {
            Some(uri) => decode_data_uri(uri)?,
            None => self.view_bytes(&image["bufferView"])?.to_vec(),
        };
        let image = image::load_from_memory(&data).ok()?;
        let oversized = image.width().max(image.height()) > TEXTURE_SIDE;
        Some(if oversized {
            let filter = imageops::FilterType::Triangle;
            image
                .resize(TEXTURE_SIDE, TEXTURE_SIDE, filter)
                .into_rgba8()
        } else {
            image.into_rgba8()
        })
    }

    fn view_bytes(&self, view: &Value) -> Option<&[u8]> {
        let view = self.description["bufferViews"].get(index(view)?)?;
        let buffer = self.buffers.get(index(&view["buffer"])?)?;
        let start = size(&view["byteOffset"]);
        buffer.get(start..start.checked_add(size(&view["byteLength"]))?)
    }

    fn numbers(&self, accessor: &Value) -> Option<Numbers> {
        let accessor = self.description["accessors"].get(index(accessor)?)?;
        let columns = match accessor["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let component_type = ComponentType::from_code(accessor["componentType"].as_u64()?)?;
        let rows = size(&accessor["count"]);
        let width = columns * component_type.bytes();
        let view = &self.description["bufferViews"][index(&accessor["bufferView"])?];
        let stride = match size(&view["byteStride"]) {
            0 => width,
            stride => stride,
        };
        let view_bytes = self
            .view_bytes(&accessor["bufferView"])?
            .get(size(&accessor["byteOffset"])..)?;
        let end = rows.checked_sub(1)?.checked_mul(stride)?;
        if view_bytes.len() < end.checked_add(width)? {
            return None;
        }
        let normalized = accessor["normalized"].as_bool().unwrap_or(false);
        let values = (0..rows)
            .flat_map(|row| {
                view_bytes[row * stride..][..width]
                    .chunks_exact(component_type.bytes())
                    .map(|bytes| component_type.read(bytes, normalized))
            })
            .collect();
        Some(Numbers { values, columns })
    }

    fn indices(&self, accessor: &Value) -> Option<Vec<usize>> {
        let numbers = self.numbers(accessor)?;
        Some(
            numbers
                .values
                .into_iter()
                .map(|value| value as usize)
                .collect(),
        )
    }
}

struct Numbers {
    values: Vec<f64>,
    columns: usize,
}

impl Numbers {
    fn rows(&self) -> usize {
        self.values.len() / self.columns
    }

    fn columns<const N: usize>(&self, number: usize) -> Option<[f32; N]> {
        let start = number.checked_mul(self.columns)?;
        let row = self.values.get(start..start + self.columns)?;
        let row: &[f64; N] = row.first_chunk()?;
        Some(row.map(|value| value as f32))
    }
}

#[derive(Clone, Copy)]
enum ComponentType {
    SignedByte,
    UnsignedByte,
    SignedShort,
    UnsignedShort,
    UnsignedInt,
    Float,
}

impl ComponentType {
    const fn from_code(code: u64) -> Option<Self> {
        match code {
            5120 => Some(Self::SignedByte),
            5121 => Some(Self::UnsignedByte),
            5122 => Some(Self::SignedShort),
            5123 => Some(Self::UnsignedShort),
            5125 => Some(Self::UnsignedInt),
            5126 => Some(Self::Float),
            _ => None,
        }
    }

    const fn bytes(self) -> usize {
        match self {
            Self::SignedByte | Self::UnsignedByte => 1,
            Self::SignedShort | Self::UnsignedShort => 2,
            Self::UnsignedInt | Self::Float => 4,
        }
    }

    fn read(self, bytes: &[u8], normalized: bool) -> f64 {
        let four = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 4]);
        let two = |bytes: &[u8]| bytes.try_into().unwrap_or([0; 2]);
        let first = bytes.first().copied().unwrap_or(0);
        let (value, max) = match self {
            Self::SignedByte => (f64::from(first.cast_signed()), f64::from(i8::MAX)),
            Self::UnsignedByte => (f64::from(first), f64::from(u8::MAX)),
            Self::SignedShort => (
                f64::from(i16::from_le_bytes(two(bytes))),
                f64::from(i16::MAX),
            ),
            Self::UnsignedShort => (
                f64::from(u16::from_le_bytes(two(bytes))),
                f64::from(u16::MAX),
            ),
            Self::UnsignedInt => (f64::from(u32::from_le_bytes(four(bytes))), 1.0),
            Self::Float => (f64::from(f32::from_le_bytes(four(bytes))), 1.0),
        };
        if normalized {
            (value / max).max(-1.0)
        } else {
            value
        }
    }
}

fn in_triples(order: &[usize], mode: u64) -> Vec<[usize; 3]> {
    match mode {
        TRIANGLES => order.as_chunks::<3>().0.to_vec(),
        TRIANGLE_STRIP => order
            .array_windows::<3>()
            .enumerate()
            .map(|(number, [a, b, c])| {
                if number % 2 == 0 {
                    [*a, *b, *c]
                } else {
                    [*b, *a, *c]
                }
            })
            .collect(),
        TRIANGLE_FAN => order
            .array_windows::<2>()
            .skip(1)
            .map(|[b, c]| [order[0], *b, *c])
            .collect(),
        _ => Vec::new(),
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

fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

fn size(value: &Value) -> usize {
    index(value).unwrap_or(0)
}

fn decode_data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, data) = uri.strip_prefix("data:")?.split_once(";base64,")?;
    BASE64_STANDARD.decode(data).ok()
}

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use rookery_preview::{Failure, open};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIDE: u32 = 256;

fn folder() -> TempDir {
    tempfile::tempdir().expect("a pasta temporária abre")
}

fn save(folder: &Path, name: &str, data: &[u8]) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, data).expect("o arquivo de teste é gravado");
    path
}

fn texture(color: [u8; 3]) -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::from(RgbImage::from_pixel(4, 4, Rgb(color)))
        .write_to(&mut data, ImageFormat::Png)
        .expect("a textura de teste é escrita");
    data.into_inner()
}

struct Model {
    description: Value,
    binary: Vec<u8>,
}

impl Model {
    fn square(color: [u8; 3]) -> Self {
        let mut binary = Vec::new();
        for point in [
            [0.0_f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ] {
            point
                .iter()
                .for_each(|value| binary.extend(value.to_le_bytes()));
        }
        for point in [[0.0_f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            point
                .iter()
                .for_each(|value| binary.extend(value.to_le_bytes()));
        }
        for corner in [0_u16, 1, 2, 0, 2, 3] {
            binary.extend(corner.to_le_bytes());
        }
        let image = texture(color);
        let description = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{
                "attributes": { "POSITION": 0, "TEXCOORD_0": 1 },
                "indices": 2,
                "material": 0
            }] }],
            "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }],
            "textures": [{ "source": 0 }],
            "images": [{ "bufferView": 3, "mimeType": "image/png" }],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2" },
                { "bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR" }
            ],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 48 },
                { "buffer": 0, "byteOffset": 48, "byteLength": 32 },
                { "buffer": 0, "byteOffset": 80, "byteLength": 12 },
                { "buffer": 0, "byteOffset": 92, "byteLength": image.len() }
            ],
            "buffers": [{ "byteLength": binary.len() + image.len() }]
        });
        binary.extend(image);
        Self {
            description,
            binary,
        }
    }

    fn to_glb(&self) -> Vec<u8> {
        let mut text = self.description.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut binary = self.binary.clone();
        binary.resize(binary.len().next_multiple_of(4), 0);
        let size = |bytes: usize| u32::try_from(bytes).expect("o modelo de teste é pequeno");
        let mut glb = b"glTF".to_vec();
        glb.extend(2_u32.to_le_bytes());
        glb.extend(size(12 + 8 + text.len() + 8 + binary.len()).to_le_bytes());
        for (name, chunk) in [(b"JSON", &text), (b"BIN\0", &binary)] {
            glb.extend(size(chunk.len()).to_le_bytes());
            glb.extend(name);
            glb.extend(chunk);
        }
        glb
    }
}

fn center_color(image: &DynamicImage) -> [u8; 4] {
    let image = image.to_rgba8();
    image.get_pixel(image.width() / 2, image.height() / 2).0
}

#[test]
fn model_3d_comes_out_with_its_texture_and_a_transparent_background() {
    let folder = folder();
    let glb = Model::square([220, 30, 20]).to_glb();
    let drawing = open(&save(folder.path(), "peça.GLB", &glb), SIDE).unwrap();
    assert_eq!(drawing.width.max(drawing.height), SIDE);
    let [red, green, blue, opacity] = center_color(&drawing.image);
    assert!(red > 100 && green < 80 && blue < 80, "{red} {green} {blue}");
    assert_eq!(opacity, 255);
    assert_eq!(drawing.image.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn model_with_data_inside_the_text_also_opens() {
    use base64::Engine;
    let folder = folder();
    let mut model = Model::square([20, 200, 40]);
    let data = base64::prelude::BASE64_STANDARD.encode(&model.binary);
    model.description["buffers"][0]["uri"] =
        json!(format!("data:application/octet-stream;base64,{data}"));
    let path = save(
        folder.path(),
        "peça.gltf",
        model.description.to_string().as_bytes(),
    );
    let [red, green, ..] = center_color(&open(&path, SIDE).unwrap().image);
    assert!(green > 90 && red < 80);
}

#[test]
fn corrupt_model_has_no_preview_and_does_not_crash() {
    let folder = folder();
    let whole = Model::square([1, 2, 3]).to_glb();
    for end in (0..whole.len()).step_by(97) {
        let path = save(folder.path(), "cortado.glb", &whole[..end]);
        assert_eq!(open(&path, SIDE).err(), Some(Failure::NoPreview), "{end}");
    }
    let corruptions: [(&str, Value); 9] = [
        ("/accessors/2/count", json!(9_000_000_000_u64)),
        ("/accessors/0/count", json!(2)),
        ("/accessors/0/byteOffset", json!(u64::MAX)),
        ("/bufferViews/0/byteOffset", json!(u64::MAX)),
        ("/bufferViews/0/byteStride", json!(u64::MAX)),
        ("/bufferViews/2/byteLength", json!(3)),
        ("/nodes/0", json!({ "mesh": 0, "children": [0] })),
        ("/nodes/0", json!({ "mesh": 0, "scale": [0, 0, 0] })),
        ("/scenes/0/nodes", json!([7])),
    ];
    for (pointer, value) in corruptions {
        let mut model = Model::square([1, 2, 3]);
        match model.description.pointer_mut(pointer) {
            Some(slot) => *slot = value,
            None => {
                let (parent, name) = pointer.rsplit_once('/').unwrap();
                model.description.pointer_mut(parent).unwrap()[name] = value;
            }
        }
        let path = save(folder.path(), "estragado.glb", &model.to_glb());
        assert_eq!(
            open(&path, SIDE).err(),
            Some(Failure::NoPreview),
            "{pointer}"
        );
    }
}

#[test]
fn iphone_photo_opens_with_its_real_dimensions() {
    let folder = folder();
    let png = folder.path().join("foto.png");
    RgbImage::from_pixel(1200, 400, Rgb([30, 180, 60]))
        .save(&png)
        .unwrap();
    for extension in ["heic", "tiff", "bmp"] {
        let photo = folder.path().join(format!("foto.{extension}"));
        let output = Command::new("/usr/bin/sips")
            .args(["-s", "format", extension])
            .arg(&png)
            .arg("--out")
            .arg(&photo)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let drawing = open(&photo, SIDE).unwrap();
        assert_eq!((drawing.width, drawing.height), (1200, 400), "{extension}");
        assert_eq!(drawing.image.width(), SIDE, "{extension}");
        let [red, green, blue, _] = center_color(&drawing.image);
        assert!(green > 140 && red < 90 && blue < 110, "{extension}");
    }
}

#[test]
fn video_shows_a_frame_with_its_dimensions() {
    let video = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/blue.mp4");
    let drawing = open(&video, SIDE).unwrap();
    assert_eq!((drawing.width, drawing.height), (96, 160));
    let [red, _, blue, _] = center_color(&drawing.image);
    assert!(blue > 150 && red < 90);
}

#[test]
fn corrupt_common_image_is_damaged_and_file_without_an_image_has_no_preview() {
    let folder = folder();
    let broken = save(folder.path(), "quebrada.png", b"\x89PNG\r\n\x1a\n nada");
    assert!(matches!(open(&broken, SIDE), Err(Failure::Damaged(_))));
    for name in [
        "notas.txt",
        "som.mp3",
        "sem extensão",
        "filme.webm",
        "falso.heic",
        "falso.pdf",
    ] {
        let path = save(folder.path(), name, b"nada que se veja");
        assert_eq!(open(&path, SIDE).err(), Some(Failure::NoPreview), "{name}");
    }
    let unnamed = save(folder.path(), "download", &texture([1, 2, 3]));
    assert!(open(&unnamed, SIDE).is_ok());
}

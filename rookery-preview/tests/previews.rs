use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use rookery_preview::{Failure, Model, open};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIDE: u32 = 256;

fn folder() -> TempDir {
    tempfile::tempdir().expect("the temporary folder opens")
}

fn save(folder: &Path, name: &str, data: &[u8]) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, data).expect("the test file is written");
    path
}

fn texture(color: [u8; 4]) -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::from(RgbaImage::from_pixel(4, 4, Rgba(color)))
        .write_to(&mut data, ImageFormat::Png)
        .expect("the test texture is written");
    data.into_inner()
}

struct Sample {
    description: Value,
    binary: Vec<u8>,
}

impl Sample {
    fn square([red, green, blue]: [u8; 3]) -> Self {
        Self::square_of([red, green, blue, 255])
    }

    fn square_of(color: [u8; 4]) -> Self {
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
        let size = |bytes: usize| u32::try_from(bytes).expect("the test model is small");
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
    let glb = Sample::square([220, 30, 20]).to_glb();
    let drawing = open(&save(folder.path(), "peça.GLB", &glb), SIDE).unwrap();
    assert_eq!(drawing.width.max(drawing.height), SIDE);
    let [red, green, blue, opacity] = center_color(&drawing.image);
    assert!(red > 100 && green < 80 && blue < 80, "{red} {green} {blue}");
    assert_eq!(opacity, 255);
    assert_eq!(drawing.image.to_rgba8().get_pixel(0, 0).0[3], 0);
}

#[test]
fn only_a_material_that_asks_for_transparency_has_holes() {
    let folder = folder();
    let opacity = |texture_opacity: u8, material: Value| {
        let mut sample = Sample::square_of([220, 30, 20, texture_opacity]);
        let written = sample.description["materials"][0].as_object_mut().unwrap();
        written.extend(material.as_object().unwrap().clone());
        let path = save(folder.path(), "holes.glb", &sample.to_glb());
        let drawing = Model::open(&path, || true).unwrap().draw(SIDE).unwrap();
        let [red, _, _, opacity] = center_color(&drawing.into());
        assert!(opacity == 0 || red > 100, "the color was lost: {red}");
        opacity
    };
    assert_eq!(opacity(0, json!({})), 255);
    assert_eq!(opacity(0, json!({ "alphaMode": "OPAQUE" })), 255);
    assert_eq!(opacity(100, json!({ "alphaMode": "MASK" })), 0);
    assert_eq!(opacity(150, json!({ "alphaMode": "MASK" })), 255);
    let low = json!({ "alphaMode": "MASK", "alphaCutoff": 0.2 });
    assert_eq!(opacity(100, low), 255);
    assert_eq!(opacity(100, json!({ "alphaMode": "BLEND" })), 0);
    assert_eq!(opacity(150, json!({ "alphaMode": "BLEND" })), 255);
}

#[test]
fn model_with_data_inside_the_text_also_opens() {
    use base64::Engine;
    let folder = folder();
    let mut model = Sample::square([20, 200, 40]);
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
    let whole = Sample::square([1, 2, 3]).to_glb();
    for end in (0..whole.len()).step_by(97) {
        let path = save(folder.path(), "cut.glb", &whole[..end]);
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
        let mut model = Sample::square([1, 2, 3]);
        match model.description.pointer_mut(pointer) {
            Some(slot) => *slot = value,
            None => {
                let (parent, name) = pointer.rsplit_once('/').unwrap();
                model.description.pointer_mut(parent).unwrap()[name] = value;
            }
        }
        let path = save(folder.path(), "corrupt.glb", &model.to_glb());
        assert_eq!(
            open(&path, SIDE).err(),
            Some(Failure::NoPreview),
            "{pointer}"
        );
    }
}

#[test]
fn a_square_in_a_strip_or_in_a_fan_is_the_same_square() {
    let folder = folder();
    let expected = open(
        &save(
            folder.path(),
            "apart.glb",
            &Sample::square([9, 99, 200]).to_glb(),
        ),
        SIDE,
    )
    .unwrap();
    for (mode, order) in [(5, [1_u16, 2, 0, 3]), (6, [0, 1, 2, 3])] {
        let mut sample = Sample::square([9, 99, 200]);
        for (number, corner) in order.into_iter().enumerate() {
            sample.binary[80 + number * 2..][..2].copy_from_slice(&corner.to_le_bytes());
        }
        sample.description["accessors"][2]["count"] = json!(4);
        sample.description["meshes"][0]["primitives"][0]["mode"] = json!(mode);
        let path = save(folder.path(), "joined.glb", &sample.to_glb());
        let model = Model::open(&path, || true).unwrap();
        assert_eq!(model.triangle_count(), 2);
        assert_eq!(
            center_color(&model.draw(SIDE).unwrap().into()),
            center_color(&expected.image)
        );
    }
}

#[test]
fn many_parts_can_take_a_few_points_each_from_the_same_long_list() {
    const POINTS: usize = 100_000;
    const PARTS: usize = 200;
    let folder = folder();
    let whole = Sample::square([9, 99, 200]);
    let mut sample = Sample::square([9, 99, 200]);
    let start = sample.binary.len().next_multiple_of(4);
    sample.binary.resize(start + POINTS * 20, 0);
    for (stride, from, view) in [(12, 0, 0), (8, 48, 1)] {
        let list = start + view * POINTS * 12;
        let end = list + POINTS * stride;
        let points = whole.binary[from..from + 4 * stride].to_vec();
        sample.binary[end - points.len()..end].copy_from_slice(&points);
        sample.description["bufferViews"][view] =
            json!({ "buffer": 0, "byteOffset": list, "byteLength": POINTS * stride });
        sample.description["accessors"][view]["count"] = json!(POINTS);
    }
    let last = u32::try_from(POINTS - 4).unwrap();
    let corners = sample.binary.len();
    for corner in [0, 1, 2, 0, 2, 3] {
        sample.binary.extend((last + corner).to_le_bytes());
    }
    sample.description["bufferViews"][2] =
        json!({ "buffer": 0, "byteOffset": corners, "byteLength": 24 });
    sample.description["accessors"][2]["componentType"] = json!(5125);
    sample.description["buffers"][0]["byteLength"] = json!(sample.binary.len());
    let primitives = sample.description["meshes"][0]["primitives"]
        .as_array_mut()
        .unwrap();
    primitives.resize(PARTS, primitives[0].clone());
    let model = |sample: &Sample| {
        let path = save(folder.path(), "shared.glb", &sample.to_glb());
        Model::open(&path, || true).unwrap()
    };
    let shared = model(&sample);
    assert_eq!(shared.triangle_count(), 2 * PARTS);
    assert_eq!(
        shared.draw(SIDE).unwrap(),
        model(&whole).draw(SIDE).unwrap()
    );
}

#[test]
fn a_model_is_never_drawn_larger_than_the_largest_drawing() {
    let folder = folder();
    let mut strip = Sample::square([9; 3]);
    strip.description["nodes"][0]["rotation"] = json!([0, 0.295_52, 0, 0.955_34]);
    strip.description["nodes"][0]["scale"] = json!([1, 0.001, 1]);
    let path = save(folder.path(), "strip.glb", &strip.to_glb());
    let model = Model::open(&path, || true).unwrap();
    let drawing = model.draw(u32::MAX).unwrap();
    assert_eq!(drawing.width().max(drawing.height()), 4_096);
    assert_eq!(model.draw(0), Err(Failure::NoPreview));
}

#[test]
fn points_and_lines_do_not_hide_the_triangles() {
    let folder = folder();
    let mut sample = Sample::square([200, 0, 0]);
    let primitives = &mut sample.description["meshes"][0]["primitives"];
    let mut points = primitives[0].clone();
    points["mode"] = json!(0);
    primitives.as_array_mut().unwrap().insert(0, points);
    let path = save(folder.path(), "points.glb", &sample.to_glb());
    assert_eq!(Model::open(&path, || true).unwrap().triangle_count(), 2);
}

#[test]
fn a_model_given_up_halfway_does_not_open() {
    let folder = folder();
    let path = save(
        folder.path(),
        "square.glb",
        &Sample::square([1, 2, 3]).to_glb(),
    );
    let questions = Cell::new(0);
    let answering = |yes: usize| {
        questions.set(0);
        Model::open(&path, || {
            questions.set(questions.get() + 1);
            questions.get() <= yes
        })
        .map(|model| model.triangle_count())
    };
    assert_eq!(answering(usize::MAX), Ok(2));
    let all = questions.get();
    assert!(all >= 3);
    for yes in 0..all {
        assert_eq!(answering(yes), Err(Failure::NoPreview), "{yes}");
    }
}

#[test]
fn a_tree_that_repeats_itself_without_end_is_refused_quickly() {
    let folder = folder();
    let mut sample = Sample::square([1, 2, 3]);
    let mut nodes: Vec<Value> = (1..=60)
        .map(|next| json!({ "children": [next, next] }))
        .collect();
    nodes.push(json!({}));
    sample.description["nodes"] = json!(nodes);
    let path = save(folder.path(), "tree.glb", &sample.to_glb());
    assert_eq!(open(&path, SIDE).err(), Some(Failure::NoPreview));
}

#[test]
fn iphone_photo_opens_with_its_real_dimensions() {
    let folder = folder();
    let png = folder.path().join("photo.png");
    RgbImage::from_pixel(1200, 400, Rgb([30, 180, 60]))
        .save(&png)
        .unwrap();
    for extension in ["heic", "tiff", "bmp"] {
        let photo = folder.path().join(format!("photo.{extension}"));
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
    let broken = save(folder.path(), "broken.png", b"\x89PNG\r\n\x1a\n nothing");
    assert!(matches!(open(&broken, SIDE), Err(Failure::Damaged(_))));
    for name in [
        "notes.txt",
        "sound.mp3",
        "no extension",
        "movie.webm",
        "fake.heic",
        "fake.pdf",
    ] {
        let path = save(folder.path(), name, b"nothing to see");
        assert_eq!(open(&path, SIDE).err(), Some(Failure::NoPreview), "{name}");
    }
    let unnamed = save(folder.path(), "download", &texture([1, 2, 3, 255]));
    assert!(open(&unnamed, SIDE).is_ok());
}

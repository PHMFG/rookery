use std::fs;
use std::io::Cursor;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::{ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, imageops};
use rookery_macos::{Bitmap, ModelRenderer};
use rookery_preview::{Angle, Model};
use serde_json::json;

const PANEL: [u8; 3] = [240, 240, 240];
const CORNERS: [[f32; 3]; 5] = [
    [-0.2, 0.0, 0.0],
    [0.3, 0.0, 0.1],
    [0.0, 0.1, 0.4],
    [0.1, 3.0, 0.2],
    [1.4, 0.2, 0.0],
];
const FACES: [[u32; 3]; 5] = [[0, 1, 2], [0, 3, 1], [1, 3, 2], [2, 3, 0], [1, 4, 2]];

fn textured_square(texture: &[u8], mode: &str) -> String {
    let data: Vec<u8> = [
        [0.0_f32, 0.0, 0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0, 1.0, 1.0],
        [0.0, 1.0, 0.0, 0.0, 0.0],
        [1.0, 1.0, 0.0, 1.0, 0.0],
    ]
    .iter()
    .flatten()
    .flat_map(|value| value.to_le_bytes())
    .collect();
    let uri = |data: &[u8]| format!("data:;base64,{}", BASE64_STANDARD.encode(data));
    json!({
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [
            { "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "material": 0, "mode": 5 }
        ] }],
        "materials": [{
            "alphaMode": mode,
            "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } }
        }],
        "textures": [{ "source": 0 }],
        "images": [{ "uri": uri(texture) }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3" },
            { "bufferView": 0, "byteOffset": 12, "componentType": 5126, "count": 4, "type": "VEC2" }
        ],
        "bufferViews": [{ "buffer": 0, "byteLength": 80, "byteStride": 20 }],
        "buffers": [{ "uri": uri(&data) }]
    })
    .to_string()
}

fn spike() -> Model {
    model_of(&CORNERS, &FACES)
}

fn model_of(corners: &[[f32; 3]], faces: &[[u32; 3]]) -> Model {
    let mut data = Vec::new();
    for value in corners.iter().flatten() {
        data.extend(value.to_le_bytes());
    }
    for corner in faces.iter().flatten() {
        data.extend(corner.to_le_bytes());
    }
    let positions = size_of_val(corners);
    let uri = format!("data:;base64,{}", BASE64_STANDARD.encode(&data));
    let description = json!({
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [
            { "attributes": { "POSITION": 0 }, "indices": 1, "material": 0 }
        ] }],
        "materials": [{ "pbrMetallicRoughness": { "baseColorFactor": [0.8, 0.1, 0.05, 1.0] } }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": corners.len(), "type": "VEC3" },
            { "bufferView": 1, "componentType": 5125, "count": faces.len() * 3, "type": "SCALAR" }
        ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": positions },
            { "buffer": 0, "byteOffset": positions, "byteLength": data.len() - positions }
        ],
        "buffers": [{ "uri": uri }]
    });
    let folder = tempfile::tempdir().expect("the temporary folder opens");
    let path = folder.path().join("spike.gltf");
    fs::write(&path, description.to_string()).expect("the test file is written");
    Model::open(&path, || true).expect("the test model opens")
}

fn over_the_panel(still: &RgbaImage, (width, height): (u32, u32)) -> RgbImage {
    let ratio = (f64::from(width) / f64::from(still.width()))
        .min(f64::from(height) / f64::from(still.height()));
    let side = |length: u32| (f64::from(length) * ratio).round() as u32;
    let still = imageops::resize(
        still,
        side(still.width()),
        side(still.height()),
        imageops::FilterType::Triangle,
    );
    let (left, top) = ((width - still.width()) / 2, (height - still.height()) / 2);
    let mut panel = RgbImage::from_pixel(width, height, Rgb(PANEL));
    for (x, y, pixel) in still.enumerate_pixels() {
        let [red, green, blue, opacity] = pixel.0;
        let place = panel.get_pixel_mut(left + x, top + y);
        for (below, above) in place.0.iter_mut().zip([red, green, blue]) {
            let opacity = f32::from(opacity) / 255.0;
            *below = (f32::from(above) * opacity + f32::from(*below) * (1.0 - opacity)) as u8;
        }
    }
    panel
}

fn live(model: &Model, angle: Angle, size: (u32, u32)) -> Bitmap {
    let camera = model
        .stand()
        .expect("the test model has a size")
        .camera(angle, size);
    let mut renderer =
        ModelRenderer::new(&model.mesh(), size, || true).expect("the test model is drawn");
    renderer
        .finished_frame(camera, PANEL)
        .ok()
        .and_then(|frame| frame.to_bitmap())
        .expect("the test model is drawn")
}

#[test]
fn the_first_frame_has_the_framing_and_the_colors_of_the_still_image() {
    let model = spike();
    for size in [(480, 360), (300, 420)] {
        let still = over_the_panel(&model.draw(1024).unwrap(), size);
        let live = live(&model, Angle::START, size);
        let differences = still
            .pixels()
            .zip(live.rgba.as_chunks::<4>().0)
            .map(|(one, other)| one.0.iter().zip(other).map(|(a, b)| a.abs_diff(*b)).max());
        let different = differences.filter(|worst| *worst > Some(12)).count();
        let edges = 4 * (size.0 + size.1) as usize;
        assert!(different < edges, "{different} pixels in {size:?}");
    }
}

#[test]
fn no_angle_cuts_the_model_or_makes_it_vanish() {
    let model = spike();
    let size = (160, 120);
    let stand = model.stand().unwrap();
    let mut renderer = ModelRenderer::new(&model.mesh(), size, || true).unwrap();
    for step in 0..24_u8 {
        let angle = Angle {
            yaw: f32::from(step) * 0.7,
            pitch: f32::from(step % 7) * 0.5 - 1.5,
        };
        let camera = stand.camera(angle, size);
        let frame = renderer.finished_frame(camera, PANEL).unwrap();
        let frame = frame.to_bitmap().unwrap();
        let painted = |x: u32, y: u32| {
            let start = (y * size.0 + x) as usize * 4;
            frame.rgba[start].abs_diff(frame.rgba[start + 1]) > 40
        };
        let on_the_edge = (0..size.0).any(|x| painted(x, 0) || painted(x, size.1 - 1))
            || (0..size.1).any(|y| painted(0, y) || painted(size.0 - 1, y));
        assert!(!on_the_edge, "{angle:?}");
        let inside = (0..size.0).any(|x| (0..size.1).any(|y| painted(x, y)));
        assert!(inside, "{angle:?}");
    }
}

struct Dice(u32);

impl Dice {
    fn between(&mut self, low: f32, high: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        low + (high - low) * (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn inside(&mut self, sides: [f32; 3]) -> [f32; 3] {
        sides.map(|side| self.between(-side, side))
    }
}

fn leaning([x, y, z]: [f32; 3], lean: [f32; 2]) -> [f32; 3] {
    [x + lean[0] * y, y + lean[1] * z, z]
}

fn assert_it_fits(corners: &[[f32; 3]], dice: &mut Dice) {
    let last = corners.len() as u32;
    let faces: Vec<_> = (0..last)
        .map(|first| [first, (first + 1) % last, (first + 2) % last])
        .collect();
    let stand = model_of(corners, &faces)
        .stand()
        .expect("the test model has a size");
    for _ in 0..200 {
        let angle = Angle {
            yaw: dice.between(-3.2, 3.2),
            pitch: dice.between(-1.57, 1.57),
        };
        for size in [(400, 400), (800, 300), (300, 800)] {
            let place = stand.camera(angle, size).place;
            for [x, y, z] in corners {
                let [across, up, deep] =
                    place.map(|row| row[0] * x + row[1] * y + row[2] * z + row[3]);
                let inside = across.abs().max(up.abs()) <= 1.0 && (0.0..=1.0).contains(&deep);
                assert!(inside, "{across} {up} {deep} at {angle:?} in {size:?}");
            }
        }
    }
}

#[test]
fn long_and_leaning_shapes_stay_inside_at_every_angle() {
    let mut dice = Dice(7);
    for number in 0..200 {
        let sides = [(); 3].map(|()| dice.between(0.0, 1.0).powi(2) + 0.01);
        let lean = [(); 2].map(|()| dice.between(-1.0, 1.0));
        let corners: Vec<_> = (0..4 + number % 40)
            .map(|_| leaning(dice.inside(sides), lean))
            .collect();
        assert_it_fits(&corners, &mut dice);
    }
}

#[test]
fn a_few_points_far_from_a_detailed_plate_stay_inside_at_every_angle() {
    for seed in 150..160 {
        let mut dice = Dice(seed);
        let sides = [(); 3].map(|()| dice.between(0.3, 2.5));
        let lean = [(); 2].map(|()| dice.between(-1.0, 1.0));
        let plate = (0..1_000).map(|_| [1.0, 1.0, 0.01]);
        let corners: Vec<_> = plate
            .chain((0..20).map(|_| sides))
            .map(|sides| leaning(dice.inside(sides), lean))
            .collect();
        assert_it_fits(&corners, &mut dice);
    }
}

#[test]
fn a_cut_texture_is_left_out_as_in_the_still_image() {
    let mut data = Cursor::new(Vec::new());
    RgbaImage::from_fn(96, 64, |x, y| {
        Rgba([(x * 2) as u8, (y * 3) as u8, 200, 255])
    })
    .write_to(&mut data, ImageFormat::Png)
    .unwrap();
    let whole = data.into_inner();
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("cut.gltf");
    for part in [&whole[..], &whole[..whole.len() / 2]] {
        fs::write(&path, textured_square(part, "OPAQUE")).unwrap();
        let model = Model::open(&path, || true).unwrap();
        let still = over_the_panel(&model.draw(400).unwrap(), (200, 200));
        let live = live(&model, Angle::START, (200, 200));
        for y in (50..150).step_by(10) {
            let (one, other) = (
                still.get_pixel(100, y).0,
                live.rgba.as_chunks::<4>().0[y as usize * 200 + 100],
            );
            let farthest = one.iter().zip(other).map(|(a, b)| a.abs_diff(b)).max();
            assert!(farthest <= Some(16), "{one:?} {other:?} at {y}");
        }
    }
}

#[test]
fn what_is_not_a_whole_image_is_no_skin() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("skin.png");
    RgbImage::from_pixel(64, 64, Rgb([20, 40, 200]))
        .save(&path)
        .unwrap();
    let whole = fs::read(&path).unwrap();
    assert!(Model::from_texture(&path, || true).is_ok());
    for data in [&b""[..], b"hello", &whole[..60], &whole[..whole.len() - 20]] {
        fs::write(&path, data).unwrap();
        assert!(Model::from_texture(&path, || true).is_err());
    }
}

#[test]
fn a_texture_has_the_colors_and_the_holes_of_the_still_image() {
    let folder = tempfile::tempdir().unwrap();
    let size = (200, 200);
    for (format, side, mode) in [
        (ImageFormat::Png, 64, "OPAQUE"),
        (ImageFormat::Png, 64, "BLEND"),
        (ImageFormat::Png, 2048, "OPAQUE"),
        (ImageFormat::WebP, 64, "OPAQUE"),
        (ImageFormat::WebP, 64, "MASK"),
    ] {
        let mut data = Cursor::new(Vec::new());
        let picture = RgbaImage::from_fn(side, side, |x, _| match x * 4 / side {
            0 => Rgba([200, 30, 30, 255]),
            1 => Rgba([20, 60, 200, 0]),
            2 => Rgba([30, 160, 60, 255]),
            _ => Rgba([120, 120, 220, 180]),
        });
        picture.write_to(&mut data, format).unwrap();
        let path = folder.path().join("stripes.gltf");
        fs::write(&path, textured_square(&data.into_inner(), mode)).unwrap();
        let model = Model::open(&path, || true).unwrap();
        let still = over_the_panel(&model.draw(400).unwrap(), size);
        let live = live(&model, Angle::START, size);
        let pixels = live.rgba.as_chunks::<4>().0;
        let far_from_a_border = |x: u32, y: u32| {
            let color = still.get_pixel(x, y);
            let around = [(x - 4, y), (x + 4, y), (x, y - 4), (x, y + 4)];
            around.iter().all(|(x, y)| still.get_pixel(*x, *y) == color)
        };
        for (x, y) in (4..size.0 - 4).flat_map(|x| (4..size.1 - 4).map(move |y| (x, y))) {
            let (one, other) = (still.get_pixel(x, y).0, pixels[(y * size.0 + x) as usize]);
            let farthest = one.iter().zip(other).map(|(a, b)| a.abs_diff(b)).max();
            assert!(
                farthest <= Some(8) || !far_from_a_border(x, y),
                "{one:?} {other:?} at {x} {y} in {format:?} {side} {mode}"
            );
        }
        let blue = pixels
            .iter()
            .filter(|[red, _, blue, _]| *red < 90 && *blue > 120)
            .count();
        assert_eq!(
            blue > 1_000,
            mode == "OPAQUE",
            "{blue} in {format:?} {mode}"
        );
    }
}

#[test]
fn an_image_becomes_the_skin_of_a_ball() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("skin.png");
    let blue_over_yellow = |_, y| {
        Rgb(if y < 32 {
            [20, 40, 200]
        } else {
            [230, 200, 20]
        })
    };
    RgbImage::from_fn(64, 64, blue_over_yellow)
        .save(&path)
        .unwrap();
    let model = Model::from_texture(&path, || true).unwrap();
    let live = live(&model, Angle::START, (120, 120));
    let at = |x: usize, y: usize| live.rgba.as_chunks::<4>().0[y * 120 + x];
    let ([red, _, blue, _], [other_red, _, other_blue, _]) = (at(60, 20), at(60, 105));
    assert!(blue > red && other_red > other_blue);
    assert!(at(3, 3)[0] > 235);
    assert!(Model::from_texture(&path, || false).is_err());
}

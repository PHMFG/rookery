use std::ops::Range;
use std::sync::Arc;

use rookery_macos::{
    Bitmap, Block, Failure, ModelCamera, ModelMesh, ModelPart, ModelRenderer, ModelVertex,
};

const PANEL: [u8; 3] = [240, 240, 240];
const RED: [f32; 4] = [0.8, 0.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 0.8, 1.0];
const SIZE: (u32, u32) = (64, 48);
const FROM_THE_FRONT: ModelCamera = ModelCamera {
    place: [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, -0.5, 0.5],
    ],
    turn: [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ],
};

fn square(half: f32, depth: f32) -> [[f32; 3]; 4] {
    [[-half, -half], [half, -half], [half, half], [-half, half]].map(|[x, y]| [x, y, depth])
}

fn small_blue_over_large_red() -> ModelMesh<'static> {
    let mut vertices = Block::zeroed(8).expect("there is memory");
    let places = square(0.8, 0.0).into_iter().chain(square(0.3, 0.5));
    for (vertex, position) in vertices.iter_mut().zip(places) {
        *vertex = ModelVertex {
            position,
            color: [1.0; 3],
            ..ModelVertex::default()
        };
    }
    let mut triangles = Block::zeroed(4).expect("there is memory");
    triangles.copy_from_slice(&[[4, 5, 6], [4, 6, 7], [0, 1, 2], [0, 2, 3]]);
    let part = |triangles: Range<usize>, color| ModelPart {
        triangles,
        color,
        texture: None,
        hole_below: None,
    };
    ModelMesh {
        vertices: Arc::new(vertices),
        triangles: Arc::new(triangles),
        parts: vec![part(0..2, BLUE), part(2..4, RED)],
        textures: Vec::new(),
    }
}

fn at(picture: &Bitmap, x: f32, y: f32) -> [u8; 3] {
    let (x, y) = (x * picture.width as f32, y * picture.height as f32);
    let start = (y as usize * picture.width as usize + x as usize) * 4;
    [0, 1, 2].map(|channel| picture.rgba[start + channel])
}

#[test]
fn the_nearest_part_covers_the_other_and_the_panel_shows_around() {
    let mut renderer = ModelRenderer::new(&small_blue_over_large_red(), SIZE, || true).unwrap();
    let frame = renderer.finished_frame(FROM_THE_FRONT, PANEL).unwrap();
    let picture = frame.to_bitmap().unwrap();
    let [red, _, blue] = at(&picture, 0.5, 0.5);
    assert!(blue > 150 && red < 20, "{red} {blue}");
    let [red, _, blue] = at(&picture, 0.2, 0.5);
    assert!(red > 150 && blue < 20, "{red} {blue}");
    let panel = at(&picture, 0.02, 0.02);
    assert!(
        panel.iter().all(|channel| channel.abs_diff(240) < 3),
        "{panel:?}"
    );
}

#[test]
fn only_a_part_with_a_limit_has_holes() {
    let middle = |hole_below: Option<f32>| {
        let mut mesh = small_blue_over_large_red();
        mesh.parts[0].color[3] = 0.4;
        mesh.parts[0].hole_below = hole_below;
        let mut renderer = ModelRenderer::new(&mesh, SIZE, || true).unwrap();
        let frame = renderer.finished_frame(FROM_THE_FRONT, PANEL).unwrap();
        at(&frame.to_bitmap().unwrap(), 0.5, 0.5)
    };
    let is_blue = |[red, _, blue]: [u8; 3]| blue > red;
    assert!(is_blue(middle(None)));
    assert!(is_blue(middle(Some(0.3))));
    assert!(!is_blue(middle(Some(0.5))));
}

#[test]
fn a_new_size_and_a_new_background_come_in_the_next_frame() {
    let mut renderer = ModelRenderer::new(&small_blue_over_large_red(), SIZE, || true).unwrap();
    renderer.finished_frame(FROM_THE_FRONT, PANEL).unwrap();
    assert_eq!(renderer.resize(SIZE), Ok(false));
    assert_eq!(renderer.resize((101, 0)), Ok(true));
    let frame = renderer.finished_frame(FROM_THE_FRONT, [0; 3]).unwrap();
    assert_eq!(frame.dimensions(), (102, 2));
    let picture = frame.to_bitmap().unwrap();
    assert!(at(&picture, 0.0, 0.0)[0] < 3);
}

#[test]
fn a_mesh_that_points_outside_itself_or_is_given_up_is_refused() {
    let refused = |mesh: &ModelMesh, wanted: bool| {
        let result = ModelRenderer::new(mesh, SIZE, || wanted);
        matches!(result.err(), Some(Failure::NotDrawable(_)))
    };
    assert!(refused(&small_blue_over_large_red(), false));
    let mut wrong_part = small_blue_over_large_red();
    wrong_part.parts[1].triangles = 2..5;
    assert!(refused(&wrong_part, true));
    let mut wrong_corner = small_blue_over_large_red();
    let mut triangles = Block::zeroed(4).unwrap();
    triangles[3] = [0, 1, 8];
    wrong_corner.triangles = Arc::new(triangles);
    assert!(refused(&wrong_corner, true));
}

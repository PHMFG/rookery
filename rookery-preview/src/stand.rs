use rookery_macos::{Block, ModelCamera};

use crate::matrix::Matrix;
use crate::mesh::{FILL_RATIO, PITCH, YAW};
use crate::model::Model;

const DIRECTIONS: usize = 16;
const ROOM_IN_DEPTH: f32 = 1.01;
const THINNEST: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angle {
    pub yaw: f32,
    pub pitch: f32,
}

impl Angle {
    pub const START: Self = Self {
        yaw: YAW,
        pitch: PITCH,
    };
}

#[derive(Clone, Debug)]
pub struct ModelStand {
    pivot: [f32; 3],
    outline: Vec<[f32; 3]>,
    radius: f32,
    start: Fit,
}

#[derive(Clone, Copy, Debug)]
struct Fit {
    width: f32,
    height: f32,
}

impl Fit {
    fn around([width, height]: [f32; 2]) -> Self {
        let margin = width.max(height) * (1.0 / FILL_RATIO - 1.0);
        Self {
            width: width + margin,
            height: height + margin,
        }
    }

    fn scale(self, (width, height): (u32, u32)) -> f32 {
        (width as f32 / self.width).min(height as f32 / self.height)
    }
}

impl ModelStand {
    pub(crate) fn new(model: &Model) -> Option<Self> {
        let used = used_vertices(model)?;
        let positions = || {
            let vertices = model.vertices.iter().zip(&*used);
            vertices.filter_map(|(vertex, used)| (*used > 0).then_some(vertex.position))
        };
        let camera = Matrix::camera(YAW, PITCH);
        let (low, high) = limits(positions().map(|position| camera.point(position)));
        let middle = [0, 1, 2].map(|axis| f32::midpoint(low[axis], high[axis]));
        let pivot = camera.transposed().point(middle);
        let from_pivot = |position: [f32; 3]| [0, 1, 2].map(|axis| position[axis] - pivot[axis]);
        let outline = outline(|| positions().map(from_pivot));
        let radius = positions()
            .map(|position| length(from_pivot(position)))
            .fold(0.0, f32::max);
        (radius.is_finite() && radius > 0.0).then_some(Self {
            pivot,
            outline,
            radius: radius * ROOM_IN_DEPTH,
            start: Fit::around([high[0] - low[0], high[1] - low[1]]),
        })
    }

    pub fn camera(&self, angle: Angle, size: (u32, u32)) -> ModelCamera {
        let turn = Matrix::camera(angle.yaw, angle.pitch);
        let seen = self.outline.iter().map(|point| turn.point(*point));
        let farthest = seen.fold([0.0_f32; 2], |[across, down], [x, y, _]| {
            [across.max(x.abs()), down.max(y.abs())]
        });
        let now = Fit::around(farthest.map(|side| side * 2.0));
        let scale = self.start.scale(size).min(now.scale(size));
        let rows = turn.rows();
        let place = |row: usize, scale: f32, middle: f32| {
            let [x, y, z, _] = rows[row].map(|value| value * scale);
            let [a, b, c] = self.pivot;
            [x, y, z, middle - (x * a + y * b + z * c)]
        };
        ModelCamera {
            place: [
                place(0, scale * 2.0 / size.0.max(1) as f32, 0.0),
                place(1, scale * 2.0 / size.1.max(1) as f32, 0.0),
                place(2, -0.5 / self.radius, 0.5),
            ],
            turn: rows,
        }
    }
}

fn used_vertices(model: &Model) -> Option<Block<u8>> {
    let mut used = Block::zeroed(model.vertices.len())?;
    for corner in model.triangles.iter().flatten() {
        used[*corner as usize] = 1;
    }
    Some(used)
}

fn limits(points: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
    points.fold(([f32::MAX; 3], [f32::MIN; 3]), |(low, high), point| {
        (
            [0, 1, 2].map(|axis| low[axis].min(point[axis])),
            [0, 1, 2].map(|axis| high[axis].max(point[axis])),
        )
    })
}

fn outline<Points>(points: impl Fn() -> Points) -> Vec<[f32; 3]>
where
    Points: Iterator<Item = [f32; 3]>,
{
    let mut outline = farthest_each_way(points(), |point| point);
    let proportions = Proportions::of(&outline);
    outline.extend(farthest_each_way(points(), |point| {
        proportions.rounded(point)
    }));
    outline
}

fn farthest_each_way(
    points: impl Iterator<Item = [f32; 3]>,
    seen_as: impl Fn([f32; 3]) -> [f32; 3],
) -> Vec<[f32; 3]> {
    let mut farthest = vec![(0.0, None); 6 * DIRECTIONS * DIRECTIONS];
    for point in points {
        let seen = seen_as(point);
        let distance = length(seen);
        let place = &mut farthest[direction(seen)];
        if distance > place.0 {
            *place = (distance, Some(point));
        }
    }
    farthest
        .into_iter()
        .filter_map(|(_, point)| point)
        .collect()
}

struct Proportions {
    along: [f64; 3],
    leaning: [f64; 3],
}

impl Proportions {
    fn of(points: &[[f32; 3]]) -> Self {
        let mut spread = [[0.0; 3]; 3];
        for point in points {
            let point = point.map(f64::from);
            for (row, across) in spread.iter_mut().zip(point) {
                for (sum, down) in row.iter_mut().zip(point) {
                    *sum += across * down;
                }
            }
        }
        let [[xx, ..], [xy, yy, _], [xz, yz, zz]] = spread;
        let thinnest = (xx + yy + zz) * THINNEST;
        let x = (xx + thinnest).sqrt();
        let (y_with_x, z_with_x) = (xy / x, xz / x);
        let y = (yy + thinnest - y_with_x * y_with_x).max(thinnest).sqrt();
        let z_with_y = (yz - z_with_x * y_with_x) / y;
        let z = (zz + thinnest - z_with_x * z_with_x - z_with_y * z_with_y)
            .max(thinnest)
            .sqrt();
        Self {
            along: [x, y, z],
            leaning: [y_with_x, z_with_x, z_with_y],
        }
    }

    fn rounded(&self, point: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = point.map(f64::from);
        let [y_with_x, z_with_x, z_with_y] = self.leaning;
        let x = x / self.along[0];
        let y = (y - y_with_x * x) / self.along[1];
        let z = (z - z_with_x * x - z_with_y * y) / self.along[2];
        [x, y, z].map(|value| value as f32)
    }
}

fn direction(point: [f32; 3]) -> usize {
    let largest = if point[0].abs() >= point[1].abs() && point[0].abs() >= point[2].abs() {
        0
    } else if point[1].abs() >= point[2].abs() {
        1
    } else {
        2
    };
    let side = largest * 2 + usize::from(point[largest] < 0.0);
    let cell = |axis: usize| {
        let across = point[(largest + axis) % 3] / point[largest].abs();
        (((across + 1.0) / 2.0 * DIRECTIONS as f32) as usize).min(DIRECTIONS - 1)
    };
    (side * DIRECTIONS + cell(1)) * DIRECTIONS + cell(2)
}

fn length(point: [f32; 3]) -> f32 {
    point.iter().map(|value| value * value).sum::<f32>().sqrt()
}

#[derive(Clone, Copy)]
pub(crate) struct Matrix([[f32; 4]; 3]);

impl Matrix {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);

    pub fn from_columns(values: &[f32]) -> Self {
        Self([0, 1, 2].map(|row| {
            [0, 1, 2, 3].map(|column| values.get(column * 4 + row).copied().unwrap_or(0.0))
        }))
    }

    pub fn compose(translation: &[f32], rotation: &[f32], scale: &[f32]) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|part| rotation.get(part).copied().unwrap_or(0.0));
        let rotation = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let value = |list: &[f32], part: usize| list.get(part).copied().unwrap_or(0.0);
        Self([0, 1, 2].map(|row| {
            let [a, b, c] = [0, 1, 2].map(|column| rotation[row][column] * value(scale, column));
            [a, b, c, value(translation, row)]
        }))
    }

    pub fn camera(yaw: f32, pitch: f32) -> Self {
        let (sin, cos) = yaw.sin_cos();
        let turn = Self([
            [cos, 0.0, sin, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-sin, 0.0, cos, 0.0],
        ]);
        let (sin, cos) = pitch.sin_cos();
        let tilt = Self([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, cos, -sin, 0.0],
            [0.0, sin, cos, 0.0],
        ]);
        tilt.times(turn)
    }

    pub const fn rows(self) -> [[f32; 4]; 3] {
        self.0
    }

    pub fn transposed(self) -> Self {
        Self([0, 1, 2].map(|row| {
            let [a, b, c] = [0, 1, 2].map(|column| self.0[column][row]);
            [a, b, c, 0.0]
        }))
    }

    pub fn times(self, other: Self) -> Self {
        Self(self.0.map(|row| {
            let [mut a, mut b, mut c, mut d] = [0.0, 0.0, 0.0, row[3]];
            for (weight, other_row) in row.iter().zip(other.0) {
                a += weight * other_row[0];
                b += weight * other_row[1];
                c += weight * other_row[2];
                d += weight * other_row[3];
            }
            [a, b, c, d]
        }))
    }

    pub fn point(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        self.0.map(|[a, b, c, d]| a * x + b * y + c * z + d)
    }

    pub fn direction(self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [p, q, r] = self.0.map(|[a, b, c, _]| [a, b, c]);
        let cofactors = [cross(q, r), cross(r, p), cross(p, q)];
        cofactors.map(|[a, b, c]| a * x + b * y + c * z)
    }
}

pub(crate) fn cross([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}

pub(crate) fn unit_vector(vector: [f32; 3]) -> Option<[f32; 3]> {
    let size = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    (size.is_finite() && size > 0.0).then(|| vector.map(|value| value / size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_close(one: [f32; 3], other: [f32; 3]) -> bool {
        one.iter().zip(other).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn move_rotate_and_scale_apply_in_the_order_of_the_format() {
        let diagonal = std::f32::consts::FRAC_1_SQRT_2;
        let transform = Matrix::compose(
            &[1.0, 2.0, 3.0],
            &[0.0, 0.0, diagonal, diagonal],
            &[2.0, 1.0, 1.0],
        );
        assert!(is_close(transform.point([1.0, 0.0, 0.0]), [1.0, 4.0, 3.0]));
    }

    #[test]
    fn translations_add_up_from_parent_to_child() {
        let parent = Matrix::compose(&[1.0, 0.0, 0.0], &[0.0, 0.0, 0.0, 1.0], &[2.0; 3]);
        let child = Matrix::compose(&[0.0, 1.0, 0.0], &[0.0, 0.0, 0.0, 1.0], &[1.0; 3]);
        assert!(is_close(
            parent.times(child).point([0.0; 3]),
            [1.0, 2.0, 0.0]
        ));
    }

    #[test]
    fn direction_stays_perpendicular_when_the_part_stretches() {
        let stretched = Matrix::compose(&[0.0; 3], &[0.0, 0.0, 0.0, 1.0], &[4.0, 1.0, 1.0]);
        let normal = unit_vector(stretched.direction([1.0, 1.0, 0.0])).unwrap();
        let edge = stretched.point([1.0, -1.0, 0.0]);
        let sum: f32 = normal.iter().zip(edge).map(|(a, b)| a * b).sum();
        assert!(sum.abs() < 1e-5);
    }
}

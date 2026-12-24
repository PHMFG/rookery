use crate::motion::bands::GridCell;

const SIDE: usize = 8;

const BAYER: [[u8; SIDE]; SIDE] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

pub(crate) fn bayer(column: usize, row: usize) -> f32 {
    (f32::from(BAYER[row % SIDE][column % SIDE]) + 0.5) / 64.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origin {
    Side(Side),
    Corner,
    Point { column: f32, row: f32 },
}

impl Origin {
    pub fn distance(self, cell: GridCell, grid: (usize, usize)) -> f32 {
        let (column, row) = (cell.column as f32, cell.row as f32);
        let last = |total: usize| total.saturating_sub(1) as f32;
        match self {
            Self::Side(Side::Left) => column,
            Self::Side(Side::Right) => last(grid.0) - column,
            Self::Side(Side::Up) => row,
            Self::Side(Side::Down) => last(grid.1) - row,
            Self::Corner => column + row,
            Self::Point { column: x, row: y } => (column + 0.5 - x).hypot(row + 0.5 - y),
        }
    }

    pub fn max_distance(self, grid: (usize, usize)) -> f32 {
        let ends = [
            (0, 0),
            (grid.0.saturating_sub(1), 0),
            (0, grid.1.saturating_sub(1)),
            (grid.0.saturating_sub(1), grid.1.saturating_sub(1)),
        ];
        ends.into_iter()
            .map(|(column, row)| self.distance(GridCell { column, row }, grid))
            .fold(0.0, f32::max)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Front {
    max_distance: f32,
    width: f32,
}

impl Front {
    pub fn new(largest: f32, width: f32) -> Self {
        Self {
            max_distance: largest,
            width,
        }
    }

    pub fn has_passed(&self, distance: f32, cell: GridCell, progress: f32) -> bool {
        let order = distance + self.width * bayer(cell.column, cell.row);
        order < progress * (self.max_distance + self.width)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Advance {
    pub origin: Origin,
    pub width: f32,
    pub progress: f32,
}

impl Advance {
    pub fn from_side(side: Side, width: f32, progress: f32) -> Self {
        Self {
            origin: Origin::Side(side),
            width,
            progress,
        }
    }

    pub fn from_point((column, row): (f32, f32), width: f32, progress: f32) -> Self {
        Self {
            origin: Origin::Point { column, row },
            width,
            progress,
        }
    }

    pub fn on_grid(self, grid: (usize, usize)) -> impl Fn(GridCell) -> bool + Copy {
        let front = Front::new(self.origin.max_distance(grid), self.width);
        move |cell| front.has_passed(self.origin.distance(cell, grid), cell, self.progress)
    }
}

pub(crate) fn in_band(distance: f32, cell: GridCell, half_width: f32) -> bool {
    bayer(cell.column, cell.row) < 1.0 - distance.abs() / half_width
}

pub(crate) fn in_ring(distance: f32, cell: GridCell, radius: f32, width: f32) -> bool {
    let inside = (radius - distance) / width;
    let density = 1.6 * (1.0 - (2.0 * inside - 1.0).abs());
    bayer(cell.column, cell.row) < density
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: (usize, usize) = (40, 7);

    fn passed_cells(advance: Advance) -> Vec<GridCell> {
        let has_passed = advance.on_grid(GRID);
        (0..GRID.1)
            .flat_map(|row| (0..GRID.0).map(move |column| GridCell { column, row }))
            .filter(|cell| has_passed(*cell))
            .collect()
    }

    #[test]
    fn matrix_has_each_order_exactly_once() {
        let mut orders: Vec<u8> = BAYER.into_iter().flatten().collect();
        orders.sort_unstable();
        assert_eq!(orders, (0..64).collect::<Vec<u8>>());
    }

    #[test]
    fn starts_with_no_cell_and_ends_with_all() {
        for origin in [
            Origin::Side(Side::Left),
            Origin::Side(Side::Right),
            Origin::Side(Side::Up),
            Origin::Side(Side::Down),
            Origin::Corner,
            Origin::Point {
                column: 3.0,
                row: 2.0,
            },
        ] {
            let at = |progress| Advance {
                origin,
                width: 8.0,
                progress,
            };
            assert!(passed_cells(at(0.0)).is_empty(), "{origin:?}");
            assert_eq!(passed_cells(at(1.0)).len(), 280, "{origin:?}");
        }
    }

    #[test]
    fn only_the_front_band_mixes() {
        let has_passed = Advance::from_side(Side::Left, 8.0, 0.5).on_grid(GRID);
        let at = |column| {
            (0..GRID.1)
                .filter(|row| has_passed(GridCell { column, row: *row }))
                .count()
        };
        let mixed = (0..GRID.0).filter(|column| !matches!(at(*column), 0 | 7));
        assert!(mixed.count() <= 8);
        assert_eq!((at(0), at(39)), (7, 0));
    }

    #[test]
    fn a_lit_cell_does_not_go_out_while_the_front_advances() {
        let mut before = Vec::new();
        for part in 0..=20 {
            let now = passed_cells(Advance::from_point((20.0, 3.5), 8.0, part as f32 / 20.0));
            assert!(before.iter().all(|cell| now.contains(cell)));
            before = now;
        }
    }

    #[test]
    fn the_ring_has_four_cells_and_an_empty_core() {
        let cell = GridCell { column: 0, row: 0 };
        assert!(in_ring(8.0, cell, 10.0, 4.0));
        assert!(!in_ring(5.0, cell, 10.0, 4.0));
        assert!(!in_ring(11.0, cell, 10.0, 4.0));
    }
}

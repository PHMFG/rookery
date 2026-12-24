use crate::motion::bands::GridCell;
use crate::motion::front::Front;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Departure {
    TopCorner,
    LeftSide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Outline {
    pub grid: (usize, usize),
    pub corner: usize,
    pub departure: Departure,
}

impl Outline {
    fn on_stroke(&self, cell: GridCell) -> bool {
        let border = |position: usize, total: usize| position.min(total - 1 - position);
        let (x, y) = (
            border(cell.column, self.grid.0),
            border(cell.row, self.grid.1),
        );
        x == 0 || y == 0 || (x < self.corner && y < self.corner)
    }

    fn perimeter(&self) -> f32 {
        2.0 * (self.grid.0 + self.grid.1) as f32
    }

    fn position(&self, cell: GridCell) -> f32 {
        let (width, height) = (self.grid.0 as f32, self.grid.1 as f32);
        let (x, y) = (cell.column as f32 + 0.5, cell.row as f32 + 0.5);
        let borders = [
            (y, x),
            (width - x, width + y),
            (height - y, 2.0 * width + height - x),
            (x, 2.0 * (width + height) - y),
        ];
        borders
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, position)| position)
    }

    fn distance(&self, cell: GridCell) -> f32 {
        match self.departure {
            Departure::LeftSide => cell.column as f32,
            Departure::TopCorner => {
                let position = self.position(cell);
                position.min(self.perimeter() - position)
            }
        }
    }

    fn max_distance(&self) -> f32 {
        match self.departure {
            Departure::LeftSide => self.grid.0.saturating_sub(1) as f32,
            Departure::TopCorner => self.perimeter() / 2.0,
        }
    }

    pub fn has_passed(self, width: f32, progress: f32) -> impl Fn(GridCell) -> bool + Copy {
        let front = Front::new(self.max_distance(), width);
        move |cell| self.on_stroke(cell) && front.has_passed(self.distance(cell), cell, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit_cells(departure: Departure, progress: f32) -> Vec<GridCell> {
        let outline = Outline {
            grid: (30, 20),
            corner: 3,
            departure,
        };
        let has_passed = outline.has_passed(8.0, progress);
        (0..20)
            .flat_map(|row| (0..30).map(move |column| GridCell { column, row }))
            .filter(|cell| has_passed(*cell))
            .collect()
    }

    #[test]
    fn at_the_end_the_whole_loop_is_lit_and_the_middle_is_not() {
        for departure in [Departure::TopCorner, Departure::LeftSide] {
            let lap = lit_cells(departure, 1.0);
            assert_eq!(lap.len(), 2 * (30 + 20) - 4 + 4 * 4);
            assert!(
                lap.iter()
                    .all(|cell| cell.column != 10 || cell.row == 0 || cell.row == 19)
            );
        }
    }

    #[test]
    fn from_the_corner_both_tips_move_together_and_meet_at_the_opposite_one() {
        let middle = lit_cells(Departure::TopCorner, 0.5);
        let has = |column, row| middle.contains(&GridCell { column, row });
        assert!(has(0, 0) && has(10, 0) && has(0, 10));
        assert!(!has(29, 19) && !has(29, 10));
    }

    #[test]
    fn from_the_side_both_strokes_run_to_the_right() {
        let middle = lit_cells(Departure::LeftSide, 0.5);
        let has = |column, row| middle.contains(&GridCell { column, row });
        assert!(has(0, 10) && has(8, 0) && has(8, 19));
        assert!(!has(29, 0) && !has(29, 19));
    }
}

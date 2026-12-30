use gpui::{Bounds, Pixels, Window, point};
use rookery_tokens::{Color, curve, duration, front};

use crate::motion::bands::GridCell;
use crate::motion::curve::progress;
use crate::motion::front::{Origin, Side, bayer};
use crate::motion::painting::{grid_of, paint_cell};
use crate::motion::playback::beats;
use crate::scale::UiScale;

const ONE_FALLS_IN: usize = 3;
const GRAVITY: f32 = 0.35;
const MAX_FALL: f32 = 14.0;

pub(crate) struct Unravel {
    grid: (usize, usize),
    beat: u32,
    path: Vec<f32>,
}

impl Unravel {
    pub fn new(area: Bounds<Pixels>, beat: u32, scale: UiScale) -> Self {
        let total = beats(duration::CONTENT);
        Self {
            grid: grid_of(area, scale),
            beat: beat.min(total),
            path: (0..=total)
                .map(|beat| progress(curve::EASE_IN, beat as f32 / total as f32))
                .collect(),
        }
    }

    fn order(&self, cell: GridCell) -> f32 {
        let origin = Origin::Side(Side::Down);
        let distance = origin.distance(cell, self.grid);
        (distance + front::SMALL * bayer(cell.column, cell.row))
            / (origin.max_distance(self.grid) + front::SMALL)
    }

    pub fn remains(&self, cell: GridCell) -> bool {
        self.order(cell) >= self.path[self.beat as usize]
    }

    fn fall(&self, cell: GridCell) -> Option<f32> {
        if !(cell.column * 2 + cell.row).is_multiple_of(ONE_FALLS_IN) {
            return None;
        }
        let order = self.order(cell);
        let detached_at = self.path.partition_point(|progress| *progress <= order);
        let falling = (self.beat as usize).checked_sub(detached_at)? as f32;
        let distance = (GRAVITY * falling * falling).round();
        (distance <= MAX_FALL).then_some(distance)
    }

    pub fn paint_falling(&self, area: Bounds<Pixels>, color: Color, window: &mut Window) {
        let side = UiScale::of(window).cell();
        for row in 0..self.grid.1 {
            for column in 0..self.grid.0 {
                let cell = GridCell { column, row };
                if let Some(fall) = self.fall(cell) {
                    let place = point(side * column as f32, side * (row as f32 + fall));
                    paint_cell(area.origin + place, color, window);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size};

    use super::*;

    fn unravel(beat: u32) -> Unravel {
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(120.0), px(80.0)));
        Unravel::new(area, beat, UiScale::default())
    }

    fn remaining(beat: u32) -> usize {
        let unravel = unravel(beat);
        (0..20)
            .flat_map(|row| (0..30).map(move |column| GridCell { column, row }))
            .filter(|cell| unravel.remains(*cell))
            .count()
    }

    #[test]
    fn vanishes_slowly_at_the_start_and_all_at_once_at_the_end() {
        assert_eq!((remaining(0), remaining(25)), (600, 0));
        assert!(remaining(12) > 480, "{}", remaining(12));
        assert!(remaining(22) > 120, "{}", remaining(22));
    }

    #[test]
    fn the_lower_one_lets_go_before_the_upper_one() {
        let middle = unravel(18);
        let at = |row| middle.remains(GridCell { column: 3, row });
        assert!(at(0) && !at(19));
    }

    #[test]
    fn one_in_three_falls_gaining_speed() {
        let detached = GridCell { column: 0, row: 18 };
        let falls: Vec<f32> = (0..=25)
            .filter_map(|beat| unravel(beat).fall(detached))
            .collect();
        assert!(falls.is_sorted() && falls.len() > 3);
        assert!(falls.windows(3).any(|q| q[2] - q[1] > q[1] - q[0]));
        let stuck = GridCell { column: 1, row: 18 };
        assert_eq!(unravel(24).fall(stuck), None);
    }
}

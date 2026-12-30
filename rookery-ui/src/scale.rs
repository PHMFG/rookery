use gpui::{Pixels, Rems, Window, px, rems};
use rookery_tokens::cell;

use crate::motion::curve::between;

const BASE: f32 = 16.0;

pub fn scaled(points: f32) -> Rems {
    rems(points / BASE)
}

pub(crate) fn rem_size(percent: u16) -> Pixels {
    px(BASE * f32::from(percent) / 100.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct UiScale(f32);

impl Default for UiScale {
    fn default() -> Self {
        Self(1.0)
    }
}

impl UiScale {
    pub fn of(window: &Window) -> Self {
        Self(f32::from(window.rem_size()) / BASE)
    }

    #[cfg(test)]
    pub fn from_percent(percent: u16) -> Self {
        Self(f32::from(rem_size(percent)) / BASE)
    }

    pub fn draw(self, points: f32) -> Pixels {
        px(points * self.0)
    }

    pub fn points(self, drawn: Pixels) -> f32 {
        f32::from(drawn) / self.0
    }

    pub fn between(self, from: Pixels, to: Pixels, progress: f32) -> Pixels {
        self.draw(between(self.points(from), self.points(to), progress))
    }

    pub fn cell(self) -> Pixels {
        self.draw(cell::MOTION)
    }

    pub fn cells(self, drawn: Pixels) -> f32 {
        self.points(drawn) / cell::MOTION
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_twice_the_size_every_measure_doubles_and_comes_back() {
        let twice = UiScale::from_percent(200);
        assert_eq!(twice.draw(12.0), px(24.0));
        assert_eq!(twice.points(px(24.0)), 12.0);
        assert_eq!(twice.cell(), px(8.0));
        assert_eq!(twice.cells(px(80.0)), 10.0);
        assert_eq!(scaled(12.0).to_pixels(px(32.0)), px(24.0));
    }

    #[test]
    fn a_spring_goes_past_the_end_in_proportion_to_the_size() {
        let past_the_end = |scale: UiScale| {
            let end = scale.draw(1000.0);
            scale.between(Pixels::ZERO, end, 1.08) - end
        };
        assert_eq!(past_the_end(UiScale::default()), px(12.0));
        assert_eq!(past_the_end(UiScale::from_percent(200)), px(24.0));
    }
}

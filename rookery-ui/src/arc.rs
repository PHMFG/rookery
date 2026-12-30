use std::time::Instant;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas, relative,
};
use rookery_tokens::{Color, ColorMode, curve, duration, radius};

use crate::appearance::ThemeExt;
use crate::motion::bands::GridCell;
use crate::motion::clock::{birth, now, on_beat};
use crate::motion::front::bayer;
use crate::motion::painting::{grid_of, paint_cells};
use crate::motion::playback::{Timeline, beats};
use crate::scale::UiScale;

const BANDS: usize = 4;
const HEIGHT: f32 = 0.42;
const STEPS: f32 = 4.5;
const PLAIN: f32 = 0.35;
const BEATS_BETWEEN_BANDS: u32 = 10;

fn band_timeline(index: usize, born_at: Instant) -> Timeline {
    let wait = BEATS_BETWEEN_BANDS * index as u32;
    let duration = beats(duration::BRAND) - BEATS_BETWEEN_BANDS * (BANDS as u32 - 1);
    Timeline::from_beats(duration, born_at + duration::BEAT * wait)
}

fn in_band(index: usize, height: f32, cell: GridCell, rise: f32) -> bool {
    let missing = (1.0 - rise) * (STEPS + 1.0);
    let progress = height * STEPS - missing - index as f32;
    ((progress - PLAIN) / (1.0 - PLAIN)) > bayer(cell.column, cell.row)
}

#[derive(IntoElement)]
pub struct Arc {
    id: ElementId,
    bands: [Color; BANDS],
}

impl Arc {
    pub fn new(id: impl Into<ElementId>, bands: [Color; BANDS]) -> Self {
        Self {
            id: id.into(),
            bands,
        }
    }
}

fn paint(area: Bounds<Pixels>, bands: [Color; BANDS], rises: [f32; BANDS], window: &mut Window) {
    let rows = grid_of(area, UiScale::of(window)).1.max(1) as f32;
    let in_it = |index: usize, cell: GridCell| {
        let height = (cell.row as f32 + 0.5) / rows;
        in_band(index, height, cell, rises[index])
    };
    for (index, color) in bands.into_iter().enumerate() {
        let lit = |cell| in_it(index, cell) && !(index + 1..BANDS).any(|above| in_it(above, cell));
        paint_cells(area, radius::WINDOW, color, lit, window);
    }
}

impl RenderOnce for Arc {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let born_at = birth(self.id, window, cx);
        let (bands, light) = (self.bands, cx.theme().mode == ColorMode::Light);
        canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                if !light {
                    return;
                }
                let now = now(cx);
                let timelines = std::array::from_fn(|index| {
                    born_at.map(|born_at| band_timeline(index, born_at))
                });
                let rises = timelines.map(|timeline: Option<Timeline>| {
                    timeline.map_or(1.0, |timeline| timeline.progress(curve::EASE_OUT, now))
                });
                paint(area, bands, rises, window);
                let next_tick = timelines
                    .into_iter()
                    .flatten()
                    .filter_map(|timeline| timeline.next_tick(now))
                    .min();
                on_beat(next_tick, window, cx);
            },
        )
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(relative(HEIGHT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn band_at(height: f32, rise: f32) -> usize {
        let cell = GridCell { column: 3, row: 5 };
        (0..BANDS)
            .filter(|index| in_band(*index, height, cell, rise))
            .count()
    }

    #[test]
    fn the_four_bands_sit_one_below_the_other() {
        assert_eq!(band_at(0.02, 1.0), 0);
        assert_eq!(band_at(0.24, 1.0), 1);
        assert_eq!(band_at(0.46, 1.0), 2);
        assert_eq!(band_at(0.68, 1.0), 3);
        assert_eq!(band_at(0.95, 1.0), 4);
    }

    #[test]
    fn at_the_start_nothing_shows_and_the_bands_leave_one_at_a_time() {
        assert_eq!(band_at(1.0, 0.0), 0);
        let born_at = Instant::now();
        let middle = born_at + duration::BEAT * 12;
        let advanced: Vec<u32> = (0..BANDS)
            .map(|index| band_timeline(index, born_at).beat(middle))
            .collect();
        assert_eq!(advanced, [13, 3, 0, 0]);
        let end = born_at + duration::BRAND;
        assert!((0..BANDS).all(|index| band_timeline(index, born_at).finished(end)));
    }
}

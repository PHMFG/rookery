use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, radius};

use crate::appearance::ThemeExt;
use crate::motion::bands::GridCell;
use crate::motion::clock::{birth, now, on_beat, on_next_frame};
use crate::motion::curve::{progress, span};
use crate::motion::entrance::fade_in;
use crate::motion::front::bayer;
use crate::motion::painting::{grid_of, paint_cells, paint_plain};
use crate::motion::playback::{Slide, Timeline};
use crate::scale::UiScale;

const HORIZONTAL: (f32, f32) = (0.0, 0.5);
const UPRIGHT: (f32, f32) = (0.25, 0.75);
const SMOOTH: (f32, f32) = (0.65, 1.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Strand {
    Nothing,
    Horizontal,
    Vertical,
    Plain,
}

fn arrived(position: usize, total: usize, from_start: bool, progress: f32) -> bool {
    let distance = if from_start {
        position
    } else {
        total - 1 - position
    };
    (distance as f32) < progress * total as f32
}

fn weave_at(cell: GridCell, grid: (usize, usize), time: f32) -> Strand {
    let part = |(start, end)| progress(curve::EASE_OUT, span(time, start, end));
    let GridCell { column, row } = cell;
    if bayer(column, row) < part(SMOOTH) {
        return Strand::Plain;
    }
    let overlay = (column + row).is_multiple_of(2);
    let upright = column.is_multiple_of(2)
        && arrived(row, grid.1, (column / 2).is_multiple_of(2), part(UPRIGHT));
    let horizontal = arrived(column, grid.0, row.is_multiple_of(2), part(HORIZONTAL));
    match (upright && overlay, horizontal) {
        (true, _) => Strand::Vertical,
        (false, true) => Strand::Horizontal,
        (false, false) => Strand::Nothing,
    }
}

#[derive(Clone, Copy)]
struct Colors {
    horizontal: Color,
    upright: Color,
    plain: Color,
}

fn paint(area: Bounds<Pixels>, radius: f32, time: f32, colors: Colors, window: &mut Window) {
    if time >= 1.0 {
        return paint_plain(area, radius, colors.plain, window);
    }
    let grid = grid_of(area, UiScale::of(window));
    for (strand, color) in [
        (Strand::Horizontal, colors.horizontal),
        (Strand::Vertical, colors.upright),
        (Strand::Plain, colors.plain),
    ] {
        let lit = |cell| weave_at(cell, grid, time) == strand;
        paint_cells(area, radius, color, lit, window);
    }
}

#[derive(IntoElement)]
pub struct Weave {
    id: ElementId,
    content: AnyElement,
    radius: f32,
    background: Option<Color>,
}

impl Weave {
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            radius: radius::CONTROL,
            background: None,
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn background(mut self, background: Color) -> Self {
        self.background = Some(background);
        self
    }
}

fn text_arrival(born_at: Option<Instant>, now: Instant) -> f32 {
    born_at.map_or(1.0, |born_at| {
        Slide::new(duration::TEXT, born_at + duration::CONTENT).progress(curve::EASE_OUT, now)
    })
}

impl RenderOnce for Weave {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = Colors {
            horizontal: theme.accent,
            upright: theme.accent_hover,
            plain: self.background.unwrap_or(theme.background.inset),
        };
        let born_at = birth(self.id, window, cx);
        let timeline = born_at.map(|born_at| Timeline::new(duration::CONTENT, born_at));
        let text = text_arrival(born_at, now(cx));
        if (f32::EPSILON..1.0).contains(&text) {
            on_next_frame(window);
        }
        let radius = self.radius;
        let weave_at = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let now = now(cx);
                let time = timeline.map_or(1.0, |timeline| timeline.fraction(now));
                paint(area, radius, time, colors, window);
                let from_weave = timeline.and_then(|timeline| timeline.next_tick(now));
                let for_text = born_at
                    .map(|born_at| born_at + duration::CONTENT + duration::BEAT)
                    .filter(|when| *when > now);
                on_beat(from_weave.or(for_text), window, cx);
            },
        );
        div()
            .relative()
            .child(weave_at.absolute().inset(px(0.0)))
            .child(fade_in(div().relative().child(self.content), text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: (usize, usize) = (40, 12);

    fn counts(time: f32, which: Strand) -> usize {
        (0..GRID.1)
            .flat_map(|row| (0..GRID.0).map(move |column| GridCell { column, row }))
            .filter(|cell| weave_at(*cell, GRID, time) == which)
            .count()
    }

    #[test]
    fn threads_enter_from_both_sides_alternately() {
        let at = |column, row| weave_at(GridCell { column, row }, GRID, 0.05);
        assert_eq!((at(0, 0), at(39, 0)), (Strand::Horizontal, Strand::Nothing));
        assert_eq!((at(0, 1), at(39, 1)), (Strand::Nothing, Strand::Horizontal));
    }

    #[test]
    fn the_weave_crosses_and_becomes_the_plain_background() {
        let middle = 0.62;
        assert!(counts(middle, Strand::Vertical) > 60 && counts(middle, Strand::Horizontal) > 200);
        assert_eq!(counts(1.0, Strand::Plain), GRID.0 * GRID.1);
        assert_eq!(counts(0.0, Strand::Nothing), GRID.0 * GRID.1);
    }
}

use gpui::{
    App, Bounds, IntoElement, Pixels, Point, RenderOnce, Styled, Window, canvas, point, px,
};
use rookery_tokens::{Color, ColorMode, Theme, cell, curve, front};

use crate::appearance::{
    StagePart, ThemeExt, final_theme, glyph_flight, nightfall, nightfall_side, stage_part,
};
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat};
use crate::motion::front::{Front, Side};
use crate::motion::painting::{paint_cells, paint_plain};
use crate::stage::glyph_position;

type Shade = fn(&Theme) -> Color;

#[derive(IntoElement)]
pub struct Backdrop {
    tone: Shade,
    radius: f32,
    plate_only: bool,
}

impl Backdrop {
    pub fn new(tone: fn(&Theme) -> Color) -> Self {
        Self {
            tone,
            radius: 0.0,
            plate_only: false,
        }
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub(crate) fn on_plate(mut self) -> Self {
        self.plate_only = true;
        self
    }
}

fn on_window_grid(area: Bounds<Pixels>, cell: GridCell) -> (GridCell, Point<f32>) {
    let start = |side: Pixels| f32::from(side) / cell::MOTION;
    let (x, y) = (
        start(area.left()) + cell.column as f32,
        start(area.top()) + cell.row as f32,
    );
    let in_window = GridCell {
        column: x.max(0.0) as usize,
        row: y.max(0.0) as usize,
    };
    (in_window, Point { x, y })
}

fn to_cells(size: Pixels) -> f32 {
    f32::from(size) / cell::MOTION
}

pub(crate) fn paint_backdrop(
    area: Bounds<Pixels>,
    radius: f32,
    tone: Shade,
    plate_only: bool,
    window: &mut Window,
    cx: &App,
) {
    let now = now(cx);
    let color = tone(&cx.theme());
    if stage_part(cx).is_some()
        && let Some(nightfall) = nightfall(cx)
    {
        let (before, after) = (tone(&nightfall.before), tone(&final_theme(cx)));
        let height = to_cells(window.viewport_size().height);
        let front = Front::new(height, front::WINDOW);
        let progress = nightfall.timeline.progress(curve::S, now);
        let side = nightfall_side(&nightfall);
        let lit = |cell| {
            let (in_window, place) = on_window_grid(area, cell);
            let distance = match side {
                Side::Down => height - place.y - 1.0,
                _ => place.y,
            };
            front.has_passed(distance.max(0.0), in_window, progress)
        };
        paint_plain(area, radius, before, window);
        paint_cells(area, radius, after, lit, window);
        return;
    }
    let Some(glyph_flight) = glyph_flight(cx).filter(|_| stage_part(cx) != Some(StagePart::Ghost))
    else {
        return paint_plain(area, radius, color, window);
    };
    let after = final_theme(cx);
    if after.mode == ColorMode::Dark && !plate_only {
        return paint_plain(area, radius, tone(&after), window);
    }
    let middle = glyph_position(window, cx).unwrap_or_else(|| point(px(0.0), px(0.0)));
    let (x, y) = (to_cells(middle.x), to_cells(middle.y));
    let screen = window.viewport_size();
    let largest = (to_cells(screen.width) - x).hypot(to_cells(screen.height) - y);
    let front = Front::new(largest, front::MEDIUM);
    let progress = glyph_flight.timeline.progress(curve::S, now);
    let lit = |cell| {
        let (in_window, place) = on_window_grid(area, cell);
        let distance = (place.x + 0.5 - x).hypot(place.y + 0.5 - y);
        front.has_passed(distance, in_window, progress)
    };
    paint_plain(area, radius, tone(&glyph_flight.before), window);
    paint_cells(area, radius, tone(&after), lit, window);
    on_beat(glyph_flight.timeline.next_tick(now), window, cx);
}

impl RenderOnce for Backdrop {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Self {
            tone,
            radius,
            plate_only,
        } = self;
        canvas(
            |_, _, _| (),
            move |area, (), window, cx| paint_backdrop(area, radius, tone, plate_only, window, cx),
        )
        .absolute()
        .inset(px(0.0))
    }
}

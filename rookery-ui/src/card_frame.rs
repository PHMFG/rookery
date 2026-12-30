use std::time::Instant;

use gpui::{
    App, BorderStyle, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas,
    point, px, quad, size, transparent_black,
};
use rookery_tokens::{Color, cell, curve, duration, front, height, radius, stroke};

use crate::appearance::{ThemeExt, glyph, to_hsla};
use crate::motion::clock::{now, on_beat, still};
use crate::motion::front::Advance;
use crate::motion::outline::Departure;
use crate::motion::painting::{
    Stroke, clip, grid_of, paint_cells, paint_plain, paint_stroke, run_stroke,
};
use crate::motion::playback::Timeline;
use crate::scale::{UiScale, scaled};
use crate::size;
use crate::switch::CheckState;

const GLYPH_SIDE: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    check_state: CheckState,
    timeline: Option<Timeline>,
}

impl Landing {
    pub fn at_rest(check_state: CheckState) -> Self {
        Self {
            check_state,
            timeline: None,
        }
    }

    pub fn mark(&mut self, check_state: CheckState, now: Instant, still: bool) {
        if check_state != self.check_state {
            let animates = check_state != CheckState::Empty && !still;
            self.timeline = animates.then(|| Timeline::new(duration::SWAP, now));
            self.check_state = check_state;
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }

    pub fn progress(&self, now: Instant) -> f32 {
        self.timeline
            .map_or(1.0, |timeline| timeline.progress(curve::EASE_OUT, now))
    }

    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        self.timeline.and_then(|timeline| timeline.next_tick(now))
    }
}

pub(crate) fn paint_box(
    area: Bounds<Pixels>,
    check_state: CheckState,
    progress: f32,
    window: &mut Window,
    cx: &App,
) {
    let theme = cx.theme();
    let is_empty = Stroke {
        radius: radius::CELL,
        thickness: stroke::THIN,
        color: theme.border.strong,
    };
    if check_state == CheckState::Empty {
        return paint_stroke(area, &is_empty, window);
    }
    let scale = UiScale::of(window);
    let grid = grid_of(area, scale);
    let middle = (grid.0 as f32 / 2.0, grid.1 as f32 / 2.0);
    let elapsed = Advance::from_point(middle, front::SMALL, progress).on_grid(grid);
    if progress < 1.0 {
        paint_stroke(area, &is_empty, window);
    }
    paint_cells(area, radius::CELL, theme.accent, elapsed, window);
    let drawing = area.dilate(scale.draw((GLYPH_SIDE - height::CHIP) / 2.0));
    let dash = Bounds::new(
        point(
            drawing.left(),
            area.center().y - scale.draw(cell::ICON / 2.0),
        ),
        size(scale.draw(GLYPH_SIDE), scale.draw(cell::ICON)),
    );
    let (glyph, color) = (glyph(cx), theme.on_accent);
    clip(area, elapsed, window, |window| match check_state {
        CheckState::Empty => {}
        CheckState::Partial => paint_plain(dash, 0.0, color, window),
        CheckState::Checked => glyph.paint(drawing, color, window),
    });
}

pub(crate) fn paint_ring(
    element: Bounds<Pixels>,
    element_radius: f32,
    progress: f32,
    window: &mut Window,
    cx: &App,
) {
    let outside = size::RING + size::RING_GAP;
    let ring = Stroke {
        radius: element_radius + outside,
        thickness: size::RING,
        color: crate::control::ring_color(window, cx),
    };
    let area = element.dilate(UiScale::of(window).draw(outside));
    run_stroke(area, &ring, Departure::TopCorner, progress, window);
}

#[derive(IntoElement)]
pub(crate) struct CardChoice {
    id: ElementId,
    check_state: CheckState,
}

impl CardChoice {
    pub fn new(id: ElementId, selected: bool) -> Self {
        let check_state = if selected {
            CheckState::Checked
        } else {
            CheckState::Empty
        };
        Self { id, check_state }
    }
}

pub(crate) fn round_corners(
    area: Bounds<Pixels>,
    radius: f32,
    background: Color,
    window: &mut Window,
) {
    let corner = UiScale::of(window).draw(radius);
    window.paint_quad(quad(
        area.dilate(corner),
        corner * 2.0,
        transparent_black(),
        corner,
        to_hsla(background),
        BorderStyle::Solid,
    ));
}

pub(crate) fn paint_choice(photo: Bounds<Pixels>, progress: f32, window: &mut Window, cx: &App) {
    let scale = UiScale::of(window);
    let (indent, side) = (scale.draw(size::CORNER_INSET), scale.draw(height::CHIP));
    let frame = Bounds::new(photo.origin + point(indent, indent), size(side, side));
    paint_ring(photo, radius::CONTROL, progress, window, cx);
    paint_box(frame, CheckState::Checked, progress, window, cx);
}

impl RenderOnce for CardChoice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let check_state = self.check_state;
        let landing = window.use_keyed_state(self.id, cx, |_, _| Landing::at_rest(check_state));
        canvas(
            |_, _, _| (),
            move |photo, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let (progress, next_tick) = landing.update(cx, |landing, _| {
                    landing.mark(check_state, now, still);
                    (landing.progress(now), landing.next_tick(now))
                });
                if check_state == CheckState::Checked {
                    paint_choice(photo, progress, window, cx);
                }
                on_beat(next_tick, window, cx);
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

#[derive(IntoElement)]
pub(crate) struct Frame {
    id: ElementId,
    check_state: CheckState,
}

impl Frame {
    pub fn new(id: ElementId, check_state: CheckState) -> Self {
        Self { id, check_state }
    }
}

impl RenderOnce for Frame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let check_state = self.check_state;
        let landing = window.use_keyed_state(self.id, cx, |_, _| Landing::at_rest(check_state));
        canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let (progress, next_tick) = landing.update(cx, |landing, _| {
                    landing.mark(check_state, now, still);
                    (landing.progress(now), landing.next_tick(now))
                });
                paint_box(area, check_state, progress, window, cx);
                on_beat(next_tick, window, cx);
            },
        )
        .flex_none()
        .size(scaled(height::CHIP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::bands::GridCell;

    #[test]
    fn checking_animates_and_unchecking_vanishes_at_once() {
        let start = Instant::now();
        let mut landing = Landing::at_rest(CheckState::Empty);
        landing.mark(CheckState::Checked, start, false);
        assert!(landing.progress(start) < 1.0);
        assert!(landing.next_tick(start).is_some());
        landing.mark(CheckState::Empty, start, false);
        assert_eq!(
            (landing.progress(start), landing.next_tick(start)),
            (1.0, None)
        );
    }

    #[test]
    fn with_reduced_motion_the_mark_appears_ready() {
        let start = Instant::now();
        let mut landing = Landing::at_rest(CheckState::Empty);
        landing.mark(CheckState::Checked, start, true);
        assert_eq!(
            (landing.progress(start), landing.next_tick(start)),
            (1.0, None)
        );
    }

    #[test]
    fn the_middle_cell_lights_before_the_corner() {
        let elapsed = Advance::from_point((2.5, 2.5), front::SMALL, 0.35).on_grid((5, 5));
        let at = |column, row| elapsed(GridCell { column, row });
        assert!(at(2, 2));
        assert!(!at(0, 0) && !at(4, 4));
    }
}

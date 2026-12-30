use std::f32::consts::{PI, TAU};

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, canvas,
    div, point,
};
use rookery_tokens::{Color, cell, curve, duration, text};

use crate::appearance::{GlyphFlight, ThemeExt, glyph, glyph_flight, to_hsla, with_style};
use crate::glyph::Glyph;
use crate::motion::clock::{now, on_beat, on_next_frame};
use crate::motion::curve::progress;
use crate::motion::painting::paint_cell;
use crate::motion::playback::fraction;
use crate::scale::{UiScale, scaled};
use crate::stage::mark_glyph;

const SIDE: f32 = 5.0;
const FLIGHT_HEIGHT: f32 = 1.4;

fn position_in_the_air(from: (usize, usize), to: (usize, usize), progress: f32) -> (f32, f32) {
    let middle = (SIDE - 1.0) / 2.0;
    let between =
        |from: usize, to: usize| from as f32 + (to as f32 - from as f32) * progress - middle;
    let (x, y) = (between(from.0, to.0), between(from.1, to.1));
    let (sine, cosine) = (TAU * progress).sin_cos();
    let opening = 1.0 + FLIGHT_HEIGHT * (PI * progress).sin();
    (
        middle + (x * cosine - y * sine) * opening,
        middle + (x * sine + y * cosine) * opening,
    )
}

fn cells_in_flight(before: Glyph, after: Glyph, progress: f32) -> Vec<(f32, f32)> {
    let (from, to): (Vec<_>, Vec<_>) = (before.filled().collect(), after.filled().collect());
    if from.is_empty() || to.is_empty() {
        return Vec::new();
    }
    (0..from.len().max(to.len()))
        .map(|number| {
            position_in_the_air(from[number % from.len()], to[number % to.len()], progress)
        })
        .collect()
}

#[derive(IntoElement)]
pub(crate) struct PlateGlyph {
    color: Color,
}

impl PlateGlyph {
    pub fn new(color: Color) -> Self {
        Self { color }
    }
}

impl RenderOnce for PlateGlyph {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let color = self.color;
        canvas(
            |area, window, cx| mark_glyph(area.center(), window, cx),
            move |area, (), window, cx| {
                let Some(glyph_flight) = glyph_flight(cx) else {
                    return glyph(cx).paint(area, color, window);
                };
                let progress = glyph_flight.timeline.progress(curve::S, now(cx));
                let side = UiScale::of(window).cell();
                let step = |cells: f32| side * cells.round();
                for (x, y) in cells_in_flight(glyph_flight.glyph_before, glyph(cx), progress) {
                    paint_cell(area.origin + point(step(x), step(y)), color, window);
                }
                on_beat(glyph_flight.timeline.next_tick(now(cx)), window, cx);
            },
        )
        .flex_none()
        .size(scaled(cell::MOTION * SIDE))
    }
}

struct Names {
    current: SharedString,
    before: Option<SharedString>,
}

fn name_opacity(glyph_flight: &GlyphFlight, cx: &App) -> (bool, f32) {
    let elapsed =
        now(cx).saturating_duration_since(glyph_flight.timeline.end() - duration::CROSSING);
    let leaving = 1.0 - progress(curve::EASE_OUT, fraction(elapsed, duration::TEXT));
    if leaving > 0.0 {
        return (true, leaving);
    }
    let wait = duration::CROSSING.saturating_sub(duration::TEXT);
    let entering = fraction(elapsed.saturating_sub(wait), duration::TEXT);
    (false, progress(curve::EASE_OUT, entering))
}

#[derive(IntoElement)]
pub(crate) struct PlateName {
    id: ElementId,
    name: SharedString,
}

impl PlateName {
    pub fn new(id: ElementId, name: SharedString) -> Self {
        Self { id, name }
    }
}

impl RenderOnce for PlateName {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self.name;
        let names = window.use_keyed_state(self.id, cx, |_, _| Names {
            current: name.clone(),
            before: None,
        });
        let before = names.update(cx, |names, _| {
            if names.current != name {
                names.before = Some(std::mem::replace(&mut names.current, name.clone()));
            }
            names.before.clone()
        });
        let (name, opacity) = match (glyph_flight(cx), before) {
            (Some(glyph_flight), Some(before)) => {
                on_next_frame(window);
                let (leaving, opacity) = name_opacity(&glyph_flight, cx);
                (if leaving { before } else { name }, opacity)
            }
            (Some(_), None) | (None, _) => (name, 1.0),
        };
        with_style(div(), text::BRAND_SMALL)
            .min_w_0()
            .truncate()
            .opacity(opacity)
            .text_color(to_hsla(cx.theme().on_accent))
            .child(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FROM: Glyph = Glyph::new([0b11111, 0b10001, 0b10101, 0b10001, 0b11111]);
    const TO: Glyph = Glyph::new([0b10101, 0b01010, 0b10101, 0b01010, 0b10101]);

    fn landed(progress: f32) -> Vec<(usize, usize)> {
        let mut cells: Vec<_> = cells_in_flight(FROM, TO, progress)
            .into_iter()
            .map(|(x, y)| (x.round() as usize, y.round() as usize))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        cells
    }

    fn filled(glyph: Glyph) -> Vec<(usize, usize)> {
        let mut filled: Vec<_> = glyph.filled().collect();
        filled.sort_unstable();
        filled
    }

    #[test]
    fn leaves_as_one_glyph_and_lands_as_the_other() {
        assert_eq!(FROM.filled().count(), 17);
        assert_eq!(landed(0.0), filled(FROM));
        assert_eq!(landed(1.0), filled(TO));
    }

    #[test]
    fn in_mid_flight_the_cells_spread_apart() {
        let far = |progress| {
            cells_in_flight(FROM, TO, progress)
                .into_iter()
                .map(|(x, y)| (x - 2.0).hypot(y - 2.0))
                .fold(0.0, f32::max)
        };
        assert!(far(0.5) > 1.5 * far(0.0));
    }
}

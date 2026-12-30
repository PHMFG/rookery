use std::time::Instant;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, Styled, Window, canvas, point, size,
};
use rookery_tokens::{Color, curve, duration, front, height, radius, space};

use crate::appearance::ThemeExt;
use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::curve::between;
use crate::motion::front::{Advance, Side};
use crate::motion::painting::{clip, grid_of, paint_cells, paint_plain};
use crate::motion::playback::{Slide, Timeline};
use crate::scale::{UiScale, scaled};
use crate::switch::SwitchState;

pub(crate) const WIDTH: f32 = 36.0;
const KNOB_SIDE: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    from: f32,
    slide: Slide,
}

struct Trail {
    knob: SwitchState,
    color: Option<Timeline>,
    run: Option<Run>,
}

fn stop_position(knob: SwitchState) -> f32 {
    match knob {
        SwitchState::Off => space::S4,
        SwitchState::On => WIDTH - space::S4 - KNOB_SIDE,
    }
}

impl Trail {
    fn at_rest(knob: SwitchState) -> Self {
        Self {
            knob,
            color: None,
            run: None,
        }
    }

    fn move_to(&mut self, knob: SwitchState, now: Instant, still: bool) {
        if still {
            *self = Self::at_rest(knob);
        } else if knob != self.knob {
            let from = self.position(now);
            self.color = Some(match self.color {
                Some(mut color) => {
                    color.reverse(now);
                    color
                }
                None if knob == SwitchState::On => Timeline::new(duration::SWAP, now),
                None => {
                    let mut color = Timeline::at_end(duration::SWAP, now);
                    color.reverse(now);
                    color
                }
            });
            self.run = Some(Run {
                from,
                slide: Slide::new(duration::SWAP, now),
            });
            self.knob = knob;
        }
        self.color = self.color.filter(|color| !color.finished(now));
        self.run = self.run.filter(|run| !run.slide.finished(now));
    }

    fn position(&self, now: Instant) -> f32 {
        let end = stop_position(self.knob);
        self.run.map_or(end, |run| {
            between(run.from, end, run.slide.progress(curve::SPRING, now))
        })
    }

    fn progress(&self, now: Instant) -> f32 {
        match (self.color, self.knob) {
            (Some(color), _) => color.progress(curve::S, now),
            (None, SwitchState::Off) => 0.0,
            (None, SwitchState::On) => 1.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Colors {
    track: Color,
    knob: Color,
}

#[derive(IntoElement)]
pub(crate) struct Track {
    id: ElementId,
    knob: SwitchState,
}

impl Track {
    pub fn new(id: ElementId, knob: SwitchState) -> Self {
        Self { id, knob }
    }
}

fn paint(
    area: Bounds<Pixels>,
    (x, progress): (f32, f32),
    [desligada, ligada]: [Colors; 2],
    window: &mut Window,
) {
    let scale = UiScale::of(window);
    let side = scale.draw(KNOB_SIDE);
    let corner = point(scale.draw(x), scale.draw(space::S4));
    let knob = Bounds::new(area.origin + corner, size(side, side));
    let elapsed =
        Advance::from_side(Side::Left, front::SMALL, progress).on_grid(grid_of(area, scale));
    paint_plain(area, radius::CONTROL, desligada.track, window);
    paint_cells(area, radius::CONTROL, ligada.track, elapsed, window);
    paint_plain(knob, radius::CELL, desligada.knob, window);
    clip(area, elapsed, window, |window| {
        paint_plain(knob, radius::CELL, ligada.knob, window);
    });
}

impl RenderOnce for Track {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let knob = self.knob;
        let trail = window.use_keyed_state(self.id, cx, |_, _| Trail::at_rest(knob));
        let theme = cx.theme();
        let colors = [
            Colors {
                track: theme.border.strong,
                knob: theme.background.panel,
            },
            Colors {
                track: theme.accent,
                knob: theme.on_accent,
            },
        ];
        canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let (place, next_tick, running) = trail.update(cx, |trail, _| {
                    trail.move_to(knob, now, still);
                    (
                        (trail.position(now), trail.progress(now)),
                        trail.color.and_then(|color| color.next_tick(now)),
                        trail.run.is_some(),
                    )
                });
                paint(area, place, colors, window);
                on_beat(next_tick, window, cx);
                if running {
                    on_next_frame(window);
                }
            },
        )
        .flex_none()
        .w(scaled(WIDTH))
        .h(scaled(height::CHIP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_overshoots_a_little_without_touching_the_border() {
        let start = Instant::now();
        let mut trail = Trail::at_rest(SwitchState::Off);
        trail.move_to(SwitchState::On, start, false);
        let positions: Vec<f32> = (0..=14)
            .map(|beat| trail.position(start + duration::BEAT * beat))
            .collect();
        assert_eq!(positions[0], 4.0);
        assert!(positions.iter().any(|x| *x > 20.5));
        assert!(positions.iter().all(|x| *x + KNOB_SIDE < WIDTH));
    }

    #[test]
    fn turning_off_midway_returns_from_the_beat_and_place_it_was_at() {
        let start = Instant::now();
        let mut trail = Trail::at_rest(SwitchState::Off);
        trail.move_to(SwitchState::On, start, false);
        let middle = start + duration::BEAT * 5;
        let (x, color) = (trail.position(middle), trail.progress(middle));
        trail.move_to(SwitchState::Off, middle, false);
        assert_eq!(trail.position(middle), x);
        assert!(trail.progress(middle) < color);
        let end = middle + duration::SWAP;
        trail.move_to(SwitchState::Off, end, false);
        assert_eq!((trail.position(end), trail.progress(end)), (4.0, 0.0));
        assert!(trail.color.is_none() && trail.run.is_none());
    }

    #[test]
    fn with_reduced_motion_the_knob_appears_at_the_end() {
        let start = Instant::now();
        let mut trail = Trail::at_rest(SwitchState::Off);
        trail.move_to(SwitchState::On, start, true);
        assert_eq!((trail.position(start), trail.progress(start)), (20.0, 1.0));
    }
}

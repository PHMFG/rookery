use std::time::Instant;

use gpui::{App, Bounds, ElementId, IntoElement, Pixels, Styled, Window, canvas, point};
use rookery_tokens::{Color, curve, duration};

use crate::control::State;
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::{now, on_beat, still};
use crate::motion::curve::{progress, span};
use crate::motion::painting::paint_cell;
use crate::motion::playback::{Timeline, beats};
use crate::scale::UiScale;

const SLACK: f32 = 16.0;
const FULL_STAR_BEAT: u32 = 4;
const DIRECTIONS: [(f32, f32); 4] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
const NEAR: f32 = 2.5;
const FAR: f32 = 5.5;
const RADIUS_CELLS: u8 = 2;

pub(crate) struct Sparkle {
    state: State,
    timeline: Option<Timeline>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moment {
    pub full: bool,
    timeline: Option<Timeline>,
}

impl Sparkle {
    fn change(&mut self, state: State, now: Instant, still: bool) {
        if state != self.state {
            let started = state == State::Active && !still;
            self.timeline = started.then(|| Timeline::new(duration::CONTENT, now));
            self.state = state;
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }

    fn moment(&self, now: Instant) -> Moment {
        let early = self
            .timeline
            .is_some_and(|timeline| timeline.beat(now) < FULL_STAR_BEAT);
        Moment {
            full: self.state == State::Active && !early,
            timeline: self.timeline,
        }
    }

    pub fn at(id: ElementId, state: State, window: &mut Window, cx: &mut App) -> Moment {
        let sparkle = window.use_keyed_state(id, cx, |_, _| Self {
            state,
            timeline: None,
        });
        let (now, still) = (now(cx), still(cx));
        let moment = sparkle.update(cx, |sparkle, _| {
            sparkle.change(state, now, still);
            sparkle.moment(now)
        });
        let next_tick = moment.timeline.and_then(|timeline| timeline.next_tick(now));
        on_beat(next_tick, window, cx);
        moment
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Spark {
    Ray,
    Point,
}

fn sparks(time: f32) -> Vec<(Spark, f32, f32)> {
    let start = FULL_STAR_BEAT as f32 / beats(duration::CONTENT) as f32;
    let part = span(time, start, 1.0);
    if part <= 0.0 || part >= 1.0 {
        return Vec::new();
    }
    let distance = NEAR + (FAR - NEAR) * progress(curve::EASE_OUT, part);
    let whole_cells = (f32::from(RADIUS_CELLS) * (1.0 - part) * 1.5).ceil() as u8;
    let rays = DIRECTIONS.into_iter().flat_map(move |(x, y)| {
        (0..whole_cells.min(RADIUS_CELLS)).map(move |cell| {
            let on = distance - f32::from(cell);
            (Spark::Ray, x * on, y * on)
        })
    });
    let points = DIRECTIONS
        .into_iter()
        .enumerate()
        .filter(move |(index, _)| part < 0.6 + 0.1 * *index as f32)
        .map(move |(_, (x, y))| {
            let on = distance * 0.75;
            (Spark::Point, (x - y) * on, (x + y) * on)
        });
    rays.chain(points).collect()
}

fn paint(area: Bounds<Pixels>, time: f32, radius: Color, dot_color: Color, window: &mut Window) {
    let side = UiScale::of(window).cell();
    let middle = area.center() - point(side / 2.0, side / 2.0);
    for (spark, x, y) in sparks(time) {
        let step = |cells: f32| side * cells.round();
        let color = match spark {
            Spark::Ray => radius,
            Spark::Point => dot_color,
        };
        paint_cell(middle + point(step(x), step(y)), color, window);
    }
}

impl Moment {
    pub fn sparks(self, radius: Color, point: Color) -> Option<impl IntoElement> {
        let timeline = self.timeline?;
        let drawing = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                paint(area, timeline.fraction(now(cx)), radius, point, window);
            },
        );
        Some(suspend(
            drawing.size_full(),
            Placement::Around(SLACK),
            Layer::Notice,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_star_is_full_on_the_fourth_beat() {
        let start = Instant::now();
        let mut sparkle = Sparkle {
            state: State::Normal,
            timeline: None,
        };
        sparkle.change(State::Active, start, false);
        let full = |beat| sparkle.moment(start + duration::BEAT * beat).full;
        assert_eq!([0, 1, 2, 3].map(full), [false, false, false, true]);
    }

    #[test]
    fn unchecking_does_not_sparkle() {
        let start = Instant::now();
        let mut sparkle = Sparkle {
            state: State::Active,
            timeline: None,
        };
        sparkle.change(State::Normal, start, false);
        assert_eq!(
            sparkle.moment(start),
            Moment {
                full: false,
                timeline: None
            }
        );
    }

    #[test]
    fn four_rays_and_four_dots_burst_and_vanish() {
        let counts = |time, which| {
            sparks(time)
                .iter()
                .filter(|(spark, _, _)| *spark == which)
                .count()
        };
        assert_eq!((counts(0.2, Spark::Ray), counts(0.2, Spark::Point)), (8, 4));
        assert!(counts(0.9, Spark::Ray) < 8);
        assert!(sparks(1.0).is_empty() && sparks(0.0).is_empty());
    }
}

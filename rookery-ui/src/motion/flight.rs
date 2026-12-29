use std::time::Instant;

use gpui::{Bounds, Pixels, Point, Window, point};
use rookery_tokens::{Color, cell, curve, duration};

use crate::motion::curve::{progress, span};
use crate::motion::painting::paint_cell;
use crate::motion::playback::Timeline;
use crate::scale::UiScale;

const CELLS: usize = 60;
const GOLDEN_ANGLE: f32 = 0.618_034;
const TIME_IN_AIR: f32 = 0.72;
const ARC: f32 = 0.22;
const NEST: f32 = 2.0;

#[derive(Clone, Debug)]
pub(crate) struct Flight {
    origin: Bounds<Pixels>,
    arrival: Point<Pixels>,
    colors: [Color; 3],
    timeline: Timeline,
}

fn jitter(number: usize) -> f32 {
    (number as f32 * GOLDEN_ANGLE).fract()
}

impl Flight {
    pub fn new(
        departure: Bounds<Pixels>,
        arrival: Point<Pixels>,
        colors: [Color; 3],
        now: Instant,
    ) -> Self {
        Self {
            origin: departure,
            arrival,
            colors,
            timeline: Timeline::new(duration::CROSSING, now),
        }
    }

    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        self.timeline.next_tick(now)
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.timeline.finished(now)
    }

    fn place(&self, number: usize, time: f32, scale: UiScale) -> Option<Point<f32>> {
        let exit = (1.0 - TIME_IN_AIR) * number as f32 / CELLS as f32;
        let part = span(time, exit, exit + TIME_IN_AIR);
        if part >= 1.0 {
            return None;
        }
        let progress = progress(curve::S, part);
        let to_f32 = |size: Pixels| scale.points(size);
        let (x0, y0) = (
            to_f32(self.origin.left()) + to_f32(self.origin.size.width) * jitter(number * 3 + 1),
            to_f32(self.origin.top()) + to_f32(self.origin.size.height) * jitter(number * 5 + 2),
        );
        let scatter = |number| (jitter(number) - 0.5) * 2.0 * NEST * cell::MOTION;
        let (x1, y1) = (
            to_f32(self.arrival.x) + scatter(number * 7 + 3),
            to_f32(self.arrival.y) + scatter(number * 11 + 4),
        );
        let distance = (x1 - x0).hypot(y1 - y0);
        let height = ARC * distance * (0.6 + 0.8 * jitter(number * 13 + 5));
        let rise = height * 4.0 * progress * (1.0 - progress);
        Some(Point {
            x: x0 + (x1 - x0) * progress,
            y: y0 + (y1 - y0) * progress - rise,
        })
    }

    pub fn paint(&self, now: Instant, window: &mut Window) {
        let (time, scale) = (self.timeline.fraction(now), UiScale::of(window));
        for number in 0..CELLS {
            let Some(place) = self.place(number, time, scale) else {
                continue;
            };
            let snap_to_grid = |side: f32| scale.cell() * (side / cell::MOTION).round();
            let color = self.colors[number % self.colors.len()];
            paint_cell(
                point(snap_to_grid(place.x), snap_to_grid(place.y)),
                color,
                window,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size};
    use rookery_tokens::neutral;

    use super::*;

    fn flight(now: Instant) -> Flight {
        let departure = Bounds::new(point(px(400.0), px(200.0)), size(px(160.0), px(120.0)));
        Flight::new(
            departure,
            point(px(20.0), px(300.0)),
            [neutral::N300, neutral::N500, neutral::N700],
            now,
        )
    }

    #[test]
    fn all_leave_the_card_and_land_near_the_folder() {
        let flight = flight(Instant::now());
        for number in 0..CELLS {
            let exit = flight
                .place(number, 0.0, UiScale::default())
                .expect("has not arrived yet");
            let landing_point = point(px(exit.x), px(exit.y));
            assert!(flight.origin.contains(&landing_point), "{number}");
            assert!(flight.place(number, 1.0, UiScale::default()).is_none());
        }
    }

    #[test]
    fn path_is_an_arc_above_the_straight_line() {
        let flight = flight(Instant::now());
        let middle = flight
            .place(0, TIME_IN_AIR * 0.45, UiScale::default())
            .expect("is in the air");
        assert!(middle.y < 200.0);
    }

    #[test]
    fn they_take_off_slowly_and_cross_fast() {
        let flight = flight(Instant::now());
        let at = |time| {
            flight
                .place(0, time, UiScale::default())
                .map_or(0.0, |place| place.x)
        };
        let (start, middle) = (at(0.0) - at(0.05), at(0.30) - at(0.35));
        assert!(middle > 3.0 * start);
    }
}

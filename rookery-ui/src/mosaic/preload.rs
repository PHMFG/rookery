use std::ops::Range;
use std::time::{Duration, Instant};

pub(super) const REST_DELAY: Duration = Duration::from_millis(250);
const SCREENS_AHEAD: f64 = 0.5;
const SCREENS_BEHIND: f64 = 0.15;
const SCREENS_AT_REST: f64 = 0.35;

#[derive(Clone, Copy)]
enum Direction {
    Up,
    Down,
}

#[derive(Default)]
pub(super) struct Preload {
    scrolled: Option<(Direction, Instant)>,
}

impl Preload {
    pub fn scrolled(&mut self, from: f64, to: f64, now: Instant) {
        let direction = if to < from {
            Direction::Up
        } else {
            Direction::Down
        };
        self.scrolled = Some((direction, now));
    }

    pub fn range(&self, visible: Range<f64>, now: Instant) -> Range<f64> {
        let screen = visible.end - visible.start;
        let (above, below) = match self.direction(now) {
            Some(Direction::Up) => (SCREENS_AHEAD, SCREENS_BEHIND),
            Some(Direction::Down) => (SCREENS_BEHIND, SCREENS_AHEAD),
            None => (SCREENS_AT_REST, SCREENS_AT_REST),
        };
        visible.start - screen * above..visible.end + screen * below
    }

    pub fn is_scrolling(&self, now: Instant) -> bool {
        self.direction(now).is_some()
    }

    fn direction(&self, now: Instant) -> Option<Direction> {
        self.scrolled
            .filter(|(_, when)| now.saturating_duration_since(*when) < REST_DELAY)
            .map(|(direction, _)| direction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preloads_more_on_the_side_the_person_scrolls_toward() {
        let now = Instant::now();
        let mut preload = Preload::default();
        assert_eq!(preload.range(1000.0..2000.0, now), 650.0..2350.0);
        preload.scrolled(1000.0, 1010.0, now);
        assert_eq!(preload.range(1000.0..2000.0, now), 850.0..2500.0);
        preload.scrolled(1010.0, 1000.0, now);
        assert_eq!(preload.range(1000.0..2000.0, now), 500.0..2150.0);
    }

    #[test]
    fn preloads_both_sides_again_when_scrolling_stops() {
        let now = Instant::now();
        let mut preload = Preload::default();
        preload.scrolled(0.0, 10.0, now);
        assert_eq!(
            preload.range(1000.0..2000.0, now + REST_DELAY),
            650.0..2350.0
        );
    }

    #[test]
    fn one_arrow_step_fits_in_what_is_already_ready() {
        let window = 0.0..800.0;
        let step = 276.0;
        let ready = Preload::default().range(window.clone(), Instant::now());
        assert!(ready.start <= window.start - step && ready.end >= window.end + step);
    }
}

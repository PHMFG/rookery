use std::time::{Duration, Instant};

use rookery_tokens::{Curve, duration};

use crate::motion::curve::progress;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Forward,
    Backward,
}

impl Direction {
    fn other(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Timeline {
    total: u32,
    start_beat: u32,
    direction: Direction,
    since: Instant,
}

pub(crate) fn beats(duration: Duration) -> u32 {
    (duration.as_secs_f64() / duration::BEAT.as_secs_f64()).round() as u32
}

impl Timeline {
    pub fn new(duration: Duration, since: Instant) -> Self {
        Self::from_beats(beats(duration), since)
    }

    pub fn from_beats(total: u32, since: Instant) -> Self {
        Self {
            total,
            start_beat: 0,
            direction: Direction::Forward,
            since,
        }
    }

    pub fn at_end(duration: Duration, since: Instant) -> Self {
        let timeline = Self::new(duration, since);
        Self {
            start_beat: timeline.total,
            ..timeline
        }
    }

    pub fn beat(&self, now: Instant) -> u32 {
        let advanced = match now.checked_duration_since(self.since) {
            Some(elapsed) => (elapsed.as_nanos() / duration::BEAT.as_nanos()) as u32 + 1,
            None => 0,
        };
        match self.direction {
            Direction::Forward => self.start_beat.saturating_add(advanced).min(self.total),
            Direction::Backward => self.start_beat.saturating_sub(advanced),
        }
    }

    pub fn fraction(&self, now: Instant) -> f32 {
        self.beat(now) as f32 / self.total.max(1) as f32
    }

    pub fn progress(&self, curve: Curve, now: Instant) -> f32 {
        progress(curve, self.fraction(now))
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.beat(now)
            == match self.direction {
                Direction::Forward => self.total,
                Direction::Backward => 0,
            }
    }

    pub fn end(&self) -> Instant {
        self.since + duration::BEAT * self.total.saturating_sub(self.start_beat)
    }

    pub fn reverse(&mut self, now: Instant) {
        self.start_beat = self.beat(now);
        self.direction = self.direction.other();
        self.since = now;
    }

    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        if self.finished(now) {
            return None;
        }
        let Some(elapsed) = now.checked_duration_since(self.since) else {
            return Some(self.since);
        };
        let ticks = (elapsed.as_nanos() / duration::BEAT.as_nanos()) as u32 + 1;
        Some(self.since + duration::BEAT * ticks)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slide {
    since: Instant,
    duration: Duration,
}

pub(crate) fn fraction(elapsed: Duration, duration: Duration) -> f32 {
    (elapsed.as_secs_f32() / duration.as_secs_f32()).min(1.0)
}

impl Slide {
    pub fn new(duration: Duration, since: Instant) -> Self {
        Self { since, duration }
    }

    pub fn time(&self, now: Instant) -> f32 {
        fraction(now.saturating_duration_since(self.since), self.duration)
    }

    pub fn progress(&self, curve: Curve, now: Instant) -> f32 {
        progress(curve, self.time(now))
    }

    pub fn finished(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= self.duration
    }
}

pub(crate) fn lap(elapsed: Duration, duration: Duration) -> u32 {
    let ticks = elapsed.as_nanos() / duration::BEAT.as_nanos();
    (ticks % u128::from(beats(duration).max(1))) as u32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cycle {
    kept: Duration,
    since: Option<Instant>,
}

impl Cycle {
    pub fn resume(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    pub fn stop(&mut self, now: Instant) {
        self.kept = self.elapsed(now);
        self.since = None;
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        let moving = self
            .since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        self.kept + moving
    }

    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        self.since?;
        let inside = self.elapsed(now).as_nanos() % duration::BEAT.as_nanos();
        let missing = duration::BEAT.as_nanos() - inside;
        Some(now + Duration::from_nanos(u64::try_from(missing).unwrap_or(u64::MAX)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, beats: u32) -> Instant {
        start + duration::BEAT * beats
    }

    #[test]
    fn each_duration_in_the_book_has_its_beats_from_the_book() {
        let counted = [
            duration::TEXT,
            duration::RESPONSE,
            duration::SWAP,
            duration::SLIDE,
            duration::CONTENT,
            duration::CROSSING,
            duration::BRAND,
            duration::WAIT,
        ]
        .map(beats);
        assert_eq!(counted, [6, 10, 14, 12, 25, 36, 64, 84]);
    }

    #[test]
    fn the_first_beat_counts_on_the_first_frame() {
        let start = Instant::now();
        let timeline = Timeline::new(duration::RESPONSE, start);
        assert_eq!(timeline.beat(start), 1);
        assert_eq!(timeline.beat(after(start, 1)), 2);
        assert_eq!(timeline.beat(after(start, 40)), 10);
        assert_eq!(timeline.next_tick(start), Some(after(start, 1)));
        assert_eq!(timeline.next_tick(after(start, 9)), None);
    }

    #[test]
    fn timeline_scheduled_for_later_waits_its_turn() {
        let start = Instant::now();
        let timeline = Timeline::new(duration::RESPONSE, after(start, 3));
        assert_eq!(timeline.beat(start), 0);
        assert_eq!(timeline.next_tick(start), Some(after(start, 3)));
        assert!(!timeline.finished(start));
    }

    #[test]
    fn reversing_midway_goes_back_from_the_beat_it_was_on() {
        let start = Instant::now();
        let mut timeline = Timeline::new(duration::SWAP, start);
        let middle = after(start, 5);
        assert_eq!(timeline.beat(middle), 6);
        timeline.reverse(middle);
        assert_eq!(timeline.direction, Direction::Backward);
        assert_eq!(timeline.beat(middle), 5);
        assert!(timeline.finished(after(middle, 5)));
        timeline.reverse(after(middle, 1));
        assert_eq!(timeline.beat(after(middle, 1)), 5);
        assert!(timeline.finished(after(middle, 12)));
        assert_eq!(timeline.fraction(after(middle, 12)), 1.0);
    }

    #[test]
    fn the_slide_moves_without_beat() {
        let start = Instant::now();
        let slide = Slide::new(Duration::from_millis(400), start);
        let quarter = start + Duration::from_millis(100);
        assert!((slide.time(quarter) - 0.25).abs() < 0.001);
        assert!(!slide.finished(quarter));
        assert!(slide.finished(start + Duration::from_millis(400)));
    }

    #[test]
    fn the_wait_pauses_and_resumes_where_it_was() {
        let start = Instant::now();
        let mut wait = Cycle::default();
        let beat = |wait: &Cycle, now| lap(wait.elapsed(now), duration::WAIT);
        wait.resume(start);
        let stopped_at = after(start, 10);
        assert_eq!(beat(&wait, stopped_at), 10);
        wait.stop(stopped_at);
        assert_eq!(wait.next_tick(stopped_at), None);
        assert_eq!(beat(&wait, after(stopped_at, 50)), 10);
        wait.resume(after(stopped_at, 50));
        assert_eq!(beat(&wait, after(stopped_at, 52)), 12);
        assert_eq!(beat(&wait, after(stopped_at, 124)), 0);
        assert_eq!(
            wait.next_tick(after(stopped_at, 52)),
            Some(after(stopped_at, 53))
        );
    }
}

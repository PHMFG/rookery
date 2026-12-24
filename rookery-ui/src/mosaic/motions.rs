use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Window, px};
use rookery_tokens::{Color, curve, duration, front, radius};

use super::arrangement::{Arrangement, Slot, Viewport, on_the_way};
use crate::brood::BETWEEN_CARDS;
use crate::image::Thumbnail;
use crate::motion::front::{Advance, Side};
use crate::motion::painting::{clip, grid_of, paint_cells};
use crate::motion::playback::{Slide, Timeline};
use crate::motion::unravel::Unravel;

const CARDS_IN_QUEUE: usize = 7;
const BEATS_BETWEEN_PHOTOS: u32 = 3;
const PHOTOS_IN_QUEUE: u32 = 5;
const AFTER_SCROLL: Duration = Duration::from_millis(300);

pub(super) type WhereItWas = Rc<dyn Fn(usize) -> Option<usize>>;

pub(super) struct Transition {
    pub before: Arrangement,
    pub viewport: Viewport,
    pub where_it_was: WhereItWas,
    pub since: Instant,
}

impl Transition {
    fn slide(&self, turn: usize) -> Slide {
        let wait = BETWEEN_CARDS * turn.min(CARDS_IN_QUEUE) as u32;
        Slide::new(duration::SLIDE, self.since + wait)
    }

    pub fn finished(&self, now: Instant) -> bool {
        let last = self.since + BETWEEN_CARDS * CARDS_IN_QUEUE as u32;
        now >= last + duration::SLIDE + duration::TEXT
    }

    pub fn slot(&self, index: usize, turn: usize, new: Slot, ratio: f32, now: Instant) -> Slot {
        let old = (self.where_it_was)(index)
            .and_then(|index| self.before.layout.rect_of(index))
            .map(|place| self.before.slot(&place, ratio, self.viewport));
        let Some(old) = old else {
            return new;
        };
        let progress = self.slide(turn).progress(curve::SPRING, now);
        Slot {
            photo: on_the_way(old.photo, new.photo, progress),
            item: on_the_way(old.item, new.item, progress),
            radius: new.radius + (old.radius - new.radius) * (1.0 - progress).clamp(0.0, 1.0),
        }
    }

    pub fn visible_count(&self, index: usize, turn: usize, now: Instant) -> bool {
        (self.where_it_was)(index).is_some() || self.slide(turn).finished(now)
    }

    pub fn text_opacity(&self, turn: usize, now: Instant) -> f32 {
        let arrived =
            self.since + duration::SLIDE + BETWEEN_CARDS * turn.min(CARDS_IN_QUEUE) as u32;
        if now < self.since {
            return 0.0;
        }
        Slide::new(duration::TEXT, arrived).progress(curve::EASE_OUT, now)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Farewell {
    Unravel,
    Cover,
    Stay,
}

pub(super) struct Ghost {
    pub photo: Bounds<Pixels>,
    pub item: Bounds<Pixels>,
    pub color: Color,
    pub image: Option<Thumbnail>,
    pub farewell: Farewell,
    pub new_index: Option<usize>,
}

pub(super) struct Leaving {
    pub ghosts: Vec<Ghost>,
    pub timeline: Timeline,
    pub scroll: f64,
    pub hides_new: bool,
}

pub(super) fn paint_photo(
    photo: Bounds<Pixels>,
    radius: f32,
    color: Color,
    image: Option<&Thumbnail>,
    window: &mut Window,
) {
    match image {
        Some(image) => {
            let _no_gpu_space = window.paint_image(
                photo,
                image.plate_covering(photo),
                px(radius).into(),
                image.plate.clone(),
                0,
                false,
            );
        }
        None => crate::motion::painting::paint_plain(photo, radius, color, window),
    }
}

impl Leaving {
    pub fn paint(&self, scroll: f64, gray: Color, now: Instant, window: &mut Window) {
        let shifted_up = px((self.scroll - scroll) as f32);
        for ghost in &self.ghosts {
            let mut photo = ghost.photo;
            photo.origin.y += shifted_up;
            match ghost.farewell {
                Farewell::Unravel => ghost.unravel(photo, self.timeline.beat(now), window),
                Farewell::Cover => {
                    ghost.show(photo, window);
                    let progress = self.timeline.progress(curve::EASE_OUT, now);
                    let covered = Advance::from_side(Side::Left, front::MEDIUM, progress)
                        .on_grid(grid_of(photo));
                    paint_cells(photo, radius::CONTROL, gray, covered, window);
                }
                Farewell::Stay => ghost.show(photo, window),
            }
        }
    }
}

impl Ghost {
    fn show(&self, photo: Bounds<Pixels>, window: &mut Window) {
        paint_photo(
            photo,
            radius::CONTROL,
            self.color,
            self.image.as_ref(),
            window,
        );
    }

    fn unravel(&self, photo: Bounds<Pixels>, beat: u32, window: &mut Window) {
        let unravel = Unravel::new(photo, beat);
        clip(
            photo,
            |cell| unravel.remains(cell),
            window,
            |window| self.show(photo, window),
        );
        unravel.paint_falling(photo, self.color, window);
    }
}

#[derive(Default)]
pub(super) struct Arrivals {
    timelines: HashMap<usize, Timeline>,
    wave: Option<(Instant, u32)>,
    scrolled: Option<Instant>,
}

impl Arrivals {
    pub fn scrolled(&mut self, now: Instant) {
        self.scrolled = Some(now);
        self.timelines.clear();
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn arrive(&mut self, index: usize, now: Instant) {
        let is_scrolling = self
            .scrolled
            .is_some_and(|scrolled| now.saturating_duration_since(scrolled) < AFTER_SCROLL);
        if is_scrolling {
            return;
        }
        let lasts = duration::CONTENT;
        let (start, order) = match self.wave {
            Some((start, order)) if now < start + lasts => (start, order + 1),
            Some(_) | None => (now, 0),
        };
        self.wave = Some((start, order));
        let turn = duration::BEAT * (BEATS_BETWEEN_PHOTOS * order.min(PHOTOS_IN_QUEUE));
        self.timelines
            .insert(index, Timeline::new(lasts, (start + turn).max(now)));
    }

    pub fn progress(&mut self, index: usize, now: Instant) -> f32 {
        let Some(timeline) = self.timelines.get(&index) else {
            return 1.0;
        };
        if timeline.finished(now) {
            self.timelines.remove(&index);
            return 1.0;
        }
        timeline.progress(curve::EASE_OUT, now)
    }

    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        self.timelines
            .values()
            .filter_map(|timeline| timeline.next_tick(now))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starts_at(arrivals: &Arrivals, index: usize, start: Instant) -> Option<u32> {
        let timeline = arrivals.timelines.get(&index)?;
        (0..60).find(|beat| timeline.beat(start + duration::BEAT * *beat) == 1)
    }

    #[test]
    fn the_photos_open_in_a_queue_up_to_the_sixth() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        for index in 0..8 {
            arrivals.arrive(index, start);
        }
        let starts: Vec<_> = (0..8)
            .map(|index| starts_at(&arrivals, index, start))
            .collect();
        assert_eq!(
            starts,
            [0, 3, 6, 9, 12, 15, 15, 15].map(Some),
            "cada uma três batidas depois"
        );
    }

    #[test]
    fn a_photo_arriving_during_scroll_does_not_animate() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.scrolled(start);
        arrivals.arrive(1, start + Duration::from_millis(100));
        assert_eq!(
            arrivals.progress(1, start + Duration::from_millis(100)),
            1.0
        );
        arrivals.arrive(2, start + Duration::from_millis(400));
        assert!(arrivals.progress(2, start + Duration::from_millis(400)) < 1.0);
    }

    #[test]
    fn new_wave_starts_from_zero_when_the_previous_one_has_finished() {
        let start = Instant::now();
        let mut arrivals = Arrivals::default();
        arrivals.arrive(0, start);
        arrivals.arrive(1, start);
        let after = start + duration::CONTENT * 2;
        arrivals.arrive(9, after);
        assert_eq!(starts_at(&arrivals, 9, after), Some(0));
    }
}

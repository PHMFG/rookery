use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Styled,
    Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, front, radius};

use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::front::{Advance, Origin};
use crate::motion::painting::{grid_of, paint_cells};
use crate::motion::playback::Timeline;
use crate::scale::UiScale;

const BEATS_BETWEEN_CARDS: u32 = 3;
const CARDS_IN_QUEUE: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadState {
    Loading,
    Ready,
}

pub(crate) fn arrival_timeline(order: usize, now: Instant) -> Timeline {
    let turn = u32::try_from(order)
        .unwrap_or(CARDS_IN_QUEUE)
        .min(CARDS_IN_QUEUE);
    let since = now + duration::BEAT * (BEATS_BETWEEN_CARDS * turn);
    Timeline::new(duration::CONTENT, since)
}

pub(crate) fn paint_cover(
    area: Bounds<Pixels>,
    radius: f32,
    color: Color,
    progress: f32,
    window: &mut Window,
) {
    let advance = Advance {
        origin: Origin::Corner,
        width: front::MEDIUM,
        progress,
    };
    let opened = advance.on_grid(grid_of(area, UiScale::of(window)));
    paint_cells(area, radius, color, |cell: GridCell| !opened(cell), window);
}

struct Reveal {
    load: LoadState,
    timeline: Option<Timeline>,
}

impl Reveal {
    fn change(&mut self, load: LoadState, order: usize, now: Instant, still: bool) {
        if load != self.load {
            let arrived = load == LoadState::Ready && !still;
            self.timeline = arrived.then(|| arrival_timeline(order, now));
            self.load = load;
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }

    fn progress(&self, now: Instant) -> f32 {
        match (self.load, self.timeline) {
            (LoadState::Loading, _) => 0.0,
            (LoadState::Ready, None) => 1.0,
            (LoadState::Ready, Some(timeline)) => timeline.progress(curve::EASE_OUT, now),
        }
    }
}

#[derive(IntoElement)]
pub struct PhotoReveal {
    id: ElementId,
    color: Color,
    load: LoadState,
    photo: AnyElement,
    radius: f32,
    order: usize,
}

impl PhotoReveal {
    pub fn new(
        id: impl Into<ElementId>,
        color: Color,
        load: LoadState,
        photo: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            color,
            load,
            photo: photo.into_any_element(),
            radius: radius::CONTROL,
            order: 0,
        }
    }

    pub fn order(mut self, order: usize) -> Self {
        self.order = order;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
}

impl RenderOnce for PhotoReveal {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (color, load, radius, order) = (self.color, self.load, self.radius, self.order);
        let opening = window.use_keyed_state(self.id, cx, |_, _| Reveal {
            load,
            timeline: None,
        });
        let veil = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let (progress, next_tick) = opening.update(cx, |opening, _| {
                    opening.change(load, order, now, still);
                    let next_tick = opening
                        .timeline
                        .and_then(|timeline| timeline.next_tick(now));
                    (opening.progress(now), next_tick)
                });
                if progress < 1.0 {
                    paint_cover(area, radius, color, progress, window);
                }
                on_beat(next_tick, window, cx);
            },
        )
        .absolute()
        .inset(px(0.0));
        div().relative().child(self.photo).child(veil)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_that_was_already_ready_does_not_animate() {
        let start = Instant::now();
        let mut opening = Reveal {
            load: LoadState::Ready,
            timeline: None,
        };
        opening.change(LoadState::Ready, 0, start, false);
        assert_eq!(opening.progress(start), 1.0);
    }

    #[test]
    fn each_card_leaves_three_beats_later_up_to_the_sixth() {
        let start = Instant::now();
        let first_beat = |order| {
            (0..40).find(|beat| {
                arrival_timeline(order, start).beat(start + duration::BEAT * *beat) == 1
            })
        };
        assert_eq!(
            [0, 1, 5, 6, 400].map(first_beat),
            [Some(0), Some(3), Some(15), Some(15), Some(15)]
        );
    }

    #[test]
    fn with_reduced_motion_the_photo_appears_ready() {
        let start = Instant::now();
        let mut opening = Reveal {
            load: LoadState::Loading,
            timeline: None,
        };
        opening.change(LoadState::Ready, 3, start, true);
        assert_eq!(opening.progress(start), 1.0);
    }
}

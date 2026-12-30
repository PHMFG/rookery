use std::collections::HashMap;
use std::time::Instant;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Bounds, Div, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, Size, Styled, Window, canvas, div, px,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::painting::paint_cells;
use crate::motion::playback::{Slide, Timeline};
use crate::motion::unravel::Unravel;
use crate::scale::UiScale;

const MAX_ANIMATED_REMOVALS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    size: Size<Pixels>,
    color: Color,
}

#[derive(Clone, Debug, PartialEq)]
struct Ghost {
    key: ElementId,
    body: Body,
    timeline: Timeline,
}

impl Ghost {
    fn closing_slide(&self) -> Slide {
        Slide::new(duration::SLIDE, self.timeline.end())
    }

    fn remaining_share(&self, now: Instant) -> f32 {
        if now < self.timeline.end() {
            1.0
        } else {
            1.0 - self.closing_slide().progress(curve::SPRING, now)
        }
    }
}

#[derive(Default)]
struct Memory {
    order: Vec<ElementId>,
    bodies: HashMap<ElementId, Body>,
    leaving: Vec<Ghost>,
}

#[derive(Clone, Debug, PartialEq)]
enum ListSlot {
    Child(ElementId),
    Leaving(ElementId),
}

impl Memory {
    fn check(&mut self, keys: &[ElementId], now: Instant, still: bool) -> Vec<ListSlot> {
        self.leaving
            .retain(|ghost| !ghost.closing_slide().finished(now) && !keys.contains(&ghost.key));
        let departed: Vec<ElementId> = self
            .order
            .iter()
            .filter(|key| !keys.contains(key) && !self.is_leaving(key))
            .cloned()
            .collect();
        if !still && departed.len() <= MAX_ANIMATED_REMOVALS {
            for key in departed {
                if let Some(body) = self.bodies.remove(&key) {
                    self.leaving.push(Ghost {
                        key,
                        body,
                        timeline: Timeline::new(duration::CONTENT, now),
                    });
                }
            }
        }
        let places = self.merge_leaving(keys);
        self.order = places
            .iter()
            .map(|place| match place {
                ListSlot::Child(key) | ListSlot::Leaving(key) => key.clone(),
            })
            .collect();
        places
    }

    fn is_leaving(&self, key: &ElementId) -> bool {
        self.leaving.iter().any(|ghost| ghost.key == *key)
    }

    fn merge_leaving(&self, keys: &[ElementId]) -> Vec<ListSlot> {
        let mut places: Vec<ListSlot> = keys.iter().cloned().map(ListSlot::Child).collect();
        for (position, key) in self.order.iter().enumerate() {
            if !self.is_leaving(key) {
                continue;
            }
            let neighbor = self.order[position + 1..]
                .iter()
                .find_map(|after| {
                    places
                        .iter()
                        .position(|place| *place == ListSlot::Child(after.clone()))
                })
                .unwrap_or(places.len());
            places.insert(neighbor, ListSlot::Leaving(key.clone()));
        }
        places
    }
}

#[derive(IntoElement)]
pub struct AnimatedList {
    id: ElementId,
    axis: Axis,
    gap: f32,
    radius: f32,
    children: Vec<(ElementId, Color, AnyElement)>,
}

impl AnimatedList {
    pub fn new(id: impl Into<ElementId>, axis: Axis) -> Self {
        Self {
            id: id.into(),
            axis,
            gap: space::S4,
            radius: radius::CELL,
            children: Vec::new(),
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn child(
        mut self,
        key: impl Into<ElementId>,
        color: Color,
        child: impl IntoElement,
    ) -> Self {
        self.children
            .push((key.into(), color, child.into_any_element()));
        self
    }
}

fn with_gap(child: Div, axis: Axis, gap: Pixels) -> Div {
    match axis {
        Axis::Horizontal => child.mr(gap),
        Axis::Vertical => child.mb(gap),
    }
}

fn live_child(key: ElementId, color: Color, child: AnyElement, memory: &Entity<Memory>) -> Div {
    let memory = memory.clone();
    let measure = canvas(
        move |area, _, cx| {
            memory.update(cx, |memory, _| {
                let body = Body {
                    size: area.size,
                    color,
                };
                memory.bodies.insert(key, body);
            });
        },
        |_, (), _, _| {},
    );
    div()
        .relative()
        .child(measure.absolute().inset(px(0.0)))
        .child(child)
}

fn draw_ghost(ghost: &Ghost, queue: (Axis, Pixels, f32), now: Instant) -> Div {
    let (axis, gap, radius) = queue;
    let Body { size, color } = ghost.body;
    let timeline = ghost.timeline;
    let body = canvas(
        |_, _, _| (),
        move |area, (), window, _| {
            if timeline.finished(now) {
                return;
            }
            let area = Bounds::new(area.origin, size);
            let unravel = Unravel::new(area, timeline.beat(now), UiScale::of(window));
            paint_cells(area, radius, color, |cell| unravel.remains(cell), window);
            unravel.paint_falling(area, color, window);
        },
    );
    let (along, beside) = match axis {
        Axis::Horizontal => (size.width, size.height),
        Axis::Vertical => (size.height, size.width),
    };
    let leftover = (along + gap) * ghost.remaining_share(now);
    let child = with_gap(
        div().relative().flex_none(),
        axis,
        leftover.min(Pixels::ZERO),
    )
    .child(body.absolute().size_full());
    match axis {
        Axis::Horizontal => child.w(leftover.max(Pixels::ZERO)).h(beside),
        Axis::Vertical => child.h(leftover.max(Pixels::ZERO)).w(beside),
    }
}

impl RenderOnce for AnimatedList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let memory = window.use_keyed_state(self.id.clone(), cx, |_, _| Memory::default());
        let (now, still) = (now(cx), still(cx));
        let keys: Vec<ElementId> = self
            .children
            .iter()
            .map(|(key, _, _)| key.clone())
            .collect();
        let (places, leaving) = memory.update(cx, |memory, _| {
            let places = memory.check(&keys, now, still);
            (places, memory.leaving.clone())
        });
        if leaving.iter().any(|ghost| ghost.timeline.finished(now)) {
            on_next_frame(window);
        }
        let next_tick = leaving
            .iter()
            .filter_map(|ghost| ghost.timeline.next_tick(now))
            .min();
        on_beat(next_tick, window, cx);
        let (axis, radius) = (self.axis, self.radius);
        let gap = UiScale::of(window).draw(self.gap);
        let mut children = self.children.into_iter();
        let drawn = places.into_iter().filter_map(|place| match place {
            ListSlot::Child(_) => children.next().map(|(key, color, child)| {
                with_gap(live_child(key, color, child, &memory), axis, gap)
            }),
            ListSlot::Leaving(key) => leaving
                .iter()
                .find(|ghost| ghost.key == key)
                .map(|ghost| draw_ghost(ghost, (axis, gap, radius), now)),
        });
        let drawn: Vec<Div> = drawn.collect();
        div()
            .id(self.id)
            .flex()
            .map(|queue| match axis {
                Axis::Horizontal => queue.flex_wrap().items_start().gap_y(gap),
                Axis::Vertical => queue.flex_col(),
            })
            .children(drawn)
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;
    use rookery_tokens::neutral;

    use super::*;

    fn keys(names: &[&'static str]) -> Vec<ElementId> {
        names.iter().map(|name| ElementId::from(*name)).collect()
    }

    fn with(names: &[&'static str], now: Instant) -> Memory {
        let mut memory = Memory::default();
        for key in keys(names) {
            let body = Body {
                size: size(px(40.0), px(20.0)),
                color: neutral::N300,
            };
            memory.bodies.insert(key, body);
        }
        memory.check(&keys(names), now, false);
        memory
    }

    fn labels(places: &[ListSlot]) -> Vec<String> {
        places
            .iter()
            .map(|place| match place {
                ListSlot::Child(key) => key.to_string(),
                ListSlot::Leaving(key) => format!("-{key}"),
            })
            .collect()
    }

    #[test]
    fn leaving_one_keeps_its_place_until_the_neighbors_close_in() {
        let start = Instant::now();
        let mut memory = with(&["a", "b", "c"], start);
        let without_b = keys(&["a", "c"]);
        let see = |memory: &mut Memory, now| labels(&memory.check(&without_b, now, false));
        assert_eq!(see(&mut memory, start), ["a", "-b", "c"]);
        let closing = start + duration::CONTENT + duration::SLIDE / 4;
        assert_eq!(see(&mut memory, closing), ["a", "-b", "c"]);
        assert!(memory.leaving[0].remaining_share(closing) < 1.0);
        let end = start + duration::CONTENT + duration::SLIDE * 2;
        assert_eq!(see(&mut memory, end), ["a", "c"]);
    }

    #[test]
    fn two_that_leave_together_keep_their_order() {
        let start = Instant::now();
        let mut memory = with(&["a", "b", "c", "d"], start);
        let places = memory.check(&keys(&["a", "d"]), start, false);
        assert_eq!(labels(&places), ["a", "-b", "-c", "d"]);
        let mut memory = with(&["a", "b"], start);
        let places = memory.check(&keys(&["a"]), start, false);
        assert_eq!(labels(&places), ["a", "-b"]);
    }

    #[test]
    fn a_large_removal_or_reduced_motion_vanishes_at_once() {
        let start = Instant::now();
        let names = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13",
        ];
        let mut memory = with(&names, start);
        assert!(memory.check(&[], start, false).is_empty());
        let mut memory = with(&["a", "b"], start);
        let places = memory.check(&keys(&["a"]), start, true);
        assert_eq!(labels(&places), ["a"]);
    }
}

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Pixels, Point, RenderOnce, Styled,
    Window, div, point, relative,
};
use rookery_tokens::{curve, duration, space};

use crate::control::part;
use crate::motion::clock::{birth, now, on_next_frame};
use crate::motion::playback::Slide;
use crate::motion::shift::Shift;
use crate::scale::{UiScale, scaled};

pub(crate) const BETWEEN_CARDS: Duration = Duration::from_millis(33);

#[derive(IntoElement)]
pub struct Brood {
    id: ElementId,
    columns: usize,
    children: Vec<AnyElement>,
}

impl Brood {
    pub fn new(id: impl Into<ElementId>, columns: usize) -> Self {
        Self {
            id: id.into(),
            columns: columns.max(1),
            children: Vec::new(),
        }
    }
}

impl ParentElement for Brood {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn offset(
    first: Point<Pixels>,
    place: Point<Pixels>,
    index: usize,
    born_at: Instant,
    scale: UiScale,
    now: Instant,
) -> Point<Pixels> {
    let slide = Slide::new(duration::SLIDE, born_at + BETWEEN_CARDS * index as u32);
    let progress = slide.progress(curve::SPRING, now);
    let axis = |from: Pixels, to: Pixels| scale.between(from, to, progress) - to;
    point(axis(first.x, place.x), axis(first.y, place.y))
}

impl RenderOnce for Brood {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let first = window.use_keyed_state(part(&self.id, "first"), cx, |_, _| Point::default());
        let now = now(cx);
        let total = self.children.len() as u32;
        let born_at = birth(self.id, window, cx)
            .filter(|born_at| now < *born_at + duration::SLIDE + BETWEEN_CARDS * total);
        if born_at.is_some() {
            on_next_frame(window);
        }
        let width = relative(1.0 / self.columns as f32);
        let half_gap = scaled(space::S12 / 2.0);
        let children = self.children.into_iter().enumerate().map(|(index, child)| {
            let first = first.clone();
            let element = div().w(width).p(half_gap).child(child);
            Shift::new(element, move |area, window, cx| {
                if index == 0 {
                    first.update(cx, |first, _| *first = area.origin);
                }
                born_at.map_or(Point::default(), |born_at| {
                    offset(
                        *first.read(cx),
                        area.origin,
                        index,
                        born_at,
                        UiScale::of(window),
                        now,
                    )
                })
            })
        });
        let children: Vec<Shift> = children.collect();
        div().flex().flex_wrap().m(-half_gap).children(children)
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::*;

    #[test]
    fn all_leave_from_the_first_ones_place_and_arrive_at_their_own() {
        let born_at = Instant::now();
        let at = |index, ms| {
            offset(
                point(px(0.0), px(0.0)),
                point(px(100.0), px(80.0)),
                index,
                born_at,
                UiScale::default(),
                born_at + Duration::from_millis(ms),
            )
        };
        assert_eq!(at(3, 0), point(px(-100.0), px(-80.0)));
        assert_eq!(at(3, 99), point(px(-100.0), px(-80.0)));
        assert!(at(1, 120).x > at(3, 120).x);
        assert_eq!(at(3, 500), point(px(0.0), px(0.0)));
        assert!((0..50).any(|step| at(1, step * 10).x > px(5.0)));
    }
}

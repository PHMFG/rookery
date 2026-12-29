use std::time::Instant;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Styled, Window, canvas, div, px,
};
use rookery_tokens::{curve, duration, space};

use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::curve::progress;
use crate::motion::playback::fraction;
use crate::scale::{UiScale, scaled};

const MAX_ANIMATED: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Travel {
    from: f32,
    since: Instant,
}

struct Twig {
    fold: Fold,
    travel: Option<Travel>,
    height: Option<Pixels>,
}

impl Fold {
    pub fn toggled(self) -> Self {
        match self {
            Self::Open => Self::Closed,
            Self::Closed => Self::Open,
        }
    }

    fn end(self) -> f32 {
        match self {
            Self::Open => 1.0,
            Self::Closed => 0.0,
        }
    }
}

impl Twig {
    fn time(&self, now: Instant) -> f32 {
        let end = self.fold.end();
        let Some(travel) = self.travel else {
            return end;
        };
        let elapsed = fraction(now.saturating_duration_since(travel.since), duration::SWAP);
        match self.fold {
            Fold::Open => (travel.from + elapsed).min(end),
            Fold::Closed => (travel.from - elapsed).max(end),
        }
    }

    fn set_fold(&mut self, fold: Fold, now: Instant, still: bool) {
        if fold != self.fold {
            let from = self.time(now);
            self.fold = fold;
            self.travel = (!still).then_some(Travel { from, since: now });
        }
        if self.height.is_some() && self.time(now) == self.fold.end() {
            self.travel = None;
        }
    }

    fn set_height(&mut self, height: Pixels, now: Instant) {
        if self.height.is_none()
            && let Some(travel) = &mut self.travel
        {
            travel.since = now;
        }
        self.height = Some(height);
    }

    fn height(&self, scale: UiScale, now: Instant) -> f32 {
        let natural = self.height.unwrap_or(Pixels::ZERO);
        let progress = progress(curve::SPRING, self.time(now));
        scale.between(Pixels::ZERO, natural, progress).into()
    }
}

fn child_arrival(index: usize, total: usize, openness: f32) -> f32 {
    (openness * total as f32 - index as f32).clamp(0.0, 1.0)
}

#[derive(IntoElement)]
pub struct Branch {
    id: ElementId,
    fold: Fold,
    children: Vec<AnyElement>,
}

impl Branch {
    pub fn new(id: impl Into<ElementId>, fold: Fold) -> Self {
        Self {
            id: id.into(),
            fold,
            children: Vec::new(),
        }
    }
}

impl ParentElement for Branch {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Branch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (fold, total) = (self.fold, self.children.len());
        let twig = window.use_keyed_state(self.id.clone(), cx, |_, _| Twig {
            fold,
            travel: None,
            height: None,
        });
        let now = now(cx);
        let scale = UiScale::of(window);
        let still = still(cx) || total > MAX_ANIMATED;
        let (height, natural) = twig.update(cx, |twig, _| {
            twig.set_fold(fold, now, still);
            let moving = twig.travel.is_some();
            (
                moving.then(|| twig.height(scale, now)),
                twig.height.map_or(0.0, f32::from),
            )
        });
        let root = div().id(self.id).w_full();
        if height.is_none() && fold == Fold::Closed {
            return root;
        }
        let measure = canvas(
            move |area, _, cx| {
                twig.update(cx, |twig, _| twig.set_height(area.size.height, now));
            },
            |_, (), _, _| {},
        );
        let column = div()
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(scaled(space::S2))
            .child(measure.absolute().inset(px(0.0)));
        let Some(height) = height else {
            return root.child(column.children(self.children));
        };
        on_next_frame(window);
        let openness = if natural > 0.0 { height / natural } else { 0.0 };
        let children = self.children.into_iter().enumerate().map(|(index, child)| {
            div()
                .opacity(child_arrival(index, total, openness))
                .child(child)
        });
        root.relative()
            .overflow_hidden()
            .h(px(height.max(0.0)))
            .child(column.absolute().top_0().left_0().children(children))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn open_with(height: f32, start: Instant) -> Twig {
        let mut twig = Twig {
            fold: Fold::Closed,
            travel: None,
            height: None,
        };
        twig.set_fold(Fold::Open, start, false);
        twig.set_height(px(height), start);
        twig
    }

    #[test]
    fn the_rows_below_overshoot_a_little_and_come_back() {
        let start = Instant::now();
        let twig = open_with(90.0, start);
        let at = |ms| twig.height(UiScale::default(), start + Duration::from_millis(ms));
        assert_eq!(at(0), 0.0);
        assert!((0..47).any(|step| at(step * 10) > 92.0));
        assert_eq!(at(467), 90.0);
    }

    #[test]
    fn closing_midway_returns_from_where_it_was() {
        let start = Instant::now();
        let mut twig = open_with(90.0, start);
        let middle = start + Duration::from_millis(120);
        let before = twig.height(UiScale::default(), middle);
        twig.set_fold(Fold::Closed, middle, false);
        assert!((twig.height(UiScale::default(), middle) - before).abs() < 0.01);
        assert_eq!(
            twig.height(UiScale::default(), middle + Duration::from_millis(121)),
            0.0
        );
    }

    #[test]
    fn child_enters_when_there_is_room_for_it() {
        assert_eq!(child_arrival(0, 3, 0.0), 0.0);
        assert_eq!(child_arrival(0, 3, 0.34), 1.0);
        assert_eq!(child_arrival(2, 3, 0.6), 0.0);
        assert_eq!(child_arrival(2, 3, 1.05), 1.0);
    }
}

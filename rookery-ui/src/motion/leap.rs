use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, Entity, IntoElement, Pixels, Styled, Window, canvas, point, px, size,
};
use rookery_tokens::{Color, curve, duration};

use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::curve::{between, progress};
use crate::motion::painting::paint_plain;
use crate::motion::playback::fraction;
use crate::scale::UiScale;

const LAG: Duration = Duration::from_millis(67);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ends {
    left: f32,
    right: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Jump {
    from: Ends,
    since: Instant,
}

#[derive(Default)]
pub(crate) struct Marker {
    options: Vec<Bounds<Pixels>>,
    selected: Option<usize>,
    jump: Option<Jump>,
    scale: UiScale,
}

fn mid_jump(from: Ends, to: Ends, elapsed: Duration) -> Ends {
    let leading = progress(curve::EASE_OUT, fraction(elapsed, duration::SWAP));
    let (delayed, remaining) = (
        elapsed.saturating_sub(LAG),
        duration::SWAP.saturating_sub(LAG),
    );
    let trailing = progress(curve::SPRING, fraction(delayed, remaining));
    let (left, right) = if to.left >= from.left {
        (trailing, leading)
    } else {
        (leading, trailing)
    };
    Ends {
        left: between(from.left, to.left, left),
        right: between(from.right, to.right, right),
    }
}

impl Marker {
    fn ends_of(&self, option: Bounds<Pixels>) -> Ends {
        Ends {
            left: self.scale.points(option.left()),
            right: self.scale.points(option.right()),
        }
    }

    fn extent(&self) -> Option<Ends> {
        let all = self.options.iter().map(|option| self.ends_of(*option));
        all.reduce(|a, b| Ends {
            left: a.left.min(b.left),
            right: a.right.max(b.right),
        })
    }

    fn ends(&self, now: Instant) -> Option<Ends> {
        let to = self.ends_of(*self.options.get(self.selected?)?);
        let extent = self.extent()?;
        let ends = match self.jump {
            Some(jump) => mid_jump(jump.from, to, now.saturating_duration_since(jump.since)),
            None => to,
        };
        Some(Ends {
            left: ends.left.max(extent.left),
            right: ends.right.min(extent.right),
        })
    }

    fn select(&mut self, selected: usize, now: Instant, still: bool) {
        if self.selected != Some(selected) {
            self.jump = self
                .ends(now)
                .filter(|_| !still)
                .map(|from| Jump { from, since: now });
            self.selected = Some(selected);
        }
        self.jump = self
            .jump
            .filter(|jump| now.saturating_duration_since(jump.since) < duration::SWAP);
    }
}

#[derive(Clone)]
pub(crate) struct Leap {
    marker: Entity<Marker>,
}

impl Leap {
    pub fn of(id: ElementId, window: &mut Window, cx: &mut App) -> Self {
        Self {
            marker: window.use_keyed_state(id, cx, |_, _| Marker::default()),
        }
    }

    pub fn measure_option(&self, index: usize) -> impl IntoElement + use<> {
        let marker = self.marker.clone();
        canvas(
            move |area, _, cx| {
                marker.update(cx, |marker, _| {
                    marker.options.truncate(index);
                    marker.options.push(area);
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset(px(0.0))
    }

    pub fn mark(&self, selected: usize, radius: f32, color: Color) -> impl IntoElement + use<> {
        let marker = self.marker.clone();
        canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                let (now, still) = (now(cx), still(cx));
                let scale = UiScale::of(window);
                let (place, jumping) = marker.update(cx, |marker, _| {
                    marker.scale = scale;
                    marker.select(selected, now, still);
                    (marker.place(now), marker.jump.is_some())
                });
                if let Some(place) = place {
                    paint_plain(place, radius, color, window);
                }
                if jumping {
                    on_next_frame(window);
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

impl Marker {
    fn place(&self, now: Instant) -> Option<Bounds<Pixels>> {
        let option = *self.options.get(self.selected?)?;
        let ends = self.ends(now)?;
        Some(Bounds::new(
            point(self.scale.draw(ends.left), option.top()),
            size(self.scale.draw(ends.right - ends.left), option.size.height),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(start: Instant) -> Marker {
        let options = [10.0, 40.0, 70.0]
            .map(|x| Bounds::new(point(px(x), px(4.0)), size(px(28.0), px(20.0))));
        let mut marker = Marker {
            options: options.to_vec(),
            ..Marker::default()
        };
        marker.select(0, start, false);
        marker
    }

    fn width(marker: &Marker, now: Instant) -> f32 {
        marker
            .place(now)
            .map_or(0.0, |place| f32::from(place.size.width))
    }

    #[test]
    fn a_newborn_mark_is_already_in_place() {
        let start = Instant::now();
        let marker = marker(start);
        assert_eq!(marker.place(start), Some(marker.options[0]));
        assert!(marker.jump.is_none());
    }

    #[test]
    fn the_mark_stretches_on_the_way_shrinks_on_arrival_and_stays_in_the_track() {
        let start = Instant::now();
        let mut marker = marker(start);
        marker.select(2, start, false);
        let widths: Vec<f32> = (0..=46)
            .map(|step| width(&marker, start + Duration::from_millis(step * 10)))
            .collect();
        assert!(widths.iter().copied().fold(0.0, f32::max) > 50.0);
        assert!(widths.iter().copied().fold(99.0, f32::min) < 27.0);
        for step in 0..=46 {
            let place = marker
                .place(start + Duration::from_millis(step * 10))
                .expect("the mark has a place");
            assert!(place.left() >= px(10.0) && place.right() <= px(98.0));
        }
        marker.select(2, start + duration::SWAP, false);
        assert!(marker.jump.is_none());
        assert_eq!(
            marker.place(start + duration::SWAP),
            Some(marker.options[2])
        );
    }

    #[test]
    fn switching_midway_continues_from_where_the_mark_is() {
        let start = Instant::now();
        let mut marker = marker(start);
        marker.select(2, start, false);
        let middle = start + Duration::from_millis(150);
        let before = marker.place(middle);
        marker.select(0, middle, false);
        assert_eq!(marker.place(middle), before);
    }

    #[test]
    fn with_reduced_motion_the_mark_appears_on_the_new_option() {
        let start = Instant::now();
        let mut marker = marker(start);
        marker.select(1, start, true);
        assert_eq!(marker.place(start), Some(marker.options[1]));
    }
}

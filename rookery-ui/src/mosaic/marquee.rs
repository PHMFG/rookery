use gpui::{Bounds, Pixels, Point, point, px};
use rookery_tokens::space;

use super::arrangement::MARGIN;
use crate::scale::UiScale;
use crate::selection::Selection;
use crate::tile_layout::TileLayout;

const EDGE_STEP: f32 = 0.25;
const MAX_SCROLL_STEP: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ContentPoint {
    x: f32,
    y: f64,
}

pub(super) struct Marquee {
    anchor: ContentPoint,
    pub point: Point<Pixels>,
    before: Selection,
    scale: UiScale,
}

fn to_content(
    point: Point<Pixels>,
    corner: Point<Pixels>,
    scroll: f64,
    scale: UiScale,
) -> ContentPoint {
    let inside = point - corner;
    ContentPoint {
        x: scale.points(inside.x),
        y: f64::from(scale.points(inside.y)) + scroll,
    }
}

impl Marquee {
    pub fn new(
        point: Point<Pixels>,
        corner: Point<Pixels>,
        scroll: f64,
        before: Selection,
        scale: UiScale,
    ) -> Self {
        Self {
            anchor: to_content(point, corner, scroll, scale),
            point,
            before,
            scale,
        }
    }

    pub fn frame(&self, corner: Point<Pixels>, scroll: f64) -> Bounds<Pixels> {
        let draw = |points| self.scale.draw(points);
        let anchor = corner + point(draw(self.anchor.x), draw((self.anchor.y - scroll) as f32));
        let smallest = |a: Pixels, b: Pixels| a.min(b);
        let largest = |a: Pixels, b: Pixels| a.max(b);
        Bounds::from_corners(
            point(
                smallest(anchor.x, self.point.x),
                smallest(anchor.y, self.point.y),
            ),
            point(
                largest(anchor.x, self.point.x),
                largest(anchor.y, self.point.y),
            ),
        )
    }

    pub fn selected(&self, layout: &TileLayout, corner: Point<Pixels>, scroll: f64) -> Selection {
        let to = to_content(self.point, corner, scroll, self.scale);
        let (x0, x1) = (self.anchor.x.min(to.x), self.anchor.x.max(to.x));
        let (y0, y1) = (self.anchor.y.min(to.y), self.anchor.y.max(to.y));
        let mut selected = self.before.clone();
        for place in layout.in_range(y0 - MARGIN..y1 - MARGIN) {
            let left = place.x + space::S12;
            if left < x1 && left + place.width > x0 {
                selected.add_range(place.index..place.index + 1);
            }
        }
        selected
    }

    pub fn edge_step(&self, area: Bounds<Pixels>) -> f64 {
        let outside = if self.point.y < area.top() {
            self.point.y - area.top()
        } else {
            (self.point.y - area.bottom()).max(px(0.0))
        };
        f64::from((self.scale.points(outside) * EDGE_STEP).clamp(-MAX_SCROLL_STEP, MAX_SCROLL_STEP))
    }
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    fn squares() -> TileLayout {
        TileLayout::compute((0..9).map(|_| 1.0), 324.0, 100.0, 12.0)
    }

    fn selected(from: (f32, f32), to: (f32, f32), scroll: f64) -> Vec<usize> {
        let corner = Point::default();
        let far_corner = |(x, y): (f32, f32)| point(px(x), px(y));
        let mut marquee = Marquee::new(
            far_corner(from),
            corner,
            0.0,
            Selection::none(),
            UiScale::default(),
        );
        marquee.point = far_corner(to);
        marquee
            .selected(&squares(), corner, scroll)
            .indices()
            .collect()
    }

    #[test]
    fn takes_every_item_that_touches_the_rectangle() {
        assert_eq!(selected((4.0, 4.0), (130.0, 60.0), 0.0), [0, 1]);
        assert_eq!(selected((130.0, 130.0), (4.0, 4.0), 0.0), [0, 1, 3, 4]);
        assert!(selected((2.0, 2.0), (8.0, 300.0), 0.0).is_empty());
    }

    #[test]
    fn scrolling_with_the_button_held_stretches_the_rectangle() {
        assert_eq!(selected((4.0, 4.0), (60.0, 60.0), 0.0), [0]);
        assert_eq!(selected((4.0, 4.0), (60.0, 60.0), 200.0), [0, 3, 6]);
    }

    #[test]
    fn going_past_the_edge_scrolls_faster_the_farther_it_goes() {
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(300.0), px(200.0)));
        let step = |y: f32| {
            let mut marquee = Marquee::new(
                Point::default(),
                Point::default(),
                0.0,
                Selection::none(),
                UiScale::default(),
            );
            marquee.point = point(px(10.0), px(y));
            marquee.edge_step(area)
        };
        assert_eq!(step(100.0), 0.0);
        assert!(step(260.0) > step(220.0) && step(-40.0) < 0.0);
        assert_eq!(step(9999.0), 24.0);
    }
}

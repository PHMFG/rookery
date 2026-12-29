use std::rc::Rc;

use gpui::{
    App, Bounds, ElementId, IntoElement, Pixels, Point, RenderOnce, Styled, Window, canvas, point,
    px, size,
};
use rookery_tokens::{Color, curve, duration};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::motion::bands::GridCell;
use crate::motion::clock::{birth, now, on_beat};
use crate::motion::curve::progress;
use crate::motion::painting::paint_cells;
use crate::motion::playback::Timeline;
use crate::scale::UiScale;

type OnTouch = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Connector {
    id: ElementId,
    exit: Point<Pixels>,
    arrival: Point<Pixels>,
    color: Option<Color>,
    on_touch: Option<OnTouch>,
}

impl Connector {
    pub fn new(id: impl Into<ElementId>, exit: Point<Pixels>, arrival: Point<Pixels>) -> Self {
        Self {
            id: id.into(),
            exit,
            arrival,
            color: None,
            on_touch: None,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn on_touch(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_touch = Some(Rc::new(action));
        self
    }
}

fn to_cells(point: Point<Pixels>, scale: UiScale) -> (i32, i32) {
    let to = |size: Pixels| scale.cells(size).floor() as i32;
    (to(point.x), to(point.y))
}

fn route(exit: (i32, i32), arrival: (i32, i32)) -> Vec<(i32, i32)> {
    let steps = (arrival.0 - exit.0).abs().max(1);
    let direction = (arrival.0 - exit.0).signum();
    let descent = (arrival.1 - exit.1) as f32;
    let mut cells = Vec::new();
    let mut before = exit.1;
    for step in 0..=steps {
        let part = progress(curve::S, step as f32 / steps as f32);
        let row = exit.1 + (descent * part).round() as i32;
        let column = exit.0 + direction * step;
        let mut current = before;
        while current != row {
            cells.push((column, current));
            current += (row - before).signum();
        }
        cells.push((column, row));
        before = row;
    }
    cells.dedup();
    cells
}

fn paint(origin: Point<Pixels>, cells: &[(i32, i32)], color: Color, window: &mut Window) {
    let (Some(left), Some(top)) = (
        cells.iter().map(|cell| cell.0).min(),
        cells.iter().map(|cell| cell.1).min(),
    ) else {
        return;
    };
    let largest = |side: fn(&(i32, i32)) -> i32| cells.iter().map(side).max().unwrap_or_default();
    let count = |largest: i32, smallest: i32| (largest - smallest + 1) as usize;
    let grid = (
        count(largest(|cell| cell.0), left),
        count(largest(|cell| cell.1), top),
    );
    let mut lit_cells = vec![false; grid.0 * grid.1];
    for (column, row) in cells {
        lit_cells[(row - top) as usize * grid.0 + (column - left) as usize] = true;
    }
    let cell = UiScale::of(window).cell();
    let side = |count: f32| cell * count;
    let area = Bounds::new(
        origin + point(side(left as f32), side(top as f32)),
        size(side(grid.0 as f32), side(grid.1 as f32)),
    );
    let lit = |cell: GridCell| lit_cells[cell.row * grid.0 + cell.column];
    paint_cells(area, 0.0, color, lit, window);
}

impl RenderOnce for Connector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or(cx.theme().accent_text);
        let notified = window.use_keyed_state(part(&self.id, "notified"), cx, |_, _| false);
        let born_at = birth(self.id, window, cx);
        let timeline = born_at.map(|born_at| Timeline::new(duration::CONTENT, born_at));
        let scale = UiScale::of(window);
        let cells = route(to_cells(self.exit, scale), to_cells(self.arrival, scale));
        let on_touch = self.on_touch;
        canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let now = now(cx);
                let progress = timeline.map_or(1.0, |timeline| timeline.progress(curve::S, now));
                let ready = (progress * cells.len() as f32).round() as usize;
                paint(area.origin, &cells[..ready], color, window);
                on_beat(
                    timeline.and_then(|timeline| timeline.next_tick(now)),
                    window,
                    cx,
                );
                if progress >= 1.0 && !*notified.read(cx) {
                    notified.update(cx, |notified, _| *notified = true);
                    if let Some(action) = on_touch {
                        window.defer(cx, move |window, cx| action(window, cx));
                    }
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_leaves_straight_crosses_and_arrives_straight() {
        let cells = route((0, 0), (30, 12));
        assert_eq!(cells.first(), Some(&(0, 0)));
        assert_eq!(cells.last(), Some(&(30, 12)));
        assert!(cells.contains(&(3, 0)) && cells.contains(&(28, 12)));
    }

    #[test]
    fn path_has_no_holes() {
        for arrival in [(30, 12), (-20, 7), (4, -30), (0, 9), (5, 0)] {
            let cells = route((0, 0), arrival);
            for pair in cells.windows(2) {
                let step = (pair[1].0 - pair[0].0)
                    .abs()
                    .max((pair[1].1 - pair[0].1).abs());
                assert_eq!(step, 1, "{arrival:?}: {pair:?}");
            }
        }
    }
}

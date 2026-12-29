use std::time::Instant;

use gpui::{
    App, Bounds, DispatchPhase, ElementId, Entity, Hitbox, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, RenderOnce, Styled, Window, canvas,
    px,
};
use rookery_tokens::{Color, curve, duration, front};

use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::front::{Advance, Origin, Side, in_ring};
use crate::motion::painting::{grid_of, paint_cells, paint_plain, to_cells};
use crate::motion::playback::Timeline;
use crate::scale::UiScale;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    Rest,
    Hover,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Crossfade {
    timeline: Timeline,
    side: Side,
    to: Ink,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Peck {
    timeline: Timeline,
    point: Point<Pixels>,
}

#[derive(Default)]
pub(crate) struct HoverResponse {
    inside: bool,
    crossfade: Option<Crossfade>,
    peck: Option<Peck>,
}

impl HoverResponse {
    fn set_hovered(&mut self, inside: bool, side: Side, now: Instant, still: bool) {
        if inside != self.inside {
            self.inside = inside;
            self.crossfade = match self.crossfade {
                _ if still => None,
                Some(mut crossfade) if !crossfade.timeline.finished(now) => {
                    crossfade.timeline.reverse(now);
                    Some(crossfade)
                }
                Some(_) | None => Some(Crossfade {
                    timeline: Timeline::new(duration::RESPONSE, now),
                    side,
                    to: if inside { Ink::Hover } else { Ink::Rest },
                }),
            };
        }
        self.crossfade = self
            .crossfade
            .filter(|crossfade| !crossfade.timeline.finished(now));
        self.peck = self.peck.filter(|peck| !peck.timeline.finished(now));
    }

    fn next_tick(&self, now: Instant) -> Option<Instant> {
        let from_crossfade = self
            .crossfade
            .and_then(|crossfade| crossfade.timeline.next_tick(now));
        let from_peck = self.peck.and_then(|peck| peck.timeline.next_tick(now));
        [from_crossfade, from_peck].into_iter().flatten().min()
    }

    fn hover_cells(&self, grid: (usize, usize), now: Instant) -> impl Fn(GridCell) -> bool + use<> {
        let inside = self.inside;
        let crossfade = self.crossfade.map(|crossfade| {
            let progress = crossfade.timeline.progress(curve::EASE_OUT, now);
            let has_passed =
                Advance::from_side(crossfade.side, front::MEDIUM, progress).on_grid(grid);
            (has_passed, crossfade.to == Ink::Hover)
        });
        move |cell| {
            crossfade.map_or(inside, |(has_passed, to_hover)| {
                has_passed(cell) == to_hover
            })
        }
    }
}

fn nearest_side(area: Bounds<Pixels>, point: Point<Pixels>) -> Side {
    let distances = [
        (point.x - area.left(), Side::Left),
        (area.right() - point.x, Side::Right),
        (point.y - area.top(), Side::Up),
        (area.bottom() - point.y, Side::Down),
    ];
    distances
        .into_iter()
        .min_by(|a, b| f32::from(a.0).total_cmp(&f32::from(b.0)))
        .map_or(Side::Left, |(_, side)| side)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tones {
    pub rest: Option<Color>,
    pub hover: Option<Color>,
    pub peck: Option<Color>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lit {
    ByMouse,
    External(bool),
}

#[derive(IntoElement)]
pub(crate) struct Background {
    id: ElementId,
    radius: f32,
    tones: Tones,
    lit: Lit,
}

impl Background {
    pub fn new(id: ElementId, radius: f32, tones: Tones) -> Self {
        Self {
            id,
            radius,
            tones,
            lit: Lit::ByMouse,
        }
    }

    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = Lit::External(lit);
        self
    }
}

impl Tones {
    fn paint(
        self,
        area: Bounds<Pixels>,
        radius: f32,
        response: &HoverResponse,
        now: Instant,
        window: &mut Window,
    ) {
        if let Some(color) = self.rest {
            paint_plain(area, radius, color, window);
        }
        let scale = UiScale::of(window);
        let grid = grid_of(area, scale);
        if let Some(color) = self.hover {
            let hover_cells = response.hover_cells(grid, now);
            paint_cells(area, radius, color, hover_cells, window);
        }
        if let (Some(color), Some(peck)) = (self.peck, response.peck) {
            let (column, row) = to_cells(area, area.origin + peck.point, scale);
            let origin = Origin::Point { column, row };
            let progress = peck.timeline.progress(curve::EASE_OUT, now);
            let extent = progress * (origin.max_distance(grid) + front::SMALL);
            let lit = |cell| {
                let distance = origin.distance(cell, grid);
                in_ring(distance, cell, extent, front::SMALL)
            };
            paint_cells(area, radius, color, lit, window);
        }
    }
}

impl RenderOnce for Background {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let response = window.use_keyed_state(self.id, cx, |_, _| HoverResponse::default());
        let (radius, tones, lit) = (self.radius, self.tones, self.lit);
        canvas(
            |area, window, _| window.insert_hitbox(area, HitboxBehavior::Normal),
            move |area, target, window, cx| {
                let now = now(cx);
                let still = still(cx) || window.last_input_was_keyboard();
                let inside = tones.hover.is_some()
                    && match lit {
                        Lit::ByMouse => hovered(&target, window, cx),
                        Lit::External(lit) => lit,
                    };
                let side = nearest_side(area, window.mouse_position());
                let next_tick = response.update(cx, |response, _| {
                    response.set_hovered(inside, side, now, still);
                    tones.paint(area, radius, response, now, window);
                    response.next_tick(now)
                });
                on_beat(next_tick, window, cx);
                if tones.hover.is_some() && lit == Lit::ByMouse {
                    follow_mouse(target.clone(), inside, window);
                }
                if tones.peck.is_some() {
                    listen_for_press(target, response, window);
                }
            },
        )
        .absolute()
        .inset(px(0.0))
    }
}

fn hovered(target: &Hitbox, window: &Window, cx: &App) -> bool {
    target.is_hovered(window) && !cx.has_active_drag()
}

fn follow_mouse(target: Hitbox, inside: bool, window: &mut Window) {
    let view = window.current_view();
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && hovered(&target, window, cx) != inside {
            cx.notify(view);
        }
    });
}

fn listen_for_press(target: Hitbox, response: Entity<HoverResponse>, window: &mut Window) {
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let pressed = phase.bubble() && event.button == MouseButton::Left;
        if pressed && target.is_hovered(window) && !still(cx) {
            let timeline = Timeline::new(duration::NOTICE, now(cx));
            response.update(cx, |response, cx| {
                response.peck = Some(Peck {
                    timeline,
                    point: event.position - target.bounds.origin,
                });
                cx.notify();
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    const GRID: (usize, usize) = (25, 7);

    fn hover_cells(response: &HoverResponse, now: Instant) -> usize {
        let lit = response.hover_cells(GRID, now);
        (0..GRID.1)
            .flat_map(|row| (0..GRID.0).map(move |column| GridCell { column, row }))
            .filter(|cell| lit(*cell))
            .count()
    }

    #[test]
    fn the_front_enters_from_the_mouse_side() {
        let area = Bounds::new(point(px(10.0), px(10.0)), size(px(100.0), px(28.0)));
        let at = |x: f32, y: f32| nearest_side(area, point(px(x), px(y)));
        assert_eq!(at(12.0, 24.0), Side::Left);
        assert_eq!(at(108.0, 24.0), Side::Right);
        assert_eq!(at(60.0, 11.0), Side::Up);
        assert_eq!(at(60.0, 45.0), Side::Down);
    }

    #[test]
    fn leaving_midway_goes_back_the_same_way() {
        let start = Instant::now();
        let mut response = HoverResponse::default();
        response.set_hovered(true, Side::Left, start, false);
        assert!(hover_cells(&response, start) > 0);
        let middle = start + duration::BEAT * 4;
        let before = hover_cells(&response, middle);
        response.set_hovered(false, Side::Right, middle, false);
        assert!(hover_cells(&response, middle) < before);
        assert_eq!(response.crossfade.map(|p| p.side), Some(Side::Left));
        let end = middle + duration::RESPONSE;
        response.set_hovered(false, Side::Right, end, false);
        assert_eq!((hover_cells(&response, end), response.crossfade), (0, None));
    }

    #[test]
    fn leaving_after_completion_clears_from_the_exit_side() {
        let start = Instant::now();
        let mut response = HoverResponse::default();
        response.set_hovered(true, Side::Left, start, false);
        let filled = start + duration::RESPONSE;
        assert_eq!(hover_cells(&response, filled), GRID.0 * GRID.1);
        response.set_hovered(false, Side::Right, filled, false);
        let lit = response.hover_cells(GRID, filled);
        assert!(lit(GridCell { column: 0, row: 0 }));
        assert!(!lit(GridCell { column: 24, row: 0 }));
    }

    #[test]
    fn with_reduced_motion_the_color_changes_at_once() {
        let start = Instant::now();
        let mut response = HoverResponse::default();
        response.set_hovered(true, Side::Left, start, true);
        assert_eq!(hover_cells(&response, start), GRID.0 * GRID.1);
        assert_eq!(response.next_tick(start), None);
    }
}

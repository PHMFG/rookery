use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    App, Bounds, CursorStyle, DragMoveEvent, ElementId, Entity, ExternalPaths, InteractiveElement,
    IntoElement, Pixels, StatefulInteractiveElement, Styled, Window, canvas, point, px,
};
use rookery_tokens::{Color, cell, curve, duration};

use crate::mosaic::DraggedItems;
use crate::motion::bands::GridCell;
use crate::motion::clock::{now, on_beat, still};
use crate::motion::front::bayer;
use crate::motion::painting::paint_cells;
use crate::motion::playback::Timeline;
use crate::scale::UiScale;

pub(crate) const DEPTH: usize = 6;
const CLOSE_SPEEDUP: f32 = 2.0;

#[derive(Default)]
pub(crate) struct Nest {
    is_over: bool,
    dragged_over: bool,
    timeline: Option<Timeline>,
}

impl Nest {
    pub fn of(id: ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(id, cx, |_, _| Self::default())
    }

    fn change(&mut self, dragged_over: bool, now: Instant, still: bool) {
        if dragged_over != self.dragged_over {
            self.dragged_over = dragged_over;
            self.timeline = match self.timeline {
                _ if still => None,
                Some(mut timeline) => {
                    timeline.reverse(now);
                    Some(timeline)
                }
                None if dragged_over => Some(Timeline::new(duration::NOTICE, now)),
                None => {
                    let mut timeline = Timeline::at_end(duration::NOTICE, now);
                    timeline.reverse(now);
                    Some(timeline)
                }
            };
        }
        self.timeline = self.timeline.filter(|timeline| !timeline.finished(now));
    }

    fn progress(&self, now: Instant) -> f32 {
        match self.timeline {
            Some(timeline) => timeline.progress(curve::EASE_OUT, now),
            None if self.dragged_over => 1.0,
            None => 0.0,
        }
    }
}

pub(crate) type Accepts = std::rc::Rc<dyn Fn(&[PathBuf]) -> bool>;

fn set_hovered(nest: &Entity<Nest>, dragged_over: bool, cx: &mut App) {
    let (now, still) = (now(cx), still(cx));
    nest.update(cx, |nest, cx| {
        if nest.is_over != dragged_over {
            nest.is_over = dragged_over;
            nest.change(dragged_over, now, still);
            cx.notify();
        }
    });
}

pub(crate) fn leave(nest: &Entity<Nest>, cx: &mut App) {
    set_hovered(nest, false, cx);
}

pub(crate) fn listen_for_files<E: StatefulInteractiveElement>(
    element: E,
    nest: &Entity<Nest>,
    accepts: Option<Accepts>,
) -> E {
    let (on_move, on_leave) = (nest.clone(), nest.clone());
    element
        .on_drag_move(move |event: &DragMoveEvent<ExternalPaths>, window, cx| {
            let inside = event.bounds.contains(&event.event.position);
            let accepted = accepts
                .as_ref()
                .is_none_or(|accepts| accepts(event.drag(cx).paths()));
            if inside && !accepted {
                cx.set_active_drag_cursor_style(CursorStyle::OperationNotAllowed, window);
            }
            set_hovered(&on_move, inside && accepted, cx);
        })
        .on_file_drop_exit(move |_, _, cx| leave(&on_leave, cx))
}

pub(crate) fn listen_for_items<E: InteractiveElement>(element: E, nest: &Entity<Nest>) -> E {
    let nest = nest.clone();
    element.on_drag_move(move |event: &DragMoveEvent<DraggedItems>, _, cx| {
        set_hovered(&nest, event.bounds.contains(&event.event.position), cx);
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edge {
    pub radius: f32,
    pub dashed: Option<Color>,
    pub depth: usize,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    columns: usize,
    rows: usize,
    radius: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shading {
    Nothing,
    Waiting,
    File,
}

impl Grid {
    fn from(area: Bounds<Pixels>, radius: f32, scale: UiScale) -> Self {
        let count = |size: Pixels| {
            let fitting = scale.cells(size).floor() as usize;
            fitting - usize::from(fitting.is_multiple_of(2) && fitting > 0)
        };
        Self {
            columns: count(area.size.width),
            rows: count(area.size.height),
            radius: radius / cell::MOTION,
        }
    }

    fn area(self, within: Bounds<Pixels>, scale: UiScale) -> Bounds<Pixels> {
        let side = |count: usize| scale.cell() * count as f32;
        let leftover = |size: Pixels, count| ((size - side(count)) / 2.0).floor();
        let origin = within.origin
            + point(
                leftover(within.size.width, self.columns),
                leftover(within.size.height, self.rows),
            );
        Bounds::new(origin, gpui::size(side(self.columns), side(self.rows)))
    }

    fn inside_curve(self, column: f32, row: f32) -> bool {
        self.to_curve_center(column, row) <= self.radius
    }

    fn to_curve_center(self, column: f32, row: f32) -> f32 {
        let missing = |position: f32, total: usize| {
            let center = position + 0.5;
            (self.radius - center)
                .max(center - (total as f32 - self.radius))
                .max(0.0)
        };
        missing(column, self.columns).hypot(missing(row, self.rows))
    }

    fn on_border(self, column: f32, row: f32) -> bool {
        let neighbors = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
        self.inside_curve(column, row)
            && neighbors
                .iter()
                .any(|(x, y)| !self.inside_curve(column + x, row + y))
    }

    fn depth(self, cell: GridCell) -> Option<usize> {
        let (column, row) = (cell.column as f32, cell.row as f32);
        if !self.inside_curve(column, row) {
            return None;
        }
        if self.on_border(column, row) {
            return Some(0);
        }
        let from_edge = |position: usize, total: usize| position.min(total - 1 - position);
        let straight = from_edge(cell.column, self.columns).min(from_edge(cell.row, self.rows));
        let curve = (self.radius - self.to_curve_center(column, row)).max(0.0) as usize;
        let in_corner = self.to_curve_center(column, row) > 0.0;
        Some(
            if in_corner {
                straight.min(curve)
            } else {
                straight
            }
            .max(1),
        )
    }

    fn shade(self, cell: GridCell, border: &Edge, progress: f32) -> Shading {
        let Some(depth) = self.depth(cell) else {
            return Shading::Nothing;
        };
        let order = bayer(cell.column, cell.row);
        if depth == 0 {
            let closed = order < progress * CLOSE_SPEEDUP;
            let on_dash = (cell.column + cell.row).is_multiple_of(2);
            return match border.dashed {
                _ if closed => Shading::File,
                Some(_) if on_dash => Shading::Waiting,
                Some(_) | None => Shading::Nothing,
            };
        }
        let density = progress * (1.0 - depth as f32 / (border.depth + 1) as f32);
        if depth < border.depth && order < density {
            Shading::File
        } else {
            Shading::Nothing
        }
    }
}

pub(crate) fn nest_border(
    nest: &Entity<Nest>,
    border: Edge,
    lit: bool,
) -> impl IntoElement + use<> {
    let nest = nest.clone();
    canvas(
        |_, _, _| (),
        move |area, (), window, cx| {
            let (now, still) = (now(cx), still(cx));
            let dragging = cx.has_active_drag();
            let (progress, next_tick) = nest.update(cx, |nest, _| {
                nest.is_over &= dragging;
                nest.change(nest.is_over || lit, now, still);
                let next_tick = nest.timeline.and_then(|timeline| timeline.next_tick(now));
                (nest.progress(now), next_tick)
            });
            let border = Edge {
                depth: if still { 1 } else { border.depth },
                ..border
            };
            paint(area, &border, progress, window);
            on_beat(next_tick, window, cx);
        },
    )
    .absolute()
    .inset(px(0.0))
}

fn paint(area: Bounds<Pixels>, border: &Edge, progress: f32, window: &mut Window) {
    let scale = UiScale::of(window);
    let grid = Grid::from(area, border.radius, scale);
    let area = grid.area(area, scale);
    let mut with = |shade: Shading, color: Color| {
        paint_cells(
            area,
            0.0,
            color,
            |cell| grid.shade(cell, border, progress) == shade,
            window,
        );
    };
    if let Some(color) = border.dashed {
        with(Shading::Waiting, color);
    }
    if progress > 0.0 {
        with(Shading::File, border.color);
    }
}

#[cfg(test)]
mod tests {
    use rookery_tokens::{neutral, radius};

    use super::*;

    const GRID: Grid = Grid {
        columns: 41,
        rows: 31,
        radius: radius::PANEL / cell::MOTION,
    };

    const BORDER: Edge = Edge {
        radius: radius::PANEL,
        dashed: Some(neutral::N450),
        depth: DEPTH,
        color: neutral::N900,
    };

    fn lit_cells(progress: f32, border: &Edge) -> Vec<GridCell> {
        (0..GRID.rows)
            .flat_map(|row| (0..GRID.columns).map(move |column| GridCell { column, row }))
            .filter(|cell| GRID.shade(*cell, border, progress) != Shading::Nothing)
            .collect()
    }

    #[test]
    fn while_waiting_the_outline_is_dashed() {
        let shade = |column, row| GRID.shade(GridCell { column, row }, &BORDER, 0.0);
        assert_eq!(shade(20, 0), Shading::Waiting);
        assert_eq!(shade(21, 0), Shading::Nothing);
        assert_eq!(shade(20, 2), Shading::Nothing);
    }

    #[test]
    fn with_a_file_the_border_closes_and_grows_denser_outward() {
        let at = |depth| {
            let all = lit_cells(1.0, &BORDER);
            let in_it = |cell: &GridCell| GRID.depth(*cell) == Some(depth);
            let total = (0..GRID.rows)
                .flat_map(|row| (0..GRID.columns).map(move |column| GridCell { column, row }))
                .filter(in_it)
                .count();
            all.iter().filter(|cell| in_it(cell)).count() as f32 / total as f32
        };
        let densities: Vec<f32> = (0..=DEPTH).map(at).collect();
        assert_eq!(densities[0], 1.0);
        assert_eq!(densities[DEPTH], 0.0);
        assert!(densities[DEPTH - 1] > 0.0, "{densities:?}");
        assert!(densities.is_sorted_by(|a, b| a >= b), "{densities:?}");
    }

    #[test]
    fn with_reduced_motion_the_full_border_has_one_cell() {
        let border = Edge { depth: 1, ..BORDER };
        let lap = lit_cells(1.0, &border);
        let has_neighbor = |cell: &GridCell| {
            lap.iter()
                .filter(|other| {
                    let beside = other.column.abs_diff(cell.column);
                    beside.max(other.row.abs_diff(cell.row)) == 1
                })
                .count()
                >= 2
        };
        assert!(lap.iter().all(has_neighbor));
        assert!(lap.iter().all(|cell| GRID.depth(*cell) == Some(0)));
    }

    #[test]
    fn all_four_corners_have_the_same_depth() {
        for row in 0..GRID.rows {
            for column in 0..GRID.columns {
                let depth = GRID.depth(GridCell { column, row });
                let mirrored = GridCell {
                    column: GRID.columns - 1 - column,
                    row,
                };
                let below = GridCell {
                    column,
                    row: GRID.rows - 1 - row,
                };
                assert_eq!(depth, GRID.depth(mirrored));
                assert_eq!(depth, GRID.depth(below));
            }
        }
        let corner = GridCell { column: 0, row: 0 };
        assert_eq!(GRID.depth(corner), None);
    }

    #[test]
    fn a_tiny_grid_does_not_break() {
        let nothing = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(1.0), px(9.0)));
        let grid = Grid::from(nothing, radius::PANEL, UiScale::default());
        assert_eq!((grid.columns, grid.rows), (0, 1));
    }

    #[test]
    fn leaving_midway_goes_back_from_the_beat_it_was_on() {
        let start = Instant::now();
        let mut nest = Nest::default();
        nest.change(true, start, false);
        let middle = start + duration::BEAT * 5;
        let before = nest.progress(middle);
        nest.change(false, middle, false);
        assert!(nest.progress(middle) < before);
        let end = middle + duration::NOTICE;
        nest.change(false, end, false);
        assert_eq!((nest.progress(end), nest.timeline), (0.0, None));
    }
}

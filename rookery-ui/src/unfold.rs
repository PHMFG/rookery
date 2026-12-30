use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, BoxShadow, ContentMask, Div, InteractiveElement, ParentElement, Pixels, Point,
    Styled, Window, canvas, div, point,
};
use rookery_tokens::{Color, cell, curve, duration, front, radius, space, stroke};

use crate::appearance::{ThemeExt, to_hsla};
use crate::motion::bands::GridCell;
use crate::motion::clip::Clip;
use crate::motion::clock::{now, on_beat, on_next_frame, still};
use crate::motion::front::{Advance, Origin, bayer};
use crate::motion::painting::{
    Stroke, cells_only, clip, grid_of, paint_cells, paint_plain, paint_stroke, to_cells,
};
use crate::motion::playback::{Slide, Timeline};
use crate::scale::{UiScale, scaled};
use crate::size;

const BACKGROUND_ALMOST_READY: Duration = Duration::from_millis(100);
const BETWEEN_LINES: Duration = Duration::from_millis(67);
const STAGGERED_ROWS: usize = 5;
const SHADOW_CELLS: usize = 16;
const SHADOW_REACH: f32 = SHADOW_CELLS as f32 * cell::MOTION;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Unfold {
    anchor: Option<Point<Pixels>>,
    since: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dissolve {
    pub area: Bounds<Pixels>,
    scale: UiScale,
    point: Point<Pixels>,
    open_radius: f32,
    extent: f32,
    shadow: f32,
    timeline: Timeline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sheet {
    pub radius: f32,
    pub background: Color,
    pub border: Option<Color>,
}

impl Sheet {
    pub fn floating(radius: f32, cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            radius,
            background: theme.background.floating,
            border: Some(theme.border.subtle),
        }
    }

    fn stroke(&self) -> Option<Stroke> {
        self.border.map(|color| Stroke {
            radius: self.radius,
            thickness: stroke::THIN,
            color,
        })
    }
}

impl Unfold {
    pub fn ready() -> Self {
        Self::default()
    }

    pub fn from_pointer(window: &Window, cx: &mut App) -> Self {
        let anchor = (!window.last_input_was_keyboard()).then(|| window.mouse_position());
        Self::from(anchor, cx)
    }

    pub fn from(anchor: Option<Point<Pixels>>, cx: &mut App) -> Self {
        Self {
            anchor,
            since: (!still(cx)).then(|| now(cx)),
        }
    }

    pub fn row_arrival(&self, index: usize, now: Instant) -> f32 {
        let Some(since) = self.since else {
            return 1.0;
        };
        let turn = index.min(STAGGERED_ROWS) as u32;
        let since = since + BACKGROUND_ALMOST_READY + BETWEEN_LINES * turn;
        Slide::new(duration::TEXT, since).progress(curve::EASE_OUT, now)
    }

    pub fn follow(&self, rows: usize, window: &Window, cx: &App) {
        if self.row_arrival(rows.saturating_sub(1), now(cx)) < 1.0 {
            on_next_frame(window);
        }
    }

    fn timeline(&self) -> Option<Timeline> {
        self.since.map(|since| Timeline::new(duration::SWAP, since))
    }

    fn progress(&self, now: Instant) -> f32 {
        self.timeline()
            .map_or(1.0, |timeline| timeline.progress(curve::EASE_OUT, now))
    }

    fn point_at(&self, area: Bounds<Pixels>) -> Point<Pixels> {
        inside(area, self.anchor.unwrap_or(area.origin))
    }

    pub fn start_dissolve(
        &self,
        area: Bounds<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> Option<Dissolve> {
        (!still(cx)).then(|| self.dissolve(area, UiScale::of(window), now(cx)))
    }

    fn dissolve(&self, area: Bounds<Pixels>, scale: UiScale, now: Instant) -> Dissolve {
        let point = self.point_at(area);
        let progress = self.progress(now);
        let open_radius = progress * path_to_end(area, point, scale);
        Dissolve {
            area,
            scale,
            point,
            open_radius,
            extent: open_radius,
            shadow: progress * progress,
            timeline: Timeline::new(duration::RESPONSE, now),
        }
    }

    fn finished(&self, now: Instant) -> bool {
        self.timeline()
            .is_none_or(|timeline| timeline.finished(now))
    }

    pub fn open(self, sheet: Sheet, window: &Window, cx: &App) -> Div {
        let frame = div().relative().rounded(scaled(sheet.radius));
        let with_border = |element: Div, color| match sheet.border {
            Some(_) => element.border(scaled(stroke::THIN)).border_color(color),
            None => element,
        };
        let border = sheet.border.map_or(to_hsla(sheet.background), to_hsla);
        if self.finished(now(cx)) {
            let ready = with_border(frame, border).bg(to_hsla(sheet.background));
            return match sheet.border {
                Some(_) => ready.shadow(size::float_shadows(UiScale::of(window))),
                None => ready,
            };
        }
        let outside = match sheet.border {
            Some(_) => -stroke::THIN,
            None => 0.0,
        };
        with_border(frame, gpui::transparent_black()).child(
            canvas(
                |_, _, _| (),
                move |area, (), window, cx| self.paint(area, sheet, window, cx),
            )
            .absolute()
            .inset(scaled(outside)),
        )
    }

    fn paint(self, area: Bounds<Pixels>, sheet: Sheet, window: &mut Window, cx: &App) {
        let now = now(cx);
        let Some(timeline) = self.timeline() else {
            return;
        };
        let progress = self.progress(now);
        let scale = UiScale::of(window);
        let point = to_cells(area, self.point_at(area), scale);
        let elapsed =
            Advance::from_point(point, front::MEDIUM, progress).on_grid(grid_of(area, scale));
        if sheet.border.is_some() {
            paint_shadow(area, sheet.radius, progress * progress, window);
        }
        paint_cells(area, sheet.radius, sheet.background, elapsed, window);
        if let Some(stroke) = sheet.stroke() {
            clip(area, elapsed, window, |window| {
                paint_stroke(area, &stroke, window);
            });
        }
        on_beat(timeline.next_tick(now), window, cx);
    }
}

impl Dissolve {
    pub fn with_other(self, area: Bounds<Pixels>) -> (Self, Self) {
        let open_radius = path_to_end(area, self.point, self.scale);
        let extent = self.extent.max(open_radius);
        (
            Self { extent, ..self },
            Self {
                area,
                open_radius,
                extent,
                ..self
            },
        )
    }

    pub fn finished(&self, now: Instant) -> bool {
        self.timeline.finished(now)
    }

    fn remains(&self, now: Instant, around: usize) -> impl Fn(GridCell) -> bool + use<> {
        let grid = grid_of(self.area, self.scale);
        let (column, row) = to_cells(self.area, self.point, self.scale);
        let origin = Origin::Point { column, row };
        let missing = 1.0 - self.timeline.progress(curve::EASE_OUT, now);
        let limit = self.open_radius.min(self.extent * missing);
        let clamp_to_sheet = move |cell: usize, total: usize| {
            cell.saturating_sub(around).min(total.saturating_sub(1))
        };
        move |cell| {
            let nearest = GridCell {
                column: clamp_to_sheet(cell.column, grid.0),
                row: clamp_to_sheet(cell.row, grid.1),
            };
            let order =
                origin.distance(nearest, grid) + front::MEDIUM * bayer(cell.column, cell.row);
            order < limit
        }
    }

    fn paint_shadow(&self, radius: f32, now: Instant, window: &mut Window) {
        let shadows = shadows_with(self.shadow, self.scale);
        clip(
            self.area.dilate(self.scale.draw(SHADOW_REACH)),
            self.remains(now, SHADOW_CELLS),
            window,
            |window| {
                let radius = self.scale.draw(radius);
                window.paint_drop_shadows(self.area, radius.into(), &shadows);
            },
        );
    }

    pub fn clip(&self, now: Instant) -> Clip {
        cells_only(self.area, self.scale, self.remains(now, 0))
    }

    pub fn close(self, sheet: Sheet, clip: &Clip, cx: &App) -> Div {
        let clip = clip.clone();
        let now = now(cx);
        let painting = canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                let area = self.area;
                if sheet.border.is_some() {
                    self.paint_shadow(sheet.radius, now, window);
                }
                clip.paint(area, window, |window| {
                    paint_plain(area, sheet.radius, sheet.background, window);
                    if let Some(stroke) = sheet.stroke() {
                        paint_stroke(area, &stroke, window);
                    }
                });
                on_beat(self.timeline.next_tick(now), window, cx);
            },
        );
        let border = sheet.border.map_or(0.0, |_| stroke::THIN);
        div()
            .relative()
            .w(self.area.size.width)
            .h(self.area.size.height)
            .border(scaled(border))
            .border_color(gpui::transparent_black())
            .child(painting.absolute().inset(scaled(-border)))
    }
}

fn path_to_end(area: Bounds<Pixels>, point: Point<Pixels>, scale: UiScale) -> f32 {
    let (column, row) = to_cells(area, point, scale);
    Origin::Point { column, row }.max_distance(grid_of(area, scale)) + front::MEDIUM
}

fn inside(area: Bounds<Pixels>, anchor_point: Point<Pixels>) -> Point<Pixels> {
    point(
        anchor_point.x.max(area.left()).min(area.right()),
        anchor_point.y.max(area.top()).min(area.bottom()),
    )
}

fn around(area: Bounds<Pixels>, scale: UiScale) -> [Bounds<Pixels>; 4] {
    let outside = area.dilate(scale.draw(SHADOW_REACH));
    [
        Bounds::from_corners(outside.origin, point(outside.right(), area.top())),
        Bounds::from_corners(point(outside.left(), area.bottom()), outside.bottom_right()),
        Bounds::from_corners(point(outside.left(), area.top()), area.bottom_left()),
        Bounds::from_corners(area.top_right(), point(outside.right(), area.bottom())),
    ]
}

fn shadows_with(strength: f32, scale: UiScale) -> Vec<BoxShadow> {
    let mut shadows = size::float_shadows(scale);
    for shadow in &mut shadows {
        shadow.color.a *= strength;
    }
    shadows
}

fn paint_shadow(area: Bounds<Pixels>, radius: f32, strength: f32, window: &mut Window) {
    let scale = UiScale::of(window);
    let shadows = shadows_with(strength, scale);
    for bounds in around(area, scale) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            window.paint_drop_shadows(area, scale.draw(radius).into(), &shadows);
        });
    }
}

pub(crate) fn surface(unfold: Unfold, window: &Window, cx: &App) -> Div {
    unfold
        .open(Sheet::floating(radius::FLOATING, cx), window, cx)
        .occlude()
        .flex()
        .flex_col()
        .p(scaled(space::S4))
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use gpui::px;

    use super::*;

    fn opening_since(since: Instant) -> Unfold {
        Unfold {
            anchor: None,
            since: Some(since),
        }
    }

    #[test]
    fn the_second_line_comes_after_the_first() {
        let start = Instant::now();
        let unfold = opening_since(start);
        let at = |index, ms| unfold.row_arrival(index, start + Duration::from_millis(ms));
        assert_eq!(at(0, 100), 0.0);
        assert!(at(0, 160) > at(1, 160) && at(1, 160) == 0.0);
        assert_eq!((at(0, 300), at(1, 367)), (1.0, 1.0));
        assert_eq!(at(5, 500), at(40, 500));
    }

    #[test]
    fn ready_one_waits_for_nothing() {
        let now = Instant::now();
        assert_eq!(Unfold::ready().row_arrival(3, now), 1.0);
        assert!(Unfold::ready().finished(now));
        assert!(!opening_since(now).finished(now));
        assert!(opening_since(now).finished(now + duration::SWAP));
    }

    #[test]
    fn calling_button_stays_outside_but_the_front_starts_at_the_edge() {
        let area = Bounds::new(point(px(20.0), px(52.0)), size(px(180.0), px(100.0)));
        assert_eq!(
            inside(area, point(px(34.0), px(34.0))),
            point(px(34.0), px(52.0))
        );
    }

    fn sheet(x: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(50.0)), size(px(180.0), px(130.0)))
    }

    fn remaining(dissolve: &Dissolve, now: Instant) -> Vec<(usize, usize)> {
        let (columns, rows) = grid_of(dissolve.area, UiScale::default());
        let remains = dissolve.remains(now, 0);
        (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .filter(|(column, row)| {
                remains(GridCell {
                    column: *column,
                    row: *row,
                })
            })
            .collect()
    }

    #[test]
    fn the_exit_starts_on_the_first_frame_and_retreats_to_the_point() {
        let start = Instant::now();
        let anchor = point(px(110.0), px(100.0));
        let unfold = Unfold {
            anchor: Some(anchor),
            since: None,
        };
        let dissolve = unfold.dissolve(sheet(20.0), UiScale::default(), start);
        let frames: Vec<_> = (0..10)
            .map(|beat| remaining(&dissolve, start + duration::BEAT * beat))
            .collect();
        let whole = 45 * 33;
        assert!((whole / 3..whole * 9 / 10).contains(&frames[0].len()));
        for pair in frames.windows(2) {
            assert!(pair[1].iter().all(|cell| pair[0].contains(cell)));
        }
        assert!(frames[4].iter().all(|(column, row)| {
            column.abs_diff(22) <= front::MEDIUM as usize
                && row.abs_diff(12) <= front::MEDIUM as usize
        }));
        assert!(!frames[4].is_empty() && frames[9].is_empty());
        assert!(dissolve.finished(start + duration::RESPONSE));
    }

    #[test]
    fn closing_midway_through_the_opening_does_not_show_what_had_not_opened_yet() {
        let start = Instant::now();
        let unfold = opening_since(start);
        let area = sheet(20.0);
        let now = start + duration::BEAT;
        let point = to_cells(area, area.origin, UiScale::default());
        let progress = unfold.progress(now);
        let already_open = Advance::from_point(point, front::MEDIUM, progress)
            .on_grid(grid_of(area, UiScale::default()));
        let remaining = remaining(&unfold.dissolve(area, UiScale::default(), now), now);
        assert!(!remaining.is_empty());
        assert!(remaining.iter().all(|(column, row)| already_open(GridCell {
            column: *column,
            row: *row
        })));
    }

    #[test]
    fn submenu_farther_from_the_point_vanishes_first() {
        let start = Instant::now();
        let (near, far) = Unfold::ready()
            .dissolve(sheet(20.0), UiScale::default(), start)
            .with_other(sheet(204.0));
        let at =
            |dissolve: &Dissolve, beat| remaining(dissolve, start + duration::BEAT * beat).len();
        assert!(at(&near, 0) > at(&far, 0) && at(&far, 0) > 0);
        assert!(at(&near, 2) > 0 && at(&far, 2) == 0);
        assert_eq!((at(&near, 9), at(&far, 9)), (0, 0));
    }
}

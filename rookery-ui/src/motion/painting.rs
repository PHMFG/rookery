use std::ops::Range;

use gpui::{
    BorderStyle, Bounds, ContentMask, Pixels, Point, Window, fill, point, px, quad, size,
    transparent_black,
};
use rookery_tokens::{Color, cell, front};

use crate::appearance::to_hsla;
use crate::motion::bands::{Band, GridCell, merge_cells_within};
use crate::motion::clip::Clip;
use crate::motion::outline::{Departure, Outline};

pub(crate) fn grid_of(area: Bounds<Pixels>) -> (usize, usize) {
    let count = |size: Pixels| (f32::from(size) / cell::MOTION).ceil().max(0.0) as usize;
    (count(area.size.width), count(area.size.height))
}

pub(crate) fn to_cells(area: Bounds<Pixels>, point: Point<Pixels>) -> (f32, f32) {
    let inside = point - area.origin;
    (
        f32::from(inside.x) / cell::MOTION,
        f32::from(inside.y) / cell::MOTION,
    )
}

fn band_bounds(band: Band, area: Bounds<Pixels>) -> Bounds<Pixels> {
    let side = px(cell::MOTION);
    let origin = area.origin + point(side * band.column as f32, side * band.row as f32);
    let extent = size(side * band.columns as f32, side * band.rows as f32);
    Bounds::new(origin, extent).intersect(&area)
}

fn visible_range(
    area: Bounds<Pixels>,
    (columns, rows): (usize, usize),
    window: &Window,
) -> (Range<usize>, Range<usize>) {
    let visible = area.intersect(&window.content_mask().bounds);
    if visible.size.width <= px(0.0) || visible.size.height <= px(0.0) {
        return (0..0, 0..0);
    }
    let start = |position_along: Pixels, base: Pixels, limit: usize| {
        ((f32::from(position_along - base) / cell::MOTION)
            .floor()
            .max(0.0) as usize)
            .min(limit)
    };
    let end = |position_along: Pixels, base: Pixels, limit: usize| {
        ((f32::from(position_along - base) / cell::MOTION)
            .ceil()
            .max(0.0) as usize)
            .min(limit)
    };
    (
        start(visible.left(), area.left(), columns)..end(visible.right(), area.left(), columns),
        start(visible.top(), area.top(), rows)..end(visible.bottom(), area.top(), rows),
    )
}

pub(crate) fn clip(
    area: Bounds<Pixels>,
    lit: impl Fn(GridCell) -> bool,
    window: &mut Window,
    mut paint: impl FnMut(&mut Window),
) {
    let (columns, rows) = visible_range(area, grid_of(area), window);
    for band in merge_cells_within(columns, rows, lit) {
        let mask = ContentMask {
            bounds: band_bounds(band, area),
        };
        window.with_content_mask(Some(mask), &mut paint);
    }
}

pub(crate) fn cells_only(area: Bounds<Pixels>, lit: impl Fn(GridCell) -> bool) -> Clip {
    let (columns, rows) = grid_of(area);
    let bands = merge_cells_within(0..columns, 0..rows, lit);
    Clip::from_parts(bands.into_iter().map(|band| band_bounds(band, area)))
}

pub(crate) fn paint_cells(
    area: Bounds<Pixels>,
    radius: f32,
    color: Color,
    lit: impl Fn(GridCell) -> bool,
    window: &mut Window,
) {
    let (columns, rows) = visible_range(area, grid_of(area), window);
    let full = fill(area, to_hsla(color)).corner_radii(px(radius));
    for band in merge_cells_within(columns, rows, lit) {
        let place = band_bounds(band, area);
        if touches_corner(place, area, px(radius)) {
            let mask = ContentMask { bounds: place };
            window.with_content_mask(Some(mask), |window| window.paint_quad(full.clone()));
        } else {
            window.paint_quad(fill(place, to_hsla(color)));
        }
    }
}

fn touches_corner(place: Bounds<Pixels>, area: Bounds<Pixels>, radius: Pixels) -> bool {
    let near_horizontal_edge =
        place.left() < area.left() + radius || place.right() > area.right() - radius;
    let near_vertical_edge =
        place.top() < area.top() + radius || place.bottom() > area.bottom() - radius;
    near_horizontal_edge && near_vertical_edge
}

pub(crate) fn paint_plain(area: Bounds<Pixels>, radius: f32, color: Color, window: &mut Window) {
    window.paint_quad(fill(area, to_hsla(color)).corner_radii(px(radius)));
}

pub(crate) fn paint_cell(origin: Point<Pixels>, color: Color, window: &mut Window) {
    let side = px(cell::MOTION);
    window.paint_quad(fill(Bounds::new(origin, size(side, side)), to_hsla(color)));
}

pub(crate) struct Stroke {
    pub radius: f32,
    pub thickness: f32,
    pub color: Color,
}

pub(crate) fn paint_stroke(area: Bounds<Pixels>, stroke: &Stroke, window: &mut Window) {
    window.paint_quad(quad(
        area,
        px(stroke.radius),
        transparent_black(),
        px(stroke.thickness),
        to_hsla(stroke.color),
        BorderStyle::Solid,
    ));
}

pub(crate) fn run_stroke(
    area: Bounds<Pixels>,
    stroke: &Stroke,
    departure: Departure,
    progress: f32,
    window: &mut Window,
) {
    if progress >= 1.0 {
        return paint_stroke(area, stroke, window);
    }
    let outline = Outline {
        grid: grid_of(area),
        corner: (stroke.radius / cell::MOTION).ceil() as usize,
        departure,
    };
    clip(
        area,
        outline.has_passed(front::MEDIUM, progress),
        window,
        |window| paint_stroke(area, stroke, window),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(10.0), px(20.0)), size(px(width), px(height)))
    }

    #[test]
    fn the_grid_covers_the_whole_component() {
        assert_eq!(grid_of(area(28.0, 28.0)), (7, 7));
        assert_eq!(grid_of(area(29.0, 1.0)), (8, 1));
        assert_eq!(grid_of(area(0.0, 0.0)), (0, 0));
    }

    #[test]
    fn the_last_cell_stays_inside_the_component() {
        let band = Band {
            column: 6,
            row: 0,
            columns: 2,
            rows: 1,
        };
        let place = band_bounds(band, area(29.0, 28.0));
        assert_eq!(place.right(), px(39.0));
    }

    #[test]
    fn only_the_corner_needs_the_curve() {
        let element = area(100.0, 40.0);
        let at = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(4.0), px(4.0)));
        assert!(touches_corner(at(10.0, 20.0), element, px(8.0)));
        assert!(touches_corner(at(106.0, 56.0), element, px(8.0)));
        assert!(!touches_corner(at(50.0, 20.0), element, px(8.0)));
        assert!(!touches_corner(at(10.0, 40.0), element, px(8.0)));
    }
}

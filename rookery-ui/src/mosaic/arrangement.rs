use gpui::{Bounds, Pixels, point, px, size};
use rookery_tokens::{height, radius, space};

use super::{MAX_COLUMN, MIN_COLUMN, TileSource};
use crate::scale::UiScale;
use crate::size;
use crate::tile_layout::{TileLayout, TileRect};

pub(super) const MARGIN: f64 = space::S12 as f64;
const ROW_HEIGHT: f32 = height::CONTROL_LARGE;
const ROW_PHOTO: (f32, f32) = (40.0, 28.0);
pub(super) const NAME_INDENT: f32 = ROW_PHOTO.0 + space::S4 + space::S8;
const SQUARE: f32 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Mosaic,
    Grid,
    List,
}

impl ViewMode {
    fn height_per_width(self, source: &dyn TileSource, index: usize) -> f32 {
        match self {
            Self::Grid => SQUARE,
            Self::Mosaic | Self::List => {
                let tile = source.tile(index);
                tile.height / tile.width
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Captions {
    #[default]
    Hidden,
    Visible,
}

impl Captions {
    fn height(self) -> f32 {
        match self {
            Self::Hidden => 0.0,
            Self::Visible => space::S4 + size::CAPTION_HEIGHT,
        }
    }
}

pub(super) fn column_at(min_column: f32, scale: UiScale) -> f32 {
    let narrowest = f32::from(scale.draw(MIN_COLUMN)).min(MAX_COLUMN);
    let room_to_grow = (MAX_COLUMN - min_column) / (MAX_COLUMN - MIN_COLUMN);
    scale.points(px(min_column + (narrowest - MIN_COLUMN) * room_to_grow))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub photo: Bounds<Pixels>,
    pub item: Bounds<Pixels>,
    pub radius: f32,
}

pub(super) struct Arrangement {
    pub layout: TileLayout,
    pub width: Pixels,
    pub scale: UiScale,
    pub view: ViewMode,
    caption: Captions,
}

#[derive(Clone, Copy)]
pub(super) struct Viewport {
    pub area: Bounds<Pixels>,
    pub scroll: f64,
}

impl Arrangement {
    pub fn new(
        source: &dyn TileSource,
        width: Pixels,
        scale: UiScale,
        min_column: f32,
        view: ViewMode,
        caption: Captions,
    ) -> Self {
        let usable_width = scale.points(width) - 2.0 * space::S12;
        let layout = match view {
            ViewMode::List => TileLayout::as_list(source.total(), usable_width, ROW_HEIGHT),
            ViewMode::Mosaic | ViewMode::Grid => {
                let ratios = (0..source.total()).map(|index| view.height_per_width(source, index));
                TileLayout::with_captions(
                    ratios,
                    usable_width,
                    min_column,
                    space::S12,
                    caption.height(),
                )
            }
        };
        Self {
            layout,
            width,
            scale,
            view,
            caption,
        }
    }

    pub fn row_width(&self) -> Pixels {
        self.width - self.scale.draw(2.0 * space::S12)
    }

    pub fn shows_badge(&self) -> bool {
        self.view != ViewMode::List
    }

    pub fn has_text(&self) -> bool {
        self.view == ViewMode::List || self.caption == Captions::Visible
    }

    pub fn slot(&self, place: &TileRect, ratio: f32, viewport: Viewport) -> Slot {
        let draw = |points| self.scale.draw(points);
        let top = (place.top - viewport.scroll) as f32 + space::S12;
        let origin = viewport.area.origin + point(draw(place.x + space::S12), draw(top));
        let whole = Bounds::new(origin, size(draw(place.width), draw(place.height)));
        match self.view {
            ViewMode::Mosaic | ViewMode::Grid => {
                let with_text = size(
                    whole.size.width,
                    whole.size.height + draw(self.caption.height()),
                );
                Slot {
                    photo: whole,
                    item: Bounds::new(origin, with_text),
                    radius: radius::CONTROL,
                }
            }
            ViewMode::List => Slot {
                photo: in_row(whole, ratio, self.scale),
                item: whole,
                radius: radius::CELL,
            },
        }
    }

    pub fn text_bounds(&self, slot: &Slot) -> Bounds<Pixels> {
        let draw = |points| self.scale.draw(points);
        match self.view {
            ViewMode::Mosaic | ViewMode::Grid => Bounds::new(
                point(slot.photo.left(), slot.photo.bottom() + draw(space::S4)),
                size(slot.photo.size.width, draw(size::CAPTION_HEIGHT)),
            ),
            ViewMode::List => Bounds::from_corners(
                point(slot.item.left() + draw(NAME_INDENT), slot.item.top()),
                point(slot.item.right() - draw(space::S8), slot.item.bottom()),
            ),
        }
    }
}

fn in_row(row: Bounds<Pixels>, ratio: f32, scale: UiScale) -> Bounds<Pixels> {
    let (max_width, max_height) = ROW_PHOTO;
    let width = (max_height / ratio).min(max_width);
    let height = width * ratio;
    let origin = point(
        row.left() + scale.draw(space::S4 + (max_width - width) / 2.0),
        row.center().y - scale.draw(height / 2.0),
    );
    Bounds::new(origin, size(scale.draw(width), scale.draw(height)))
}

pub(super) fn on_the_way(
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    progress: f32,
    scale: UiScale,
) -> Bounds<Pixels> {
    let axis = |from: Pixels, to: Pixels| scale.between(from, to, progress);
    let side = |from: Pixels, to: Pixels| {
        let shrank = to < from && progress > 1.0;
        if shrank { to } else { axis(from, to) }
    };
    Bounds::new(
        point(axis(from.left(), to.left()), axis(from.top(), to.top())),
        size(
            side(from.size.width, to.size.width),
            side(from.size.height, to.size.height),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_grow_with_the_text_up_to_the_widest_column() {
        let drawn = |column, percent| {
            let scale = UiScale::from_percent(percent);
            f32::from(scale.draw(column_at(column, scale)))
        };
        for column in [MIN_COLUMN, 180.0, 233.0, MAX_COLUMN] {
            assert_eq!(column_at(column, UiScale::default()), column);
            for percent in [125, 150, 175, 200] {
                assert!(drawn(column, percent) <= MAX_COLUMN);
                assert!(drawn(column, percent) >= column);
            }
        }
        assert_eq!(drawn(MIN_COLUMN, 200), 2.0 * MIN_COLUMN);
        assert!(drawn(180.0, 200) > drawn(MIN_COLUMN, 200));
        assert!(drawn(180.0, 200) > drawn(180.0, 150));
    }

    #[test]
    fn the_row_photo_fits_and_keeps_its_ratio() {
        let row = Bounds::new(point(px(0.0), px(100.0)), size(px(500.0), px(36.0)));
        let landscape = in_row(row, 0.5, UiScale::default());
        assert_eq!(landscape.size, size(px(40.0), px(20.0)));
        let upright = in_row(row, 2.0, UiScale::default());
        assert_eq!(upright.size, size(px(14.0), px(28.0)));
        assert_eq!(upright.center().y, px(118.0));
    }

    #[test]
    fn on_the_way_the_photo_changes_place_and_size_together() {
        let from = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let to = Bounds::new(point(px(100.0), px(50.0)), size(px(40.0), px(20.0)));
        let middle = on_the_way(from, to, 0.5, UiScale::default());
        assert_eq!(middle.origin, point(px(50.0), px(25.0)));
        assert_eq!(middle.size, size(px(120.0), px(60.0)));
        assert_eq!(on_the_way(from, to, 1.0, UiScale::default()), to);
    }

    #[test]
    fn what_shrinks_overshoots_the_place_but_not_the_size() {
        let large = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let small = Bounds::new(point(px(100.0), px(50.0)), size(px(14.0), px(28.0)));
        let midway = on_the_way(large, small, 1.08, UiScale::default());
        assert_eq!(midway.size, small.size);
        assert!(midway.left() > small.left());
        assert!(
            on_the_way(small, large, 1.08, UiScale::default())
                .size
                .width
                > large.size.width
        );
    }
}

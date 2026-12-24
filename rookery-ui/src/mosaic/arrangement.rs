use gpui::{Bounds, Pixels, point, px, size};
use rookery_tokens::{height, radius, space};

use super::TileSource;
use crate::motion::curve::between;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub photo: Bounds<Pixels>,
    pub item: Bounds<Pixels>,
    pub radius: f32,
}

pub(super) struct Arrangement {
    pub layout: TileLayout,
    pub width: Pixels,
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
        min_column: f32,
        view: ViewMode,
        caption: Captions,
    ) -> Self {
        let usable_width = f32::from(width) - 2.0 * space::S12;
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
            view,
            caption,
        }
    }

    pub fn row_width(&self) -> Pixels {
        self.width - px(2.0 * space::S12)
    }

    pub fn shows_badge(&self) -> bool {
        self.view != ViewMode::List
    }

    pub fn has_text(&self) -> bool {
        self.view == ViewMode::List || self.caption == Captions::Visible
    }

    pub fn slot(&self, place: &TileRect, ratio: f32, viewport: Viewport) -> Slot {
        let top = (place.top - viewport.scroll) as f32 + space::S12;
        let origin = viewport.area.origin + point(px(place.x + space::S12), px(top));
        let whole = Bounds::new(origin, size(px(place.width), px(place.height)));
        match self.view {
            ViewMode::Mosaic | ViewMode::Grid => {
                let with_text = size(
                    whole.size.width,
                    whole.size.height + px(self.caption.height()),
                );
                Slot {
                    photo: whole,
                    item: Bounds::new(origin, with_text),
                    radius: radius::CONTROL,
                }
            }
            ViewMode::List => Slot {
                photo: in_row(whole, ratio),
                item: whole,
                radius: radius::CELL,
            },
        }
    }

    pub fn text_bounds(&self, slot: &Slot) -> Bounds<Pixels> {
        match self.view {
            ViewMode::Mosaic | ViewMode::Grid => Bounds::new(
                point(slot.photo.left(), slot.photo.bottom() + px(space::S4)),
                size(slot.photo.size.width, px(size::CAPTION_HEIGHT)),
            ),
            ViewMode::List => Bounds::from_corners(
                point(slot.item.left() + px(NAME_INDENT), slot.item.top()),
                point(slot.item.right() - px(space::S8), slot.item.bottom()),
            ),
        }
    }
}

fn in_row(row: Bounds<Pixels>, ratio: f32) -> Bounds<Pixels> {
    let (max_width, max_height) = ROW_PHOTO;
    let width = (max_height / ratio).min(max_width);
    let height = width * ratio;
    let origin = point(
        row.left() + px(space::S4 + (max_width - width) / 2.0),
        row.center().y - px(height / 2.0),
    );
    Bounds::new(origin, size(px(width), px(height)))
}

pub(super) fn on_the_way(
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    progress: f32,
) -> Bounds<Pixels> {
    let axis = |from: Pixels, to: Pixels| px(between(f32::from(from), f32::from(to), progress));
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
    fn the_row_photo_fits_and_keeps_its_ratio() {
        let row = Bounds::new(point(px(0.0), px(100.0)), size(px(500.0), px(36.0)));
        let landscape = in_row(row, 0.5);
        assert_eq!(landscape.size, size(px(40.0), px(20.0)));
        let upright = in_row(row, 2.0);
        assert_eq!(upright.size, size(px(14.0), px(28.0)));
        assert_eq!(upright.center().y, px(118.0));
    }

    #[test]
    fn on_the_way_the_photo_changes_place_and_size_together() {
        let from = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let to = Bounds::new(point(px(100.0), px(50.0)), size(px(40.0), px(20.0)));
        let middle = on_the_way(from, to, 0.5);
        assert_eq!(middle.origin, point(px(50.0), px(25.0)));
        assert_eq!(middle.size, size(px(120.0), px(60.0)));
        assert_eq!(on_the_way(from, to, 1.0), to);
    }

    #[test]
    fn what_shrinks_overshoots_the_place_but_not_the_size() {
        let large = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(100.0)));
        let small = Bounds::new(point(px(100.0), px(50.0)), size(px(14.0), px(28.0)));
        let midway = on_the_way(large, small, 1.08);
        assert_eq!(midway.size, small.size);
        assert!(midway.left() > small.left());
        assert!(on_the_way(small, large, 1.08).size.width > large.size.width);
    }
}

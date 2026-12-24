use std::ops::RangeInclusive;

use gpui::{Bounds, Pixels, Point, Size, point, px, size};

pub(super) const ACTUAL_SIZE: f32 = 1.0;
const MAX_ZOOM: f32 = 4.0;
const ALMOST_NOTHING: f32 = 1e-4;
const ROUNDING_SLACK: Pixels = px(0.01);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePoint {
    pub x: f32,
    pub y: f32,
}

impl ImagePoint {
    pub(super) const CENTER: Self = Self { x: 0.5, y: 0.5 };

    pub(super) fn inside(self) -> bool {
        (0.0..=1.0).contains(&self.x) && (0.0..=1.0).contains(&self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Zoom {
    Whole,
    At(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Space {
    pub area: Bounds<Pixels>,
    pub scale: f32,
    pub size: Size<f32>,
}

impl Space {
    pub fn fits(&self) -> f32 {
        let width = f32::from(self.area.size.width) * self.scale / self.size.width;
        let height = f32::from(self.area.size.height) * self.scale / self.size.height;
        width.min(height).max(f32::EPSILON)
    }

    pub fn range(&self) -> RangeInclusive<f32> {
        let fits = self.fits();
        fits.min(ACTUAL_SIZE)..=MAX_ZOOM.max(fits)
    }

    pub fn snap(&self, zoom: f32) -> Zoom {
        let range = self.range();
        let zoom = zoom.max(*range.start()).min(*range.end());
        if (zoom / self.fits() - 1.0).abs() <= ALMOST_NOTHING {
            Zoom::Whole
        } else {
            Zoom::At(zoom)
        }
    }

    pub fn frame_at(self, zoom: Zoom, center: ImagePoint) -> Framing {
        let range = self.range();
        let zoom = match zoom {
            Zoom::Whole => self.fits(),
            Zoom::At(zoom) => zoom.clamp(*range.start(), *range.end()),
        };
        let unclamped = Framing {
            space: self,
            zoom,
            center,
        };
        let whole = unclamped.whole();
        let area = self.area.size;
        Framing {
            center: ImagePoint {
                x: clamp_center(center.x, area.width / whole.width),
                y: clamp_center(center.y, area.height / whole.height),
            },
            ..unclamped
        }
    }
}

fn clamp_center(center: f32, in_view: f32) -> f32 {
    if in_view >= 1.0 {
        0.5
    } else {
        center.clamp(in_view / 2.0, 1.0 - in_view / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Framing {
    pub space: Space,
    pub zoom: f32,
    pub center: ImagePoint,
}

impl Framing {
    fn whole(&self) -> Size<Pixels> {
        let Space {
            scale,
            size: pixel_size,
            ..
        } = self.space;
        size(
            px(pixel_size.width * self.zoom / scale),
            px(pixel_size.height * self.zoom / scale),
        )
    }

    pub fn place(&self) -> Bounds<Pixels> {
        let whole = self.whole();
        let middle = self.space.area.center();
        let on_screen = |side: Pixels| {
            let scale = self.space.scale;
            px((f32::from(side) * scale).round() / scale)
        };
        let origin = point(
            on_screen(middle.x - whole.width * self.center.x),
            on_screen(middle.y - whole.height * self.center.y),
        );
        Bounds::new(origin, whole)
    }

    pub fn longest_visible_side(&self) -> f32 {
        let whole = self.space.frame_at(Zoom::Whole, ImagePoint::CENTER);
        let place = whole.whole();
        f32::from(place.width.max(place.height)) * self.space.scale
    }

    pub fn on_screen(&self, image_point: ImagePoint) -> Point<Pixels> {
        let place = self.place();
        place.origin
            + point(
                place.size.width * image_point.x,
                place.size.height * image_point.y,
            )
    }

    pub fn on_image(&self, point: Point<Pixels>) -> ImagePoint {
        let place = self.place();
        ImagePoint {
            x: (point.x - place.left()) / place.size.width,
            y: (point.y - place.top()) / place.size.height,
        }
    }

    pub fn zoom_at(&self, zoom: f32, fixed: Point<Pixels>) -> (Zoom, ImagePoint) {
        let still = self.on_image(fixed);
        let zoom = self.space.snap(zoom);
        let new = Self {
            zoom: match zoom {
                Zoom::Whole => self.space.fits(),
                Zoom::At(zoom) => zoom,
            },
            ..*self
        };
        let (whole, middle) = (new.whole(), self.space.area.center());
        let center = ImagePoint {
            x: still.x + (middle.x - fixed.x) / whole.width,
            y: still.y + (middle.y - fixed.y) / whole.height,
        };
        (zoom, self.space.frame_at(zoom, center).center)
    }

    pub fn pan(&self, step: Point<Pixels>) -> ImagePoint {
        let whole = self.whole();
        let center = ImagePoint {
            x: self.center.x - step.x / whole.width,
            y: self.center.y - step.y / whole.height,
        };
        self.space.frame_at(Zoom::At(self.zoom), center).center
    }

    pub fn overflows_area(&self) -> (bool, bool) {
        let (whole, area) = (self.whole(), self.space.area.size);
        let overflows = |whole: Pixels, area: Pixels| whole > area + ROUNDING_SLACK;
        (
            overflows(whole.width, area.width),
            overflows(whole.height, area.height),
        )
    }
}

pub(super) fn level(zoom: f32, step: f32) -> f32 {
    let new = zoom * step;
    let crossed = (zoom < ACTUAL_SIZE) != (new < ACTUAL_SIZE) && zoom != ACTUAL_SIZE;
    if crossed { ACTUAL_SIZE } else { new }
}

pub(super) fn fraction(zoom: f32, range: &RangeInclusive<f32>) -> f32 {
    let width = (range.end() / range.start()).ln();
    if width > 0.0 {
        ((zoom / range.start()).ln() / width).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn from_fraction(fraction: f32, range: &RangeInclusive<f32>) -> f32 {
    range.start() * (range.end() / range.start()).powf(fraction)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(width: f32, height: f32) -> Space {
        Space {
            area: Bounds::new(point(px(100.0), px(50.0)), size(px(800.0), px(600.0))),
            scale: 2.0,
            size: size(width, height),
        }
    }

    fn near(one: Point<Pixels>, other: Point<Pixels>) -> bool {
        let offset = one - other;
        offset.x.abs() <= px(0.51) && offset.y.abs() <= px(0.51)
    }

    #[test]
    fn the_full_image_fits_and_stays_centered() {
        let framing = space(6000.0, 4000.0).frame_at(Zoom::Whole, ImagePoint { x: 0.0, y: 1.0 });
        let place = framing.place();
        assert!((place.size.width - px(800.0)).abs() < px(0.01));
        assert!(near(place.center(), framing.space.area.center()));
    }

    #[test]
    fn the_full_image_never_exceeds_the_area_because_of_rounding() {
        for (width, height) in [(6000.0, 4000.0), (3001.0, 1999.0), (37.0, 911.0)] {
            for gap in 0..40 {
                let mut space = space(width, height);
                space.area.size.width += px(gap as f32 * 7.3);
                let framing = space.frame_at(Zoom::Whole, ImagePoint::CENTER);
                assert_eq!(framing.overflows_area(), (false, false));
            }
        }
    }

    #[test]
    fn at_actual_size_each_image_pixel_is_one_screen_pixel() {
        for x in [0.31, 0.5, 0.777] {
            let center = ImagePoint { x, y: 0.4 };
            let place = space(6001.0, 4003.0)
                .frame_at(Zoom::At(1.0), center)
                .place();
            assert_eq!(place.size, size(px(3000.5), px(2001.5)));
            for corner in [place.left(), place.top()] {
                assert_eq!((f32::from(corner) * 2.0).fract(), 0.0);
            }
        }
    }

    #[test]
    fn point_under_the_mouse_stays_still_when_zooming_in() {
        let space = space(6000.0, 4000.0);
        let before = space.frame_at(Zoom::At(0.5), ImagePoint { x: 0.4, y: 0.6 });
        let mouse = point(px(320.0), px(410.0));
        let checked = before.on_image(mouse);
        for zoom in [0.6, 1.0, 2.5, 4.0] {
            let (zoom, center) = before.zoom_at(zoom, mouse);
            let after = space.frame_at(zoom, center);
            assert!(near(after.on_screen(checked), mouse), "{zoom:?}");
        }
    }

    #[test]
    fn the_image_never_comes_off_the_edge() {
        let space = space(6000.0, 4000.0);
        let mut framing = space.frame_at(Zoom::At(1.0), ImagePoint::CENTER);
        for step in [5000.0, -9000.0] {
            framing.center = framing.pan(point(px(step), px(step)));
            let (place, area) = (framing.place(), space.area);
            assert!(place.left() <= area.left() && place.top() <= area.top());
            assert!(place.right() >= area.right() - px(0.5));
            assert!(place.bottom() >= area.bottom() - px(0.5));
        }
    }

    #[test]
    fn a_round_trip_between_screen_and_image() {
        let framing = space(300.0, 9000.0).frame_at(Zoom::At(3.0), ImagePoint { x: 0.5, y: 0.2 });
        let point = ImagePoint { x: 0.25, y: 0.21 };
        let lap = framing.on_image(framing.on_screen(point));
        assert!((lap.x - point.x).abs() < 1e-4 && (lap.y - point.y).abs() < 1e-4);
    }

    #[test]
    fn small_image_grows_to_fit_and_returns_to_actual_size() {
        let space = space(16.0, 16.0);
        assert_eq!(space.range(), 1.0..=75.0);
        assert_eq!(space.snap(80.0), Zoom::Whole);
        assert_eq!(space.snap(9.0), Zoom::At(9.0));
        assert_eq!(space.snap(0.1), Zoom::At(1.0));
    }

    #[test]
    fn zoom_step_stops_at_actual_size() {
        assert_eq!(level(0.9, 1.25), 1.0);
        assert_eq!(level(1.0, 1.25), 1.25);
        assert_eq!(level(1.1, 0.8), 1.0);
        assert_eq!(level(1.0, 0.8), 0.8);
    }

    #[test]
    fn slider_goes_from_end_to_end() {
        let range = 0.2..=4.0;
        assert_eq!(fraction(0.2, &range), 0.0);
        assert_eq!(fraction(4.0, &range), 1.0);
        for zoom in [0.3, 1.0, 3.0] {
            let lap = from_fraction(fraction(zoom, &range), &range);
            assert!((lap - zoom).abs() < 1e-3);
        }
        assert_eq!(fraction(75.0, &(75.0..=75.0)), 0.0);
    }
}

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Render, RenderImage, Role, SharedString, Size,
    StatefulInteractiveElement, Styled, Window, canvas, div, point, px, size,
};
use rookery_tokens::{Color, curve, duration, radius, space};

use crate::appearance::{ThemeExt, to_hsla};
use crate::image::{Thumbnail, cover};
use crate::keyboard::{Close, FocusNext, FocusPrevious};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::{now, on_next_frame, still};
use crate::motion::curve::between;
use crate::motion::painting::paint_plain;
use crate::motion::playback::Slide;
use crate::scale::UiScale;

const MARGIN: f32 = space::S32;

#[derive(Clone)]
enum ImageState {
    NoneYet,
    Thumbnail(Thumbnail),
    Whole(Arc<RenderImage>),
}

#[derive(Clone)]
pub struct Photo {
    name: SharedString,
    color: Color,
    origin: Bounds<Pixels>,
    ratio: f32,
    image: ImageState,
}

impl Photo {
    pub fn new(
        name: impl Into<SharedString>,
        color: Color,
        origin: Bounds<Pixels>,
        height_per_width: f32,
    ) -> Self {
        Self {
            name: name.into(),
            color,
            origin,
            ratio: height_per_width.max(f32::EPSILON).min(f32::EPSILON.recip()),
            image: ImageState::NoneYet,
        }
    }

    pub fn with_image(mut self, image: Arc<RenderImage>) -> Self {
        self.image = ImageState::Whole(image);
        self
    }

    pub fn origin(&self) -> Bounds<Pixels> {
        self.origin
    }

    pub fn color(&self) -> Color {
        self.color
    }

    pub(crate) fn with_thumbnail(mut self, image: Thumbnail) -> Self {
        self.image = ImageState::Thumbnail(image);
        self
    }

    pub(crate) fn name(&self) -> SharedString {
        self.name.clone()
    }

    pub(crate) fn ratio(&self) -> f32 {
        self.ratio
    }

    pub(crate) fn paint(&self, place: Bounds<Pixels>, radius: f32, window: &mut Window) {
        let (plate, image) = match &self.image {
            ImageState::NoneYet => return paint_plain(place, radius, self.color, window),
            ImageState::Thumbnail(image) => (image.plate_covering(place), &image.plate),
            ImageState::Whole(image) => {
                let size = image.size(0);
                let ratio = size.height.0 as f32 / size.width.0 as f32;
                (cover(place, ratio), image)
            }
        };
        let radius = UiScale::of(window).draw(radius);
        let _no_gpu_space =
            window.paint_image(place, plate, radius.into(), image.clone(), 0, false);
    }
}

fn open_bounds(screen: Size<Pixels>, ratio: f32, scale: UiScale) -> Bounds<Pixels> {
    let margin = f32::from(scale.draw(MARGIN));
    let fits = |side: Pixels| (f32::from(side) - 2.0 * margin).max(1.0);
    let width = fits(screen.width).min(fits(screen.height) / ratio);
    let height = width * ratio;
    let origin = point(
        (screen.width - px(width)) / 2.0,
        (screen.height - px(height)) / 2.0,
    );
    Bounds::new(origin, size(px(width), px(height)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heading {
    Opening,
    Closing,
}

struct Dive {
    photo: Photo,
    heading: Heading,
    departure: f32,
    slide: Option<Slide>,
}

impl Dive {
    fn openness(&self, now: Instant) -> f32 {
        let end = match self.heading {
            Heading::Opening => 1.0,
            Heading::Closing => 0.0,
        };
        self.slide.map_or(end, |slide| {
            between(self.departure, end, slide.progress(curve::SPRING, now))
        })
    }

    fn place(&self, screen: Size<Pixels>, scale: UiScale, now: Instant) -> (Bounds<Pixels>, f32) {
        let (from, to) = (
            self.photo.origin,
            open_bounds(screen, self.photo.ratio, scale),
        );
        let openness = self.openness(now);
        let axis = |from: Pixels, to: Pixels| {
            if openness >= 0.0 {
                scale.between(from, to, openness)
            } else {
                scale.between(to, from, 1.0 - openness)
            }
        };
        let place = Bounds::new(
            point(axis(from.left(), to.left()), axis(from.top(), to.top())),
            size(
                axis(from.size.width, to.size.width).max(px(1.0)),
                axis(from.size.height, to.size.height).max(px(1.0)),
            ),
        );
        let radius = radius::CONTROL + (radius::PANEL - radius::CONTROL) * openness.clamp(0.0, 1.0);
        (place, radius)
    }

    fn finished(&self, now: Instant) -> bool {
        self.slide.is_none_or(|slide| slide.finished(now))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewClosed;

pub struct Preview {
    dive: Option<Dive>,
    focus: FocusHandle,
    before: Option<FocusHandle>,
}

impl EventEmitter<PreviewClosed> for Preview {}

impl Focusable for Preview {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Preview {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            dive: None,
            focus: cx.focus_handle(),
            before: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.dive
            .as_ref()
            .is_some_and(|dive| dive.heading == Heading::Opening)
    }

    pub fn open(&mut self, photo: Photo, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() {
            self.before = window.focused(cx);
        }
        self.dive = Some(Dive {
            photo,
            heading: Heading::Opening,
            departure: 0.0,
            slide: (!still(cx)).then(|| Slide::new(duration::SLIDE, now(cx))),
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub fn set_image(&mut self, image: Arc<RenderImage>, cx: &mut Context<Self>) {
        if let Some(dive) = &mut self.dive {
            dive.photo.image = ImageState::Whole(image);
            cx.notify();
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() {
            return;
        }
        let (now, still) = (now(cx), still(cx));
        self.dive = self.dive.take().filter(|_| !still).map(|dive| {
            let departure = dive.openness(now);
            Dive {
                heading: Heading::Closing,
                departure,
                slide: Some(Slide::new(duration::SLIDE, now)),
                ..dive
            }
        });
        match self.before.take() {
            Some(before) => before.focus(window, cx),
            None => window.blur(cx),
        }
        cx.emit(PreviewClosed);
        cx.notify();
    }

    fn press_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
            self.close(window, cx);
            cx.stop_propagation();
        }
    }
}

fn drawing(photo: Photo, place: Bounds<Pixels>, radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| photo.paint(place, radius, window),
    )
    .absolute()
    .size_full()
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().absolute();
        let now = now(cx);
        let is_open = self.is_open();
        if !is_open && self.dive.as_ref().is_some_and(|dive| dive.finished(now)) {
            self.dive = None;
        }
        let Some(dive) = &self.dive else {
            return root;
        };
        if !dive.finished(now) {
            on_next_frame(window);
        }
        let (place, radius) = dive.place(window.viewport_size(), UiScale::of(window), now);
        let photo = drawing(dive.photo.clone(), place, radius);
        let screen = Placement::WholeWindow;
        if !is_open {
            let returning = div().size_full().child(photo);
            return root.child(suspend(returning, screen, Layer::Dialog));
        }
        let veil = div()
            .id("preview")
            .role(Role::Dialog)
            .aria_label(dive.photo.name.clone())
            .a11y_synthetic_children(|tree| tree.parent_node().set_modal())
            .track_focus(&self.focus)
            .occlude()
            .size_full()
            .bg(to_hsla(cx.theme().background.veil))
            .on_key_down(cx.listener(Self::press_key))
            .on_action(|_: &FocusNext, _, _| {})
            .on_action(|_: &FocusPrevious, _, _| {})
            .on_action(cx.listener(|preview, _: &Close, window, cx| preview.close(window, cx)))
            .on_click(cx.listener(|preview, _, window, cx| preview.close(window, cx)))
            .child(photo);
        root.child(suspend(veil, screen, Layer::Dialog))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rookery_tokens::neutral;

    use super::*;

    const SCREEN: Size<Pixels> = Size {
        width: px(864.0),
        height: px(664.0),
    };

    fn dive(start: Instant) -> Dive {
        let origin = Bounds::new(point(px(20.0), px(40.0)), size(px(100.0), px(75.0)));
        Dive {
            photo: Photo::new("toucan", neutral::N300, origin, 0.75),
            heading: Heading::Opening,
            departure: 0.0,
            slide: Some(Slide::new(duration::SLIDE, start)),
        }
    }

    #[test]
    fn the_photo_grows_from_its_place_overshoots_the_size_and_comes_back() {
        let start = Instant::now();
        let dive = dive(start);
        let at = |ms| {
            dive.place(
                SCREEN,
                UiScale::default(),
                start + Duration::from_millis(ms),
            )
        };
        assert_eq!(at(0), (dive.photo.origin, radius::CONTROL));
        let (end, end_radius) = at(400);
        assert_eq!(end.size, size(px(800.0), px(600.0)));
        assert_eq!(end_radius, radius::PANEL);
        assert!((0..40).any(|step| at(step * 10).0.size.width > px(805.0)));
        assert!((0..40).all(|step| at(step * 10).0.size.width <= px(812.0)));
    }

    #[test]
    fn a_portrait_photo_fits_by_height() {
        let place = open_bounds(SCREEN, 2.0, UiScale::default());
        assert_eq!(place.size, size(px(300.0), px(600.0)));
        assert_eq!(place.center(), point(px(432.0), px(332.0)));
    }

    #[test]
    fn closing_midway_returns_from_where_the_photo_is() {
        let start = Instant::now();
        let midway = dive(start);
        let middle = start + Duration::from_millis(100);
        let returning = Dive {
            heading: Heading::Closing,
            departure: midway.openness(middle),
            slide: Some(Slide::new(duration::SLIDE, middle)),
            photo: midway.photo.clone(),
        };
        assert_eq!(
            returning.place(SCREEN, UiScale::default(), middle),
            midway.place(SCREEN, UiScale::default(), middle)
        );
        let end = returning.place(SCREEN, UiScale::default(), middle + duration::SLIDE);
        assert_eq!(end.0, returning.photo.origin);
    }
}

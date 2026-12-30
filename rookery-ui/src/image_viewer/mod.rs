mod blocks;
mod framing;
mod gestures;
mod scene;

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Render,
    RenderImage, Role, StatefulInteractiveElement, Styled, Task, Window, div, size,
};
use image::DynamicImage;
use rookery_tokens::{Color, Theme, radius};

pub use framing::ImagePoint;

use crate::control::{focus_visible, inner_outline, ring_color};
use crate::preview::Photo;
use crate::slider::Slider;

use blocks::{BaseLayer, Grid, ImageOpener, Points, TileAddress, base_side};
use framing::{Framing, Space, Zoom, fraction, from_fraction};
use gestures::Hand;
use scene::{Block, Scene, viewer_canvas};

const BLOCKS_PER_BATCH: usize = 8;
const SLACK: u32 = 1;
const SLIDER_STEP: f32 = 0.01;
const IDLE_DELAY: Duration = Duration::from_secs(2);

type Shade = fn(&Theme) -> Color;
type Attach = Rc<dyn Fn(&mut App) -> Vec<Attached>>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewerEvent {
    Clicked(ImagePoint),
    FailedToOpen,
}

pub struct Attached {
    point: ImagePoint,
    element: AnyElement,
}

impl Attached {
    pub fn new(point: ImagePoint, element: impl IntoElement) -> Self {
        Self {
            point,
            element: element.into_any_element(),
        }
    }
}

enum Whole {
    Outside,
    Here(Arc<Points>),
    FailedToOpen,
}

pub struct ImageViewer {
    photo: Option<Photo>,
    open: Option<ImageOpener>,
    base: Option<BaseLayer>,
    whole: Whole,
    read: Option<Task<()>>,
    idle_task: Option<Task<()>>,
    blocks: HashMap<TileAddress, Arc<RenderImage>>,
    cutting: Option<Task<()>>,
    to_release: Vec<Arc<RenderImage>>,
    zoom: Zoom,
    center: ImagePoint,
    framing: Option<Framing>,
    hand: Hand,
    attach: Option<Attach>,
    tone: Shade,
    focus: FocusHandle,
}

impl EventEmitter<ViewerEvent> for ImageViewer {}

impl Focusable for ImageViewer {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ImageViewer {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.on_release(|viewer, cx| {
            viewer.forget(cx);
        })
        .detach();
        Self {
            photo: None,
            open: None,
            base: None,
            whole: Whole::Outside,
            read: None,
            idle_task: None,
            blocks: HashMap::new(),
            cutting: None,
            to_release: Vec::new(),
            zoom: Zoom::Whole,
            center: ImagePoint::CENTER,
            framing: None,
            hand: Hand::Released,
            attach: None,
            tone: |theme| theme.background.panel,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn with_background(mut self, tone: fn(&Theme) -> Color) -> Self {
        self.tone = tone;
        self
    }

    pub fn attach(mut self, attached: impl Fn(&mut App) -> Vec<Attached> + 'static) -> Self {
        self.attach = Some(Rc::new(attached));
        self
    }

    pub fn show(
        &mut self,
        photo: Photo,
        open: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        self.forget(cx);
        self.photo = Some(photo);
        self.open = Some(Arc::new(open));
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.forget(cx);
        cx.notify();
    }

    fn forget(&mut self, cx: &mut App) {
        self.release_blocks(|_| false);
        if let Some(base) = self.base.take() {
            self.to_release.extend(base.images());
        }
        for image in self.to_release.drain(..) {
            cx.drop_image(image, None);
        }
        self.photo = None;
        self.open = None;
        self.whole = Whole::Outside;
        self.idle_task = None;
        self.cutting = None;
        self.zoom = Zoom::Whole;
        self.center = ImagePoint::CENTER;
        self.framing = None;
        self.hand = Hand::Released;
    }

    pub fn zoom(&self) -> Option<f32> {
        self.base.as_ref()?;
        Some(self.framing?.zoom)
    }

    pub fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if let Some(framing) = &self.framing {
            let middle = framing.space.area.center();
            self.zoom_at(zoom, middle, cx);
        }
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        if let Some(framing) = &self.framing {
            self.set_zoom(framing.space.fits(), cx);
        }
    }

    pub fn on_screen(&self, point: ImagePoint) -> Option<Point<Pixels>> {
        Some(self.framing?.on_screen(point))
    }

    pub fn on_image(&self, point: Point<Pixels>) -> Option<ImagePoint> {
        let framing = self.framing?;
        let in_area = framing.space.area.contains(&point);
        Some(framing.on_image(point)).filter(|found| in_area && found.inside())
    }

    pub fn zoom_slider(viewer: &Entity<Self>, cx: &App) -> Slider {
        let read = viewer.read(cx);
        let range = read
            .base
            .as_ref()
            .and(read.framing)
            .map_or(1.0..=1.0, |framing| framing.space.range());
        let progress = read.zoom().map_or(0.0, |zoom| fraction(zoom, &range));
        let (spoken, viewer) = (range.clone(), viewer.clone());
        Slider::new("zoom", "Zoom", progress, 0.0..=1.0)
            .step(SLIDER_STEP)
            .describe(move |progress| percent(from_fraction(progress, &spoken)))
            .on_change(move |progress, _, cx| {
                let zoom = from_fraction(progress, &range);
                viewer.update(cx, |viewer, cx| viewer.set_zoom(zoom, cx));
            })
    }

    fn zoom_at(&mut self, zoom: f32, fixed: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some(_), Some(framing)) = (&self.base, &self.framing) else {
            return;
        };
        let new = framing.zoom_at(zoom, fixed);
        if new != (self.zoom, self.center) {
            (self.zoom, self.center) = new;
            self.reframe();
            cx.notify();
        }
    }

    fn pan(&mut self, step: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(framing) = &self.framing {
            let center = framing.pan(step);
            if center != self.center {
                self.center = center;
                self.reframe();
                cx.notify();
            }
        }
    }

    fn reframe(&mut self) {
        self.framing = self
            .framing
            .map(|framing| framing.space.frame_at(self.zoom, self.center));
    }

    fn open_full(&mut self, new_base: Option<u32>, cx: &mut Context<Self>) {
        let (Some(open), None) = (self.open.clone(), &self.read) else {
            return;
        };
        let previous_base = self.base.as_ref().map(|base| (base.size, base.side));
        let in_memory = match &self.whole {
            Whole::Here(points) => Some(Arc::clone(points)),
            Whole::Outside | Whole::FailedToOpen => None,
        };
        let requested = Arc::clone(&open);
        let read = cx.background_executor().spawn(async move {
            let points = match in_memory {
                Some(points) => points,
                None => Arc::new(blocks::open(&open)?),
            };
            let replaced = previous_base.filter(|(size, _)| *size != points.size());
            let side = new_base.or(replaced.map(|(_, side)| side));
            let base = side.map(|side| BaseLayer::new(&points, side));
            Some((points, base))
        });
        self.read = Some(cx.spawn(async move |viewer, cx| {
            let opened = read.await;
            let _window_closed = viewer.update(cx, |viewer, cx| {
                viewer.read = None;
                let current = viewer.open.as_ref();
                if current.is_some_and(|current| Arc::ptr_eq(current, &requested)) {
                    viewer.receive(opened, cx);
                }
                cx.notify();
            });
        }));
    }

    fn receive(
        &mut self,
        opened: Option<(Arc<Points>, Option<BaseLayer>)>,
        cx: &mut Context<Self>,
    ) {
        self.whole = match opened {
            Some((points, base)) => {
                if let Some(base) = base {
                    self.set_base(base);
                }
                Whole::Here(points)
            }
            None => {
                cx.emit(ViewerEvent::FailedToOpen);
                Whole::FailedToOpen
            }
        };
    }

    fn set_base(&mut self, base: BaseLayer) {
        let size = base.size;
        let Some(old) = self.base.replace(base) else {
            return;
        };
        self.to_release.extend(old.images());
        if old.size != size {
            self.cutting = None;
            self.release_blocks(|_| false);
        }
    }

    fn rest(&mut self, cx: &mut Context<Self>) {
        if self.idle_task.is_some() || !matches!(self.whole, Whole::Here(_)) {
            return;
        }
        self.idle_task = Some(cx.spawn(async move |viewer, cx| {
            cx.background_executor().timer(IDLE_DELAY).await;
            let _window_closed = viewer.update(cx, |viewer, _| {
                viewer.idle_task = None;
                viewer.whole = Whole::Outside;
            });
        }));
    }

    fn prepare_frame(
        &mut self,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Scene> {
        let photo = self.photo.clone()?;
        let pixel_size = match &self.base {
            Some(base) => size(base.size.0 as f32, base.size.1 as f32),
            None => size(1.0, photo.ratio()),
        };
        let space = Space {
            area,
            scale: window.scale_factor(),
            size: pixel_size,
        };
        let framing = space.frame_at(self.zoom, self.center);
        if self.framing.map(|before| before.space) != Some(space) {
            let viewer = cx.entity();
            cx.defer(move |cx| viewer.update(cx, |_, cx| cx.notify()));
        }
        self.center = framing.center;
        self.framing = Some(framing);
        let (blocks, base_regions) = self.cover(&framing, cx);
        for image in self.to_release.drain(..) {
            let _already_gone = window.drop_image(image);
        }
        let base = self.base.as_ref();
        Some(Scene {
            photo,
            base: base.and_then(|base| base.level(framing.zoom)).cloned(),
            base_regions,
            place: framing.place(),
            fits: framing.overflows_area() == (false, false),
            blocks,
            attached: Vec::new(),
        })
    }

    fn cover(
        &mut self,
        framing: &Framing,
        cx: &mut Context<Self>,
    ) -> (Vec<Block>, Vec<Bounds<Pixels>>) {
        let side = base_side(framing.longest_visible_side());
        let whole = vec![framing.place()];
        let Some(base) = &self.base else {
            if matches!(self.whole, Whole::Outside) {
                self.open_full(Some(side), cx);
            }
            return (Vec::new(), whole);
        };
        if self.zoom == Zoom::Whole && !base.is_enough_for(framing.zoom) && base.can_grow(side) {
            if !matches!(self.whole, Whole::FailedToOpen) {
                self.open_full(Some(side), cx);
            }
            return (Vec::new(), whole);
        }
        if base.is_enough_for(framing.zoom) {
            self.release_blocks(|_| false);
            self.rest(cx);
            return (Vec::new(), whole);
        }
        self.idle_task = None;
        let (area, opaque) = (framing.space.area, base.opaque);
        let grid = Grid {
            size: base.size,
            place: framing.place(),
        };
        let level = Grid::level(framing.zoom);
        let requests = grid.in_view(level, area, 0);
        self.cut(&requests, &grid, area, cx);
        let missing: Vec<_> = requests
            .iter()
            .filter(|request| !self.blocks.contains_key(request))
            .map(|request| grid.core(*request))
            .collect();
        let near = grid.in_view(level, area, SLACK);
        self.release_blocks(|address| {
            if address.level == level {
                near.contains(address)
            } else {
                opaque && !missing.is_empty() && grid.core(*address).intersects(&area)
            }
        });
        let mut to_paint: Vec<_> = self
            .blocks
            .iter()
            .filter(|(address, _)| grid.core(**address).intersects(&area))
            .collect();
        to_paint.sort_by_key(|(address, _)| (address.level == level, !address.level));
        let blocks = to_paint
            .into_iter()
            .map(|(address, image)| Block {
                core: grid.core(*address),
                plate: grid.plate(*address, image),
                image: Arc::clone(image),
            })
            .collect();
        (blocks, if opaque { whole } else { missing })
    }

    fn cut(
        &mut self,
        requests: &[TileAddress],
        grid: &Grid,
        area: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let mut missing: Vec<TileAddress> = requests
            .iter()
            .filter(|request| !self.blocks.contains_key(request))
            .copied()
            .collect();
        if missing.is_empty() || self.cutting.is_some() {
            return;
        }
        let points = match &self.whole {
            Whole::Here(points) => Arc::clone(points),
            Whole::Outside => return self.open_full(None, cx),
            Whole::FailedToOpen => return,
        };
        let middle_menu = |address: &TileAddress| {
            let offset = grid.core(*address).center() - area.center();
            f32::from(offset.x).hypot(f32::from(offset.y))
        };
        missing.sort_by(|one, other| middle_menu(one).total_cmp(&middle_menu(other)));
        missing.truncate(BLOCKS_PER_BATCH);
        let cutting = cx.background_executor().spawn(async move {
            missing
                .into_iter()
                .map(|address| (address, points.cut(address)))
                .collect::<Vec<_>>()
        });
        self.cutting = Some(cx.spawn(async move |viewer, cx| {
            let cut = cutting.await;
            let _window_closed = viewer.update(cx, |viewer, cx| {
                viewer.cutting = None;
                viewer.blocks.extend(cut);
                cx.notify();
            });
        }));
    }

    fn release_blocks(&mut self, stays: impl Fn(&TileAddress) -> bool) {
        let leaving = self.blocks.extract_if(|address, _| !stays(address));
        self.to_release.extend(leaving.map(|(_, image)| image));
    }
}

fn percent(zoom: f32) -> String {
    format!("{:.0}%", zoom * 100.0)
}

impl Render for ImageViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = self.photo.as_ref().map(Photo::name).unwrap_or_default();
        let moves = self
            .framing
            .is_some_and(|framing| framing.overflows_area() != (false, false));
        let hand = match (self.hand, moves) {
            (Hand::Dragging(_), _) => CursorStyle::ClosedHand,
            (_, true) => CursorStyle::OpenHand,
            (_, false) => CursorStyle::Arrow,
        };
        let description = self.zoom().map(|zoom| format!("Zoom {}", percent(zoom)));
        div()
            .id("viewer")
            .role(Role::Image)
            .aria_label(name)
            .aria_description(description.unwrap_or_default())
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .cursor(hand)
            .on_scroll(cx.listener(Self::scroll))
            .on_pinch(cx.listener(Self::pinch))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::show_actual_size))
            .on_key_down(cx.listener(Self::press_key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .child(viewer_canvas(cx.entity()))
            .children(
                focus_visible(&self.focus, window)
                    .then(|| inner_outline(radius::CONTROL, ring_color(window, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext, point, px};
    use rookery_tokens::{Brand, ColorMode, neutral};

    use super::*;

    const WIDTH: u32 = 9000;
    const HEIGHT: u32 = 7000;

    fn open_viewer(cx: &mut TestAppContext) -> (Entity<ImageViewer>, &mut VisualTestContext) {
        cx.update(|cx| crate::init(cx, Brand::NEUTRAL, ColorMode::Light))
            .expect("the fonts come with the package");
        let (viewer, cx) = cx.add_window_view(|_, cx| {
            let mut viewer = ImageViewer::new(cx);
            let photo = Photo::new("sample", neutral::N300, Bounds::default(), 0.75);
            let open = || Some(DynamicImage::new_rgb8(WIDTH, HEIGHT));
            viewer.show(photo, open, cx);
            viewer
        });
        cx.simulate_resize(size(px(900.0), px(600.0)));
        cx.run_until_parked();
        rest(cx);
        (viewer, cx)
    }

    fn rest(cx: &VisualTestContext) {
        cx.executor().advance_clock(IDLE_DELAY);
        cx.run_until_parked();
    }

    fn only_base_shows(viewer: &Entity<ImageViewer>, cx: &mut VisualTestContext) -> bool {
        viewer.read_with(cx, |viewer, _| {
            viewer.base.is_some()
                && viewer.blocks.is_empty()
                && matches!(viewer.whole, Whole::Outside)
        })
    }

    #[gpui::test]
    fn with_the_full_image_on_screen_only_the_reduced_copy_stays_in_memory(
        cx: &mut TestAppContext,
    ) {
        let (viewer, cx) = open_viewer(cx);
        assert!(only_base_shows(&viewer, cx));
        viewer.update(cx, |viewer, cx| viewer.set_zoom(1.0, cx));
        cx.run_until_parked();
        assert!(!only_base_shows(&viewer, cx));
        viewer.update(cx, ImageViewer::fit);
        cx.run_until_parked();
        let departed = viewer.read_with(cx, |viewer, _| {
            viewer.blocks.is_empty() && viewer.to_release.is_empty()
        });
        assert!(departed, "the blocks leave in the same frame");
        rest(cx);
        assert!(only_base_shows(&viewer, cx));
    }

    #[gpui::test]
    fn a_growing_window_gets_a_larger_copy_instead_of_tiles(cx: &mut TestAppContext) {
        let (viewer, cx) = open_viewer(cx);
        cx.simulate_resize(size(px(1500.0), px(1000.0)));
        cx.run_until_parked();
        rest(cx);
        assert!(only_base_shows(&viewer, cx));
        let enough = viewer.read_with(cx, |viewer, _| {
            let base = viewer.base.as_ref()?;
            Some(base.is_enough_for(viewer.zoom()?))
        });
        assert_eq!(enough, Some(true));
    }

    #[gpui::test]
    fn dragging_across_the_image_does_not_pile_up_tiles_in_memory(cx: &mut TestAppContext) {
        let (viewer, cx) = open_viewer(cx);
        viewer.update(cx, |viewer, cx| viewer.set_zoom(1.0, cx));
        let mut more = 0;
        for step in 0..40 {
            let side = if step < 20 { -150.0 } else { 150.0 };
            viewer.update(cx, |viewer, cx| viewer.pan(point(px(side), px(-90.0)), cx));
            cx.run_until_parked();
            more = more.max(viewer.read_with(cx, |viewer, _| viewer.blocks.len()));
        }
        assert!((20..=60).contains(&more), "{more} blocks");
    }

    #[gpui::test]
    fn with_transparency_the_reduced_copy_only_shows_where_tiles_are_missing(
        cx: &mut TestAppContext,
    ) {
        let scene = |viewer: &Entity<ImageViewer>, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                viewer.update(cx, |viewer, cx| {
                    let area = viewer.framing?.space.area;
                    viewer.prepare_frame(area, window, cx)
                })
            })
            .expect("the image has already appeared")
        };
        let (viewer, cx) = open_viewer(cx);
        for transparent in [false, true] {
            viewer.update(cx, |viewer, cx| {
                let photo = Photo::new("sample", neutral::N300, Bounds::default(), 0.75);
                let open = move || {
                    Some(if transparent {
                        DynamicImage::new_rgba8(WIDTH, HEIGHT)
                    } else {
                        DynamicImage::new_rgb8(WIDTH, HEIGHT)
                    })
                };
                viewer.show(photo, open, cx);
            });
            cx.run_until_parked();
            viewer.update(cx, |viewer, cx| viewer.set_zoom(1.0, cx));
            let before = scene(&viewer, cx);
            assert!(before.blocks.is_empty() && !before.base_regions.is_empty());
            cx.run_until_parked();
            let after = scene(&viewer, cx);
            assert!(!after.blocks.is_empty());
            assert_eq!(after.base_regions.is_empty(), transparent);
        }
    }
}

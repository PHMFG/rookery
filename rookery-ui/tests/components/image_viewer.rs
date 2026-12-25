use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InputEvent, InteractiveElement, Modifiers,
    MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, PinchEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use image::DynamicImage;
use rookery_tokens::neutral;
use rookery_ui::{Attached, Button, ImagePoint, ImageViewer, Photo, ViewerEvent};

use crate::support::{
    EventLog, advance, build, click, click_at, place, press_key, requested_frames, tree,
};

const LEAVES_MEMORY: Duration = Duration::from_secs(3);
const MARKED_POINT: ImagePoint = ImagePoint { x: 0.3, y: 0.6 };

struct Probe<'a> {
    viewer: Entity<ImageViewer>,
    events: EventLog,
    open_count: Arc<AtomicUsize>,
    cx: &'a mut VisualTestContext,
}

impl Probe<'_> {
    fn change(&mut self, transition: impl FnOnce(&mut ImageViewer, &mut Context<ImageViewer>)) {
        self.cx.update(|_, cx| self.viewer.update(cx, transition));
        self.cx.run_until_parked();
    }

    fn zoom(&mut self) -> f32 {
        let zoom = self.cx.update(|_, cx| self.viewer.read(cx).zoom());
        zoom.expect("the image has already opened")
    }

    fn on_screen(&mut self, point: ImagePoint) -> Point<Pixels> {
        let place = self
            .cx
            .update(|_, cx| self.viewer.read(cx).on_screen(point));
        place.expect("the viewer has already been drawn")
    }

    fn on_image(&mut self, point: Point<Pixels>) -> Option<ImagePoint> {
        self.cx.update(|_, cx| self.viewer.read(cx).on_image(point))
    }

    fn area(&mut self) -> Bounds<Pixels> {
        place(self.cx, "viewer")
    }

    fn open_count(&self) -> usize {
        self.open_count.load(Ordering::Relaxed)
    }

    fn drag(&mut self, from: Point<Pixels>, step: Point<Pixels>) {
        let modifiers = Modifiers::default();
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, modifiers);
        self.cx
            .simulate_mouse_move(from + step, MouseButton::Left, modifiers);
        self.cx
            .simulate_mouse_up(from + step, MouseButton::Left, modifiers);
        self.cx.run_until_parked();
    }
}

fn start_probe(cx: &mut TestAppContext, width: u32, height: u32) -> Probe<'_> {
    start_probe_with(cx, height as f32 / width as f32, move || {
        Some(DynamicImage::new_rgb8(width, height))
    })
}

fn start_probe_with(
    cx: &mut TestAppContext,
    ratio: f32,
    open: impl Fn() -> Option<DynamicImage> + Send + Sync + 'static,
) -> Probe<'_> {
    let (events, open_count) = (EventLog::default(), Arc::new(AtomicUsize::new(0)));
    let (noted, counted) = (events.clone(), Arc::clone(&open_count));
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let clicks = noted.clone();
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx).attach(move |_| {
                let mark = Button::new("mark", "1").on_click(clicks.on_click("mark"));
                let mark = div().debug_selector(|| "mark".into()).child(mark);
                vec![Attached::new(MARKED_POINT, mark)]
            });
            let photo = Photo::new("toucan", neutral::N300, Bounds::default(), ratio);
            let open = move || {
                counted.fetch_add(1, Ordering::Relaxed);
                open()
            };
            viewer.show(photo, open, cx);
            viewer
        });
        let event_log = noted.clone();
        cx.subscribe(&viewer, move |_, event, _| match event {
            ViewerEvent::Clicked(point) => {
                event_log.annotate(format!("clicked {:.2} {:.2}", point.x, point.y));
            }
            ViewerEvent::FailedToOpen => event_log.annotate("did not open"),
        })
        .detach();
        viewer.focus_handle(cx).focus(window, cx);
        kept = Some(viewer.clone());
        Box::new(move |_, _| {
            let keys = noted.clone();
            div()
                .debug_selector(|| "viewer".into())
                .w(px(600.0))
                .h(px(400.0))
                .on_key_down(move |event, _, _| {
                    keys.annotate(format!("key {}", event.keystroke.key));
                })
                .child(viewer.clone())
        })
    });
    cx.run_until_parked();
    Probe {
        viewer: kept.expect("the viewer was built"),
        events,
        open_count,
        cx,
    }
}

fn near(one: Point<Pixels>, other: Point<Pixels>) -> bool {
    let offset = one - other;
    offset.x.abs() <= px(1.0) && offset.y.abs() <= px(1.0)
}

#[gpui::test]
fn opens_full_and_reaches_actual_size(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    let area = probe.area();
    let [corner, other] = [(0.0, 0.0), (1.0, 1.0)].map(|(x, y)| ImagePoint { x, y });
    assert!(near(probe.on_screen(corner), area.origin));
    assert!(near(probe.on_screen(other), area.bottom_right()));
    press_key(probe.cx, "0");
    assert_eq!(probe.zoom(), 1.0);
    let scale = probe.cx.update(|window, _| window.scale_factor());
    let width = probe.on_screen(other).x - probe.on_screen(corner).x;
    assert!((f32::from(width) * scale - 3000.0).abs() < 0.1);
}

#[gpui::test]
fn what_is_attached_to_a_point_stays_on_it_at_any_zoom(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    let area = probe.area();
    let mut zooms = Vec::new();
    let mouse = probe.on_screen(MARKED_POINT) + point(px(20.0), px(-15.0));
    for delta in [0.0, 0.3, 0.8, 1.5, -0.4] {
        probe.cx.simulate_event(PinchEvent {
            position: mouse,
            delta,
            ..PinchEvent::default()
        });
        probe.cx.run_until_parked();
        let (spot, mark) = (
            probe.on_screen(MARKED_POINT),
            place(probe.cx, "mark").center(),
        );
        assert!(area.contains(&spot) && near(spot, mark), "{spot:?}");
        zooms.push(probe.zoom());
    }
    zooms.dedup();
    assert_eq!(zooms.len(), 5, "{zooms:?}");
    let before = probe.on_screen(MARKED_POINT);
    let step = point(px(-30.0), px(10.0));
    probe.drag(area.center(), step);
    assert!(near(probe.on_screen(MARKED_POINT), before + step));
    assert!(near(place(probe.cx, "mark").center(), before + step));
}

#[gpui::test]
fn zooming_keeps_the_point_under_the_mouse_still(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    let mouse = probe.area().origin + point(px(200.0), px(150.0));
    let checked = probe.on_image(mouse).expect("the mouse is on the image");
    probe.cx.simulate_event(PinchEvent {
        position: mouse,
        delta: 0.7,
        ..PinchEvent::default()
    });
    assert!(near(probe.on_screen(checked), mouse));
    let before = probe.zoom();
    probe.cx.simulate_event(ScrollEvent {
        position: mouse,
        delta: ScrollDelta::Pixels(point(px(0.0), px(60.0))),
        modifiers: Modifiers::command(),
        ..ScrollEvent::default()
    });
    assert!(probe.zoom() > before);
    assert!(near(probe.on_screen(checked), mouse));
    let spot = probe.on_screen(checked);
    probe.cx.simulate_event(ScrollEvent {
        position: mouse,
        delta: ScrollDelta::Pixels(point(px(-12.0), px(-20.0))),
        ..ScrollEvent::default()
    });
    assert!(near(
        probe.on_screen(checked),
        spot + point(px(-12.0), px(-20.0))
    ));
}

#[gpui::test]
fn a_click_reports_the_point_a_drag_is_not_a_click_and_a_double_click_toggles(
    cx: &mut TestAppContext,
) {
    let mut probe = start_probe(cx, 3000, 2000);
    let spot = probe.area().origin + point(px(150.0), px(100.0));
    click_at(probe.cx, spot, 1);
    assert_eq!(probe.events.events(), ["clicked 0.25 0.25"]);
    click_at(probe.cx, spot, 2);
    assert_eq!(probe.zoom(), 1.0);
    let quarter = ImagePoint { x: 0.25, y: 0.25 };
    assert!(near(probe.on_screen(quarter), spot));
    let before = probe.events.events();
    probe.drag(spot, point(px(40.0), px(5.0)));
    assert_eq!(probe.events.events(), before);
    click_at(probe.cx, spot, 2);
    assert!(probe.zoom() < 1.0);
}

#[gpui::test]
fn clicking_something_pinned_neither_clicks_nor_drags_the_image(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    press_key(probe.cx, "=");
    click(probe.cx, "mark");
    assert_eq!(probe.events.events(), ["mark"]);
    let (before, mark) = (
        probe.on_screen(MARKED_POINT),
        place(probe.cx, "mark").center(),
    );
    probe.drag(mark, point(px(50.0), px(0.0)));
    assert_eq!(probe.on_screen(MARKED_POINT), before);
}

#[gpui::test]
fn everything_works_from_the_keyboard_and_arrows_are_left_to_the_app_when_the_image_is_whole(
    cx: &mut TestAppContext,
) {
    let mut probe = start_probe(cx, 3000, 2000);
    let whole = probe.zoom();
    press_key(probe.cx, "right");
    assert_eq!(probe.events.events(), ["key right"]);
    press_key(probe.cx, "cmd-=");
    assert!(probe.zoom() > whole);
    let before = probe.on_screen(MARKED_POINT);
    press_key(probe.cx, "right down");
    let moved = probe.on_screen(MARKED_POINT) - before;
    assert!(moved.x < px(0.0) && moved.y < px(0.0));
    assert_eq!(probe.events.events().len(), 1);
    press_key(probe.cx, "cmd-0 -");
    assert!(probe.zoom() < 1.0);
    press_key(probe.cx, "cmd-9");
    assert_eq!(probe.zoom(), whole);
    press_key(probe.cx, "space enter");
    assert_eq!(probe.events.events()[1..], ["key space", "key enter"]);
}

#[gpui::test]
fn the_full_image_is_only_reopened_when_the_zoom_asks(cx: &mut TestAppContext) {
    let probe = start_probe(cx, 5000, 3000);
    assert_eq!(probe.open_count(), 1);
    advance(probe.cx, LEAVES_MEMORY);
    press_key(probe.cx, "0");
    assert_eq!(probe.open_count(), 2);
    press_key(probe.cx, "right right = -");
    advance(probe.cx, LEAVES_MEMORY);
    press_key(probe.cx, "right 9 0 9 0 9 0 9");
    assert_eq!(probe.open_count(), 2, "still in memory");
    advance(probe.cx, LEAVES_MEMORY);
    press_key(probe.cx, "0");
    assert_eq!(probe.open_count(), 3);
    let small = start_probe(cx, 1200, 800);
    press_key(small.cx, "0 = = 9");
    assert_eq!(
        small.open_count(),
        1,
        "the small one is already whole on screen"
    );
}

#[gpui::test]
fn image_that_fails_to_open_reports_it_and_shows_what_was_already_there(cx: &mut TestAppContext) {
    let mut probe = start_probe_with(cx, 0.5, || None);
    assert_eq!(probe.events.events(), ["did not open"]);
    assert_eq!(probe.cx.update(|_, cx| probe.viewer.read(cx).zoom()), None);
    let middle = ImagePoint { x: 0.5, y: 0.5 };
    let area = probe.area();
    assert!(near(probe.on_screen(middle), area.center()));
    press_key(probe.cx, "=");
    assert!(near(probe.on_screen(middle), area.center()));
}

#[gpui::test]
fn screen_reader_says_the_zoom_and_an_idle_screen_requests_no_frames(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    press_key(probe.cx, "0");
    let description = tree(probe.cx)
        .node("Image", "toucan")
        .description()
        .to_owned();
    assert_eq!(description, "Zoom 100%");
    assert_eq!(requested_frames(probe.cx), 0);
    probe.change(|viewer, cx| viewer.clear(cx));
    assert_eq!(probe.cx.update(|_, cx| probe.viewer.read(cx).zoom()), None);
}

#[gpui::test]
fn changing_images_shows_the_whole_one_again(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    press_key(probe.cx, "0 right");
    probe.change(|viewer, cx| {
        let photo = Photo::new("piñata", neutral::N300, Bounds::default(), 2.0);
        viewer.show(photo, || Some(DynamicImage::new_rgba8(1000, 2000)), cx);
    });
    let (area, middle) = (probe.area(), ImagePoint { x: 0.5, y: 0.5 });
    assert!(near(probe.on_screen(middle), area.center()));
    let top = probe.on_screen(ImagePoint { x: 0.5, y: 0.0 });
    assert!((top.y - area.top()).abs() <= px(1.0));
    assert!(tree(probe.cx).find("Image", "piñata").is_some());
}

#[gpui::test]
fn slider_moves_along_with_the_zoom(cx: &mut TestAppContext) {
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx);
            let photo = Photo::new("toucan", neutral::N300, Bounds::default(), 0.5);
            viewer.show(photo, || Some(DynamicImage::new_rgb8(4000, 2000)), cx);
            viewer
        });
        kept = Some(viewer.clone());
        Box::new(move |_, cx| {
            div()
                .w(px(500.0))
                .child(ImageViewer::zoom_slider(&viewer, cx))
                .child(div().h(px(300.0)).child(viewer.clone()))
        })
    });
    let viewer = kept.expect("the viewer was built");
    cx.run_until_parked();
    let value = |cx: &mut VisualTestContext| tree(cx).node("Slider", "Zoom").value().to_owned();
    let whole = value(cx);
    press_key(cx, "tab end");
    assert_eq!(value(cx), "400%");
    let zoom = cx.update(|_, cx| viewer.read(cx).zoom());
    assert!(zoom.is_some_and(|zoom| (zoom - 4.0).abs() < 1e-3));
    press_key(cx, "home");
    assert_eq!(value(cx), whole);
}

#[gpui::test]
fn pressing_and_releasing_before_the_next_frame_is_also_a_click(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3000, 2000);
    let position = probe.area().origin + point(px(150.0), px(100.0));
    probe.cx.update(|window, cx| {
        let pressed_down = MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseDownEvent::default()
        };
        let mouse_up = MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseUpEvent::default()
        };
        window.dispatch_event(pressed_down.to_platform_input(), cx);
        window.dispatch_event(mouse_up.to_platform_input(), cx);
    });
    probe.cx.run_until_parked();
    assert_eq!(probe.events.events(), ["clicked 0.25 0.25"]);
}

#[gpui::test]
fn flipping_quickly_through_images_reads_one_at_a_time_and_only_the_last(cx: &mut TestAppContext) {
    let probe = start_probe(cx, 3000, 2000);
    let read = Arc::new(Mutex::new(Vec::new()));
    for name in ["first", "second", "third", "fourth"] {
        let noted = Arc::clone(&read);
        probe.cx.update(|_, cx| {
            probe.viewer.update(cx, |viewer, cx| {
                let photo = Photo::new(name, neutral::N300, Bounds::default(), 0.5);
                let open = move || {
                    noted.lock().ok()?.push(name);
                    Some(DynamicImage::new_rgb8(4000, 2000))
                };
                viewer.show(photo, open, cx);
            });
        });
    }
    probe.cx.run_until_parked();
    assert_eq!(*read.lock().unwrap(), ["first", "fourth"]);
    assert!(tree(probe.cx).find("Image", "fourth").is_some());
    assert!(
        probe
            .cx
            .update(|_, cx| probe.viewer.read(cx).zoom())
            .is_some()
    );
}

#[gpui::test]
fn image_smaller_than_the_space_also_reaches_actual_size(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300, 200);
    let whole = probe.zoom();
    assert!(whole > 1.0);
    press_key(probe.cx, "0");
    assert_eq!(probe.zoom(), 1.0);
    press_key(probe.cx, "-");
    assert_eq!(probe.zoom(), 1.0);
    press_key(probe.cx, "9");
    assert_eq!(probe.zoom(), whole);
    let middle = probe.area().center();
    click_at(probe.cx, middle, 2);
    assert_eq!(probe.zoom(), 1.0);
    click_at(probe.cx, middle, 2);
    assert_eq!(probe.zoom(), whole);
}

#[gpui::test]
fn a_file_replaced_by_a_smaller_one_rebuilds_the_image(cx: &mut TestAppContext) {
    let times = AtomicUsize::new(0);
    let mut probe = start_probe_with(cx, 0.6, move || {
        let (width, height) = match times.fetch_add(1, Ordering::Relaxed) {
            0 => (9000, 5400),
            _ => (3000, 1800),
        };
        Some(DynamicImage::new_rgb8(width, height))
    });
    advance(probe.cx, LEAVES_MEMORY);
    press_key(probe.cx, "0");
    let [start, end] = [0.0, 1.0].map(|x| probe.on_screen(ImagePoint { x, y: 0.0 }).x);
    let scale = probe.cx.update(|window, _| window.scale_factor());
    assert!((f32::from(end - start) * scale - 3000.0).abs() < 0.1);
}

#[gpui::test]
fn a_photo_without_width_does_not_crash_the_screen(cx: &mut TestAppContext) {
    for ratio in [f32::INFINITY, f32::NAN, 0.0, -1.0] {
        let mut probe = start_probe_with(cx, ratio, || Some(DynamicImage::new_rgb8(30, 20)));
        assert!(probe.zoom() > 0.0);
    }
}

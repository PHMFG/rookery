use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, ParentElement, Styled,
    TestAppContext, VisualTestContext, div, px, size,
};
use image::DynamicImage;
use rookery_tokens::neutral;
use rookery_ui::{
    Breakpoint, Button, ImageViewer, Photo, Stage, TextField, TextSize, on_text_size, scaled,
    set_text_size, text_size,
};

use crate::support::{EventLog, build, place, press_key};

fn percent(cx: &mut VisualTestContext) -> u16 {
    cx.update(|_, cx| text_size(cx).percent())
}

fn with_button_on_stage<'a>(
    events: &EventLog,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    let told = events.clone();
    let cx = build(cx, |window, cx| {
        on_text_size(cx, move |size, _| told.annotate(size.percent().to_string())).detach();
        let field = cx.new(|cx| TextField::new("Name", cx));
        let stage = cx.new(|cx| Stage::new(field, window, cx));
        Box::new(move |_, _| {
            div()
                .child(stage.clone())
                .child(Button::new("b", "Import"))
                .child(
                    div()
                        .debug_selector(|| "measured".into())
                        .size(scaled(10.0)),
                )
        })
    });
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn the_keys_change_the_size_from_anywhere_and_the_app_is_told(cx: &mut TestAppContext) {
    let events = EventLog::default();
    let cx = with_button_on_stage(&events, cx);
    assert_eq!(place(cx, "measured").size, size(px(10.0), px(10.0)));
    press_key(cx, "cmd-= cmd-+");
    assert_eq!(percent(cx), 150);
    assert_eq!(place(cx, "measured").size, size(px(15.0), px(15.0)));
    press_key(cx, "tab cmd-= cmd-= cmd-=");
    assert_eq!(percent(cx), 200);
    press_key(cx, "tab cmd--");
    assert_eq!(percent(cx), 175);
    press_key(cx, "cmd-0 cmd-0 cmd--");
    assert_eq!(percent(cx), 100);
    assert_eq!(place(cx, "measured").size, size(px(10.0), px(10.0)));
    assert_eq!(
        events.events(),
        ["125", "150", "175", "200", "175", "100"],
        "a key that changes nothing tells nothing"
    );
}

#[gpui::test]
fn the_app_brings_back_the_size_it_kept(cx: &mut TestAppContext) {
    let events = EventLog::default();
    let cx = with_button_on_stage(&events, cx);
    cx.update(|_, cx| set_text_size(cx, TextSize::from_percent(200)));
    cx.run_until_parked();
    assert_eq!(place(cx, "measured").size, size(px(20.0), px(20.0)));
    assert_eq!(events.events(), ["200"]);
}

fn with_viewer(
    opens: bool,
    cx: &mut TestAppContext,
) -> (Entity<ImageViewer>, &mut VisualTestContext) {
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx);
            if opens {
                let photo = Photo::new("toucan", neutral::N300, Bounds::default(), 0.75);
                let image = || Some(DynamicImage::new_rgb8(4000, 3000));
                viewer.show(photo, image, cx);
            }
            viewer
        });
        viewer.focus_handle(cx).focus(window, cx);
        kept = Some(viewer.clone());
        Box::new(move |_, _| {
            div()
                .child(div().size(px(400.0)).child(viewer.clone()))
                .child(Button::new("b", "Import"))
        })
    });
    cx.run_until_parked();
    (kept.expect("the viewer was made"), cx)
}

fn zoom(viewer: &Entity<ImageViewer>, cx: &mut VisualTestContext) -> f32 {
    cx.update(|_, cx| viewer.read(cx).zoom())
        .expect("the image is open")
}

#[gpui::test]
fn with_an_image_in_focus_the_keys_act_on_it_and_elsewhere_on_the_text(cx: &mut TestAppContext) {
    let (viewer, cx) = with_viewer(true, cx);
    let whole = zoom(&viewer, cx);
    press_key(cx, "cmd-=");
    let closer = zoom(&viewer, cx);
    assert!(closer > whole);
    press_key(cx, "cmd-0");
    assert_eq!(zoom(&viewer, cx), 1.0);
    press_key(cx, "cmd--");
    let farther = zoom(&viewer, cx);
    assert!(farther < 1.0);
    assert_eq!(percent(cx), 100);

    press_key(cx, "tab cmd-=");
    assert_eq!(percent(cx), 125);
    assert_eq!(zoom(&viewer, cx), farther);
}

#[gpui::test]
fn a_viewer_with_no_image_leaves_the_keys_to_the_text(cx: &mut TestAppContext) {
    let (_, cx) = with_viewer(false, cx);
    press_key(cx, "cmd-=");
    assert_eq!(percent(cx), 125);
}

#[gpui::test]
fn a_larger_text_folds_the_window_as_a_narrower_one(cx: &mut TestAppContext) {
    let events = EventLog::default();
    let cx = with_button_on_stage(&events, cx);
    for (width, percent, expected) in [
        (1440.0, 100, Breakpoint::Wide),
        (1440.0, 125, Breakpoint::Wide),
        (1440.0, 150, Breakpoint::Medium),
        (1440.0, 200, Breakpoint::Narrow),
        (1100.0, 200, Breakpoint::Compact),
        (344.0, 200, Breakpoint::Compact),
    ] {
        cx.simulate_resize(size(px(width), px(900.0)));
        cx.update(|_, cx| set_text_size(cx, TextSize::from_percent(percent)));
        cx.run_until_parked();
        let breakpoint = cx.update(|window, _| Breakpoint::of(window));
        assert_eq!(breakpoint, expected, "{width} at {percent}%");
    }
}

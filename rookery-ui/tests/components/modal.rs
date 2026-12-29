use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, ParentElement, Pixels, Size, Styled,
    TestAppContext, VisualTestContext, div, point, px, size,
};
use rookery_ui::{Button, Modal, ModalClosed, Select, TextField};

use crate::support::{EventLog, build, click, click_at, place, press_key, tree};

const WIDTH: Pixels = px(320.0);
const HEIGHT: Pixels = px(200.0);
const MARGIN: Pixels = px(16.0);

struct Content {
    field: Entity<TextField>,
    sort: Entity<Select>,
}

impl gpui::Render for Content {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .debug_selector(|| "content".into())
            .child(self.field.clone())
            .child(self.sort.clone())
    }
}

fn with_modal(cx: &mut TestAppContext) -> (Entity<Modal>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let field = cx.new(|cx| TextField::new("Search", cx));
        let first = field.focus_handle(cx);
        let content = cx.new(|cx| Content {
            field,
            sort: cx.new(|cx| Select::new("Sort", ["Date", "Name"], cx)),
        });
        let modal = cx.new(|cx| {
            Modal::new("Choose images", WIDTH, content, cx)
                .height(HEIGHT)
                .first_focus(&first)
        });
        cx.subscribe(&modal, move |_, _: &ModalClosed, _| log.annotate("closed"))
            .detach();
        kept = Some(modal.clone());
        Box::new(move |_, _| {
            let opened = modal.clone();
            div()
                .child(
                    Button::new("choose", "Choose").on_click(move |_, window, cx| {
                        opened.update(cx, |modal, cx| modal.open(window, cx));
                    }),
                )
                .child(Button::new("other", "Other"))
                .child(modal.clone())
        })
    });
    (kept.expect("the modal was built"), events, cx)
}

fn is_open(modal: &Entity<Modal>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| modal.read(cx).is_open())
}

#[gpui::test]
fn focus_starts_on_the_first_field_and_does_not_leave_the_modal(cx: &mut TestAppContext) {
    let (_, _, cx) = with_modal(cx);
    press_key(cx, "tab enter");
    let mut names = vec![tree(cx).focused_name()];
    for key in ["tab", "tab", "shift-tab"] {
        press_key(cx, key);
        names.push(tree(cx).focused_name());
    }
    assert_eq!(names, ["Search", "Sort", "Search", "Sort"]);
    tree(cx).node("Dialog", "Choose images");
}

#[gpui::test]
fn esc_closes_it_and_focus_returns_to_the_button(cx: &mut TestAppContext) {
    let (modal, events, cx) = with_modal(cx);
    press_key(cx, "tab enter escape");
    assert!(!is_open(&modal, cx));
    assert_eq!(tree(cx).focused_name(), "Choose");
    assert_eq!(events.events(), ["closed"]);
}

#[gpui::test]
fn esc_closes_an_open_list_before_the_modal(cx: &mut TestAppContext) {
    let (modal, events, cx) = with_modal(cx);
    press_key(cx, "tab enter tab enter escape");
    assert!(is_open(&modal, cx));
    press_key(cx, "escape");
    assert!(!is_open(&modal, cx));
    assert_eq!(events.events(), ["closed"]);
}

#[gpui::test]
fn return_in_a_field_does_not_close_it(cx: &mut TestAppContext) {
    let (modal, events, cx) = with_modal(cx);
    press_key(cx, "tab enter enter");
    assert!(is_open(&modal, cx));
    assert!(events.events().is_empty());
}

#[gpui::test]
fn a_click_on_the_veil_closes_it_and_one_inside_does_not(cx: &mut TestAppContext) {
    let (modal, events, cx) = with_modal(cx);
    press_key(cx, "tab enter");
    click(cx, "content");
    assert!(is_open(&modal, cx));
    assert_eq!(tree(cx).focused_name(), "Search");
    click_at(cx, point(px(2.0), px(2.0)), 1);
    assert!(!is_open(&modal, cx));
    assert_eq!(events.events(), ["closed"]);
}

#[gpui::test]
fn closing_a_closed_modal_says_nothing(cx: &mut TestAppContext) {
    let (modal, events, cx) = with_modal(cx);
    cx.update(|window, cx| modal.update(cx, |modal, cx| modal.close(window, cx)));
    assert!(events.events().is_empty());
}

#[gpui::test]
fn it_has_the_size_the_app_asks_for_and_shrinks_with_the_window(cx: &mut TestAppContext) {
    let (_, _, cx) = with_modal(cx);
    press_key(cx, "tab enter");
    let border_and_margin = px(2.0) + MARGIN * 2.0;
    let mut content_in = |window: Size<Pixels>| {
        cx.simulate_resize(window);
        cx.run_until_parked();
        place(cx, "content")
    };
    let large = size(px(900.0), px(700.0));
    let content = content_in(large);
    let expected = size(WIDTH - border_and_margin, HEIGHT - border_and_margin);
    assert_eq!(content.size, expected);
    assert_eq!(
        content.center(),
        point(large.width / 2.0, large.height / 2.0)
    );
    let small = size(px(200.0), px(150.0));
    let available = small.map(|side| side - MARGIN * 2.0 - border_and_margin);
    assert_eq!(content_in(small).size, available);
}

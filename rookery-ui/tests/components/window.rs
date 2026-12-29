use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, ExternalPaths, FileDropEvent, InteractiveElement, IntoElement,
    Modifiers, ParentElement, Render, Styled, TestAppContext, VisualTestContext, Window, div,
    point, px, size,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{
    Button, DropArea, Host, Icon, IconButton, ItemCard, NavItem, Overlay, Plate, PropertyRow,
    Stage, WindowFrame,
};

use crate::support::{
    EventLog, advance, build, click, click_times, draw, place, press_key, remember,
    requested_frames, tree, with_motion,
};

const HEIGHT: f32 = 600.0;
const NARROW_WIDTH: f32 = 700.0;
const MARGIN: f32 = 8.0;
const PLATE_WIDTH: f32 = 184.0;
const INSET: f32 = 4.0;

fn with_window_frame(cx: &mut TestAppContext) -> (Entity<Overlay>, &mut VisualTestContext) {
    let overlay = cx.new(|_| Overlay::Nothing);
    let kept = overlay.clone();
    let cx = build(cx, move |_, _| {
        Box::new(move |_, cx| {
            let (open, collapse) = (kept.clone(), kept.clone());
            let button = Button::new("open", "Bar").on_click(move |_, _, cx| {
                let new = match open.read(cx) {
                    Overlay::Sidebar => Overlay::Nothing,
                    Overlay::Nothing | Overlay::Inspector => Overlay::Sidebar,
                };
                remember(&open, new, cx);
            });
            let frame = WindowFrame::new(Plate::new("gallery"), div())
                .in_sidebar(NavItem::new("all", Icon::Library, "All"))
                .tool(div().debug_selector(|| "open".into()).child(button))
                .inspector(PropertyRow::new("format", "Format", "PNG"))
                .overlay(*kept.read(cx))
                .on_collapse(move |_, cx| remember(&collapse, Overlay::Nothing, cx));
            div().absolute().inset_0().child(frame)
        })
    });
    (overlay, cx)
}

fn widen(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(HEIGHT)));
    cx.run_until_parked();
}

fn regions(cx: &mut VisualTestContext) -> [bool; 2] {
    let tree = tree(cx);
    [("Navigation", "Sidebar"), ("Complementary", "Inspector")]
        .map(|(role, name)| tree.find(role, name).is_some())
}

#[gpui::test]
fn window_frame_collapses_the_inspector_and_then_the_sidebar(cx: &mut TestAppContext) {
    let (_, cx) = with_window_frame(cx);
    for (width, expected) in [
        (1200.0, [true, true]),
        (900.0, [true, false]),
        (NARROW_WIDTH, [false, false]),
        (400.0, [false, false]),
    ] {
        widen(width, cx);
        assert_eq!(regions(cx), expected, "at a width of {width}");
        tree(cx).node("Main", "Content");
        tree(cx).node("Toolbar", "Tools");
    }
}

#[gpui::test]
fn the_overlay_sidebar_closes_with_esc_and_with_a_click_outside(cx: &mut TestAppContext) {
    let (overlay, cx) = with_window_frame(cx);
    widen(NARROW_WIDTH, cx);
    let is_open = |cx: &mut VisualTestContext| cx.update(|_, cx| *overlay.read(cx));
    click(cx, "open");
    assert_eq!(regions(cx), [true, false]);
    press_key(cx, "escape");
    assert_eq!(is_open(cx), Overlay::Nothing);
    let button = place(cx, "open").center();
    cx.simulate_click(button, Modifiers::default());
    assert_eq!(is_open(cx), Overlay::Sidebar);
    cx.simulate_click(
        point(px(NARROW_WIDTH - 40.0), px(HEIGHT / 2.0)),
        Modifiers::default(),
    );
    assert_eq!(is_open(cx), Overlay::Nothing);
}

#[gpui::test]
fn compact_plate_takes_the_top(cx: &mut TestAppContext) {
    let (_, cx) = with_window_frame(cx);
    widen(400.0, cx);
    tree(cx).node("Banner", "gallery");
    widen(1200.0, cx);
    tree(cx).node("Banner", "gallery");
}

fn with_corner_button(cx: &mut TestAppContext) -> (EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let button = |name: &'static str, icon| {
            let button = IconButton::new(name, icon, name)
                .on(Host::Plate)
                .on_click(events.on_click(name));
            div().debug_selector(|| name.into()).child(button)
        };
        let plate = Plate::new("gallery")
            .in_corner(button("collapse", Icon::Sidebar))
            .action(button("new", Icon::Plus));
        div()
            .absolute()
            .inset_0()
            .child(WindowFrame::new(plate, div()))
    });
    (log, cx)
}

#[gpui::test]
fn corner_button_sits_above_the_others_in_line_with_the_window_buttons(cx: &mut TestAppContext) {
    let (log, cx) = with_corner_button(cx);
    widen(1200.0, cx);
    let (corner, other) = (place(cx, "collapse"), place(cx, "new"));
    let on_plate = point(px(MARGIN + PLATE_WIDTH - INSET), px(MARGIN + INSET));
    assert_eq!(corner.top_right(), on_plate);
    assert!(corner.bottom() <= other.top());
    click(cx, "collapse");
    click(cx, "new");
    assert_eq!(log.events(), ["collapse", "new"]);
}

#[gpui::test]
fn on_a_one_row_plate_the_corner_button_is_the_last(cx: &mut TestAppContext) {
    let (log, cx) = with_corner_button(cx);
    widen(400.0, cx);
    let (corner, other) = (place(cx, "collapse"), place(cx, "new"));
    assert_eq!(corner.center().y, other.center().y);
    assert!(other.right() <= corner.left());
    click(cx, "collapse");
    assert_eq!(log.events(), ["collapse"]);
}

fn with_card(cx: &mut TestAppContext) -> (EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx = draw(cx, move |_, _| {
        let more = IconButton::new("more", Icon::Options, "More actions")
            .on_click(events.on_click("more"));
        let card = ItemCard::new("card", "toucan", "PNG", div().h(px(100.0)))
            .action(div().debug_selector(|| "more".into()).child(more))
            .on_choose(events.on_click("chose"))
            .on_open(events.on_action("opened"));
        div()
            .w(px(200.0))
            .debug_selector(|| "card".into())
            .child(card)
    });
    (log, cx)
}

#[gpui::test]
fn a_card_action_appears_with_the_mouse_and_does_not_select_the_item(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    let middle = place(cx, "card").center();
    cx.simulate_mouse_move(middle, None, Modifiers::default());
    click(cx, "more");
    assert_eq!(log.events(), ["more"]);
}

#[gpui::test]
fn a_card_selects_with_one_click_and_opens_with_two(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    click_times(cx, "card", 2);
    assert_eq!(log.events(), ["chose", "opened"]);
}

#[gpui::test]
fn a_card_selects_with_space_opens_with_enter_and_shows_actions_on_focus(cx: &mut TestAppContext) {
    let (log, cx) = with_card(cx);
    press_key(cx, "tab space enter");
    assert_eq!(log.events(), ["chose", "opened"]);
    press_key(cx, "tab");
    assert_eq!(tree(cx).focused_name(), "More actions");
    press_key(cx, "enter");
    assert_eq!(log.events(), ["chose", "opened", "more"]);
}

fn drag_file(cx: &mut VisualTestContext, mark: &'static str) {
    let position = place(cx, mark).center();
    let paths = ExternalPaths([PathBuf::from("toucan.png")].into_iter().collect());
    cx.simulate_event(FileDropEvent::Entered { position, paths });
    cx.simulate_event(FileDropEvent::Pending { position });
}

fn drop_file(cx: &mut VisualTestContext, mark: &'static str) {
    drag_file(cx, mark);
    let position = place(cx, mark).center();
    cx.simulate_event(FileDropEvent::Submit { position });
}

#[gpui::test]
fn the_area_and_the_sidebar_item_accept_files(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let events = log.clone();
    let cx =
        draw(cx, move |_, _| {
            let annotate = |on: &'static str| {
                let events = events.clone();
                move |files: &[PathBuf], _: &mut _, _: &mut _| {
                    events.annotate(format!("{on}: {}", files[0].display()));
                }
            };
            div()
                .w(px(300.0))
                .child(div().debug_selector(|| "folder".into()).child(
                    NavItem::new("folder", Icon::Folder, "Photos").on_drop(annotate("folder")),
                ))
                .child(
                    div()
                        .h(px(200.0))
                        .debug_selector(|| "area".into())
                        .child(DropArea::new("area", "Drop files").on_drop(annotate("drop area"))),
                )
        });
    drop_file(cx, "folder");
    drop_file(cx, "area");
    assert_eq!(
        log.events(),
        ["folder: toucan.png", "drop area: toucan.png"]
    );
}

#[gpui::test]
fn a_file_dropped_right_after_a_key_arrives(cx: &mut TestAppContext) {
    let log = EventLog::default();
    let (in_folder, in_area) = (log.clone(), log.clone());
    let content = cx.update(|cx| {
        rookery_ui::init(cx, Brand::NEUTRAL, ColorMode::Light)
            .expect("the fonts come with the package");
        cx.new(|_| Receivers { in_folder, in_area })
    });
    let (_, cx) = cx.add_window_view(|window, cx| Stage::new(content, window, cx));
    cx.update(|window, _| window.activate_window());
    with_motion(cx);
    for (mark, arrived) in [("folder", "folder"), ("area", "drop area")] {
        press_key(cx, "tab");
        advance(cx, Duration::from_secs(2));
        let position = place(cx, mark).center();
        let paths = ExternalPaths([PathBuf::from("toucan.png")].into_iter().collect());
        assert_eq!(requested_frames(cx), 0);
        cx.simulate_event(FileDropEvent::Entered { position, paths });
        assert!(requested_frames(cx) > 0, "the border lights up: {mark}");
        cx.simulate_event(FileDropEvent::Submit { position });
        advance(cx, Duration::from_secs(2));
        assert_eq!(log.events().last().map(String::as_str), Some(arrived));
    }
    assert_eq!(log.events().len(), 2);
}

struct Receivers {
    in_folder: EventLog,
    in_area: EventLog,
}

impl Render for Receivers {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let (in_folder, in_area) = (self.in_folder.clone(), self.in_area.clone());
        let folder = NavItem::new("folder", Icon::Folder, "Photos")
            .on_drop(move |_, _, _| in_folder.annotate("folder"));
        let area = DropArea::new("area", "Drop files")
            .on_drop(move |_, _, _| in_area.annotate("drop area"));
        div()
            .w(px(300.0))
            .child(div().debug_selector(|| "folder".into()).child(folder))
            .child(
                div()
                    .h(px(200.0))
                    .debug_selector(|| "area".into())
                    .child(area),
            )
    }
}

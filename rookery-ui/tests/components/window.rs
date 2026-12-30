use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    AppContext, Context, Entity, ExternalPaths, FileDropEvent, FocusHandle, Focusable,
    InteractiveElement, IntoElement, Modifiers, MouseButton, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
    size,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{
    Breakpoint, Button, DropArea, Host, Icon, IconButton, ItemCard, Motion, NavItem, Overlay,
    Plate, PropertyRow, Stage, State, TextField, ThemeExt, WindowFrame, set_color_mode, to_hsla,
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

struct Screen {
    root: FocusHandle,
    entry: FocusHandle,
    overlay: Overlay,
    field: Entity<TextField>,
    tools: &'static [&'static str],
    on_choose: OnChoose,
    details: bool,
}

enum OnChoose {
    Close,
    Focus(FocusHandle),
    Show(&'static [&'static str]),
}

impl Screen {
    fn toggle(&mut self, overlay: Overlay, cx: &mut Context<Self>) {
        self.overlay = if self.overlay == overlay {
            Overlay::Nothing
        } else {
            overlay
        };
        cx.notify();
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = Breakpoint::of(window);
        let button = |name: &'static str| Button::new(name, name);
        let sidebar = button("Sidebar")
            .on_click(cx.listener(|screen, _, _, cx| screen.toggle(Overlay::Sidebar, cx)));
        let details = button("Details")
            .on_click(cx.listener(|screen, _, _, cx| screen.toggle(Overlay::Inspector, cx)));
        let on_plate = breakpoint == Breakpoint::Compact || self.overlay == Overlay::Sidebar;
        let (plate, content) = (Plate::new("example"), div().child(self.field.clone()));
        let with_tools = |plate| {
            let frame = WindowFrame::new(plate, content);
            (self.tools.iter()).fold(frame, |frame, name| frame.tool(button(name)))
        };
        let frame = if on_plate {
            with_tools(plate.in_corner(sidebar))
        } else {
            with_tools(plate).tool(sidebar)
        };
        let all = NavItem::new("all", Icon::Library, "All").on_click(cx.listener(
            |screen, _, window, cx| {
                match &screen.on_choose {
                    OnChoose::Close => {}
                    OnChoose::Focus(focus) => focus.focus(window, cx),
                    OnChoose::Show(tools) => screen.tools = tools,
                }
                screen.overlay = Overlay::Nothing;
                cx.notify();
            },
        ));
        let screen = cx.weak_entity();
        let frame = frame
            .tool(details)
            .in_sidebar(all)
            .in_sidebar(
                div()
                    .id("entry")
                    .role(Role::Group)
                    .aria_label("Entry")
                    .track_focus(&self.entry),
            )
            .inspector(
                div().children((self.details).then(|| PropertyRow::new("format", "Format", "PNG"))),
            )
            .overlay(self.overlay)
            .on_collapse(move |_, cx| {
                let _screen_gone = screen.update(cx, |screen, cx| {
                    screen.overlay = Overlay::Nothing;
                    cx.notify();
                });
            });
        div().size_full().track_focus(&self.root).child(frame)
    }
}

fn with_screen(width: f32, cx: &mut TestAppContext) -> (Entity<Screen>, &mut VisualTestContext) {
    cx.update(|cx| {
        rookery_ui::init(cx, Brand::NEUTRAL, ColorMode::Light)
            .expect("the fonts come with the package");
        rookery_ui::set_motion(cx, Motion::Reduced);
    });
    let (screen, cx) = cx.add_window_view(|_, cx| Screen {
        root: cx.focus_handle(),
        entry: cx.focus_handle(),
        overlay: Overlay::Nothing,
        field: cx.new(|cx| TextField::new("Note", cx)),
        tools: &["Back"],
        on_choose: OnChoose::Close,
        details: true,
    });
    cx.update(|window, _| window.activate_window());
    cx.simulate_accessibility_activation();
    widen(width, cx);
    (screen, cx)
}

fn tab_to(name: &str, cx: &mut VisualTestContext) {
    let reached = (0..10).any(|_| {
        press_key(cx, "tab");
        tree(cx).focused_name() == name
    });
    assert!(reached, "Tab does not reach {name}");
}

fn state(screen: &Entity<Screen>, cx: &mut VisualTestContext) -> (Overlay, String) {
    let focused = tree(cx).focused_name();
    (cx.update(|_, cx| screen.read(cx).overlay), focused)
}

const NOWHERE: Overlay = Overlay::Nothing;

#[gpui::test]
fn esc_closes_the_sidebar_opened_from_the_keyboard(cx: &mut TestAppContext) {
    for (width, first_inside) in [(NARROW_WIDTH, "Sidebar"), (400.0, "All")] {
        let (screen, cx) = with_screen(width, cx);
        for close in ["escape", "escape", "enter"] {
            tab_to("Sidebar", cx);
            press_key(cx, "enter");
            let inside = first_inside.to_owned();
            assert_eq!(state(&screen, cx), (Overlay::Sidebar, inside), "{width}");
            press_key(cx, close);
            let back = "Sidebar".to_owned();
            assert_eq!(state(&screen, cx), (NOWHERE, back), "{width} {close}");
        }
    }
}

#[gpui::test]
fn an_app_that_takes_a_lost_focus_to_its_root_does_not_get_in_the_way(cx: &mut TestAppContext) {
    let (screen, cx) = with_screen(NARROW_WIDTH, cx);
    cx.update(|window, cx| {
        screen.update(cx, |_, cx| {
            cx.on_focus_lost(window, |screen, window, cx| screen.root.focus(window, cx))
                .detach();
        });
    });
    tab_to("Sidebar", cx);
    for (key, overlay) in [("enter", Overlay::Sidebar), ("escape", NOWHERE)] {
        press_key(cx, key);
        assert_eq!(state(&screen, cx), (overlay, "Sidebar".to_owned()), "{key}");
    }
}

#[gpui::test]
fn the_focus_goes_back_to_where_it_was_when_the_app_opens_the_sidebar(cx: &mut TestAppContext) {
    let (screen, cx) = with_screen(NARROW_WIDTH, cx);
    tab_to("Note", cx);
    for overlay in [Overlay::Sidebar, Overlay::Inspector] {
        cx.update(|_, cx| screen.update(cx, |screen, cx| screen.toggle(overlay, cx)));
        cx.run_until_parked();
        assert_ne!(state(&screen, cx).1, "Note", "{overlay:?}");
        press_key(cx, "escape");
        assert_eq!(state(&screen, cx), (NOWHERE, "Note".to_owned()));
    }
}

#[gpui::test]
fn esc_closes_the_inspector_even_with_nothing_to_focus_in_it(cx: &mut TestAppContext) {
    for (details, inside) in [(true, "Copy Format"), (false, "Inspector")] {
        let (screen, cx) = with_screen(NARROW_WIDTH, cx);
        cx.update(|_, cx| screen.update(cx, |screen, _| screen.details = details));
        tab_to("Details", cx);
        press_key(cx, "enter");
        let expected = (Overlay::Inspector, inside.to_owned());
        assert_eq!(state(&screen, cx), expected);
        press_key(cx, "escape");
        assert_eq!(state(&screen, cx), (NOWHERE, "Details".to_owned()));
    }
}

#[gpui::test]
fn a_focus_the_app_moves_into_the_sidebar_stays_there_and_still_goes_back(cx: &mut TestAppContext) {
    for width in [NARROW_WIDTH, 400.0] {
        let (screen, cx) = with_screen(width, cx);
        tab_to("Note", cx);
        cx.update(|window, cx| {
            screen.update(cx, |screen, cx| {
                screen.toggle(Overlay::Sidebar, cx);
                screen.entry.focus(window, cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(state(&screen, cx), (Overlay::Sidebar, "Entry".to_owned()));
        press_key(cx, "escape");
        assert_eq!(state(&screen, cx), (NOWHERE, "Note".to_owned()));
    }
}

#[gpui::test]
fn a_focus_the_app_moves_when_it_closes_the_sidebar_stays_there(cx: &mut TestAppContext) {
    let (screen, cx) = with_screen(NARROW_WIDTH, cx);
    cx.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            screen.on_choose = OnChoose::Focus(screen.field.focus_handle(cx));
        });
    });
    tab_to("Sidebar", cx);
    press_key(cx, "enter");
    tab_to("All", cx);
    press_key(cx, "enter");
    assert_eq!(state(&screen, cx), (NOWHERE, "Note".to_owned()));
}

#[gpui::test]
fn a_wider_window_keeps_the_focus_on_the_sidebar_item(cx: &mut TestAppContext) {
    for origin in ["Sidebar", "Note"] {
        let (screen, cx) = with_screen(NARROW_WIDTH, cx);
        tab_to(origin, cx);
        cx.update(|_, cx| screen.update(cx, |screen, cx| screen.toggle(Overlay::Sidebar, cx)));
        cx.run_until_parked();
        tab_to("All", cx);
        widen(900.0, cx);
        assert_eq!(state(&screen, cx).1, "All", "{origin}");
    }
}

#[gpui::test]
fn the_focus_goes_back_to_the_same_button_when_the_tools_change(cx: &mut TestAppContext) {
    let tools: [&[&str]; 3] = [&["Back", "Empty trash"], &["Empty trash", "Back"], &[]];
    for tools in tools {
        let (screen, cx) = with_screen(NARROW_WIDTH, cx);
        cx.update(|_, cx| screen.update(cx, |screen, _| screen.on_choose = OnChoose::Show(tools)));
        tab_to("Sidebar", cx);
        press_key(cx, "enter");
        tab_to("All", cx);
        press_key(cx, "enter");
        let back = "Sidebar".to_owned();
        assert_eq!(state(&screen, cx), (NOWHERE, back), "{tools:?}");
    }
}

#[gpui::test]
fn a_button_that_is_gone_does_not_give_its_focus_to_another(cx: &mut TestAppContext) {
    let (screen, cx) = with_screen(NARROW_WIDTH, cx);
    cx.update(|_, cx| {
        screen.update(cx, |screen, _| {
            screen.on_choose = OnChoose::Show(&["Other"])
        });
    });
    tab_to("Back", cx);
    cx.update(|_, cx| screen.update(cx, |screen, cx| screen.toggle(Overlay::Sidebar, cx)));
    cx.run_until_parked();
    tab_to("All", cx);
    press_key(cx, "enter");
    let nothing_focused = cx.update(|window, cx| window.focused(cx).is_none());
    assert!(nothing_focused);
    press_key(cx, "tab");
    assert_eq!(state(&screen, cx), (NOWHERE, "Other".to_owned()));
}

#[gpui::test]
fn esc_still_works_after_a_click_on_an_empty_place_of_the_sidebar(cx: &mut TestAppContext) {
    let (screen, cx) = with_screen(NARROW_WIDTH, cx);
    tab_to("Note", cx);
    cx.update(|_, cx| screen.update(cx, |screen, cx| screen.toggle(Overlay::Sidebar, cx)));
    cx.run_until_parked();
    let empty = point(px(MARGIN + 60.0), px(HEIGHT - 40.0));
    cx.simulate_mouse_down(empty, MouseButton::Right, Modifiers::default());
    cx.simulate_mouse_up(empty, MouseButton::Right, Modifiers::default());
    assert_eq!(state(&screen, cx).0, Overlay::Sidebar);
    press_key(cx, "escape");
    assert_eq!(state(&screen, cx), (NOWHERE, "Note".to_owned()));
}

#[gpui::test]
fn the_focus_of_a_sidebar_item_is_inside_it_and_stands_out(cx: &mut TestAppContext) {
    let cx = build(cx, |_, _| {
        Box::new(|_, _| {
            let item = |name: &'static str, state| {
                let item = NavItem::new(name, Icon::Library, name).state(state);
                div().debug_selector(|| name.into()).child(item)
            };
            div()
                .w(px(200.0))
                .child(item("selected", State::Active))
                .child(item("at rest", State::Normal))
        })
    });
    for mode in [ColorMode::Light, ColorMode::Dark] {
        cx.update(|_, cx| set_color_mode(cx, mode));
        for name in ["selected", "at rest"] {
            press_key(cx, "tab");
            let item = place(cx, name);
            cx.update(|window, cx| {
                let chrome = cx.theme().chrome;
                let (background, gap) = match name {
                    "selected" => (chrome.active, 2.0),
                    _ => (chrome.background, 0.0),
                };
                let area = item.dilate(px(-gap)).scale(window.scale_factor());
                let outline = window
                    .painted_quads()
                    .into_iter()
                    .find(|quad| quad.bounds == area && quad.border_widths.top.0 > 0.0);
                let color = outline.map(|quad| quad.border_color);
                let visible = [cx.theme().accent_text, chrome.text]
                    .into_iter()
                    .filter(|color| color.contrast(background) >= 3.0)
                    .any(|visible| color == Some(to_hsla(visible)));
                assert!(visible, "{name}, {mode:?}: {color:?}");
            });
        }
    }
}

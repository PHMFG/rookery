use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::{
    AppContext, Entity, InteractiveElement, Modifiers, ParentElement, Pixels, Point, ScrollDelta,
    ScrollEvent, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::duration;
use rookery_ui::{Button, Icon, MenuCommand, MenuEntry, Motion, PopupMenu, State, set_motion};

use crate::support::{
    EventLog, advance, build, click, place, press_key, requested_frames, tree, with_motion,
};

const POINT: Point<Pixels> = Point {
    x: px(300.0),
    y: px(100.0),
};
const ON_FIRST: Point<Pixels> = Point {
    x: px(320.0),
    y: px(119.0),
};

type Stripes = BTreeSet<[i32; 4]>;

struct Scene<'a> {
    menu: Entity<PopupMenu>,
    log: EventLog,
    cx: &'a mut VisualTestContext,
}

fn with_icon(name: &'static str, log: &EventLog) -> MenuCommand {
    MenuCommand::new(name)
        .icon(Icon::Folder)
        .on_choose(log.on_action(name))
}

fn scene(cx: &mut TestAppContext, entries: impl FnOnce(&EventLog) -> Vec<MenuEntry>) -> Scene<'_> {
    let log = EventLog::default();
    let items = entries(&log);
    let on_click = Rc::new(log.on_click("clicked below"));
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let menu = cx.new(|cx| PopupMenu::new("Actions", items, cx));
        kept = Some(menu.clone());
        Box::new(move |_, _| {
            let on_click = Rc::clone(&on_click);
            div()
                .size_full()
                .child(
                    div()
                        .debug_selector(|| "below".into())
                        .absolute()
                        .left(POINT.x)
                        .top(POINT.y)
                        .child(
                            Button::new("below", "Below")
                                .on_click(move |click, window, cx| on_click(click, window, cx)),
                        ),
                )
                .child(menu.clone())
        })
    });
    with_motion(cx);
    press_key(cx, "tab");
    Scene {
        menu: kept.expect("the menu was built"),
        log,
        cx,
    }
}

fn short(log: &EventLog) -> Vec<MenuEntry> {
    vec![
        with_icon("Open", log).into(),
        with_icon("Move to", log)
            .submenu([
                with_icon("Inbox", log).into(),
                MenuEntry::Divider,
                with_icon("Archive", log).into(),
            ])
            .into(),
        MenuEntry::Divider,
        with_icon("Favorite", log).checked(State::Active).into(),
    ]
}

fn long(log: &EventLog) -> Vec<MenuEntry> {
    (0..80)
        .flat_map(|_| [with_icon("Folder", log).into(), MenuEntry::Divider])
        .collect()
}

impl Scene<'_> {
    fn open(&mut self) {
        let menu = self.menu.clone();
        self.cx.update(|window, cx| {
            menu.update(cx, |menu, cx| menu.open_at(POINT, window, cx));
        });
        self.cx.run_until_parked();
    }

    fn close(&mut self) {
        let menu = self.menu.clone();
        self.cx.update(|window, cx| {
            menu.update(cx, |menu, cx| menu.close(window, cx));
        });
        self.cx.run_until_parked();
    }

    fn open_fully(&mut self) {
        self.open();
        advance(self.cx, duration::SWAP * 2);
    }

    fn is_open(&mut self) -> bool {
        let menu = self.menu.clone();
        self.cx.update(|_, cx| menu.read(cx).is_open())
    }

    fn stripes(&mut self) -> Stripes {
        self.cx.update(|window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .into_iter()
                .map(|element| {
                    let (place, size) = (element.bounds.origin, element.bounds.size);
                    [place.x, place.y, size.width, size.height]
                        .map(|to_points| (f64::from(to_points) / f64::from(scale)).round() as i32)
                })
                .filter(|[_, _, width, height]| *height == 1 && *width > 100)
                .collect()
        })
    }

    fn finish(&mut self) {
        advance(self.cx, duration::RESPONSE + duration::BEAT);
    }
}

#[gpui::test]
fn menu_closes_instantly_and_only_the_image_lingers(cx: &mut TestAppContext) {
    let mut scene = scene(cx, short);
    scene.open_fully();
    scene.cx.simulate_click(ON_FIRST, Modifiers::default());
    assert!(!scene.is_open());
    assert_eq!(scene.log.events(), ["Open"]);
    assert_eq!(tree(scene.cx).focused_name(), "Below");
    assert!(!scene.stripes().is_empty(), "the image is still leaving");
    assert!(requested_frames(scene.cx) > 0);
    scene.finish();
    assert!(scene.stripes().is_empty());
    assert_eq!(requested_frames(scene.cx), 0);
}

#[gpui::test]
fn what_is_leaving_gets_no_click_key_or_screen_reader(cx: &mut TestAppContext) {
    let mut scene = scene(cx, short);
    scene.open_fully();
    press_key(scene.cx, "down");
    scene.close();
    let leaving = tree(scene.cx);
    for (role, name) in [("Menu", "Actions"), ("MenuItem", "Open")] {
        assert!(leaving.find(role, name).is_none(), "{role} {name}");
    }
    click(scene.cx, "below");
    assert_eq!(scene.log.events(), ["clicked below"]);
    press_key(scene.cx, "enter");
    assert_eq!(scene.log.events(), ["clicked below", "clicked below"]);
    assert!(!scene.stripes().is_empty(), "the image is still leaving");
}

#[gpui::test]
fn opening_during_the_exit_shows_a_single_menu_and_it_stays(cx: &mut TestAppContext) {
    let mut scene = scene(cx, short);
    scene.open_fully();
    let whole = scene.stripes();
    scene.close();
    advance(scene.cx, duration::BEAT);
    scene.open();
    assert!(scene.is_open());
    let menus = tree(scene.cx)
        .nodes()
        .into_iter()
        .filter(|node| node.role() == "Menu")
        .count();
    assert_eq!(menus, 1);
    assert!(
        scene.stripes().is_empty(),
        "the opening starts with no lines"
    );
    advance(scene.cx, duration::SWAP * 2);
    assert!(scene.is_open());
    assert_eq!(scene.stripes(), whole);
    press_key(scene.cx, "escape");
    assert_eq!(tree(scene.cx).focused_name(), "Below");
}

#[gpui::test]
fn submenu_leaves_together_and_nothing_changes_place(cx: &mut TestAppContext) {
    let mut scene = scene(cx, short);
    scene.open_fully();
    let without_submenu = scene.stripes();
    press_key(scene.cx, "down down right");
    advance(scene.cx, duration::RESPONSE);
    let opened = scene.stripes();
    assert!(opened.len() > without_submenu.len());
    scene.close();
    let leaving = scene.stripes();
    assert!(leaving.is_subset(&opened));
    assert!(
        !leaving.is_subset(&without_submenu),
        "the submenu leaves too"
    );
    assert!(!leaving.is_disjoint(&without_submenu));
    assert!(tree(scene.cx).find("Menu", "Move to").is_none());
    scene.finish();
    assert!(scene.stripes().is_empty());
}

#[gpui::test]
fn scrolled_menu_leaves_at_the_same_offset_even_if_the_entries_change(cx: &mut TestAppContext) {
    let mut scene = scene(cx, long);
    scene.open_fully();
    let at_top = scene.stripes();
    scene.cx.simulate_event(ScrollEvent {
        position: ON_FIRST,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-100.0))),
        ..ScrollEvent::default()
    });
    let scrolled = scene.stripes();
    assert_ne!(scrolled, at_top);
    let menu = scene.menu.clone();
    scene.close();
    scene.cx.update(|_, cx| {
        menu.update(cx, |menu, cx| {
            menu.set_entries([MenuCommand::new("Another").into()], cx);
        });
    });
    scene.cx.run_until_parked();
    let leaving = scene.stripes();
    assert!(!leaving.is_empty());
    assert!(leaving.is_subset(&scrolled));
}

#[gpui::test]
fn with_reduced_motion_the_menu_vanishes_at_once(cx: &mut TestAppContext) {
    let mut scene = scene(cx, short);
    scene.open_fully();
    scene.cx.update(|_, cx| set_motion(cx, Motion::Reduced));
    scene.close();
    assert!(scene.stripes().is_empty());
    assert_eq!(requested_frames(scene.cx), 0);
    place(scene.cx, "below");
}

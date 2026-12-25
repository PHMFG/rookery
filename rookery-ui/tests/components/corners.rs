use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InputEvent, Modifiers, MouseButton,
    MouseUpEvent, ParentElement, Pixels, Point, ScrollDelta, ScrollEvent, Styled, TestAppContext,
    VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{
    Dialog, Icon, IconButton, MenuCommand, Mosaic, MosaicEvent, PopupMenu, Selection, Tile,
    TileSource, ViewMode,
};

use crate::support::{EventLog, build, click_at, click_once, press_key, requested_frames, tree};

const AFTER_SCROLL: Duration = Duration::from_secs(1);

struct BadgedTiles(usize);

impl TileSource for BadgedTiles {
    fn total(&self) -> usize {
        self.0
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: 1.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn badge(&self, index: usize) -> Option<String> {
        (index == 1).then(|| "0:12".to_owned())
    }
}

struct Probe<'a> {
    mosaic: Entity<Mosaic>,
    events: EventLog,
    notices: Rc<Cell<usize>>,
    cx: &'a mut VisualTestContext,
}

impl Probe<'_> {
    fn change(&mut self, transition: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>)) {
        self.cx.update(|_, cx| self.mosaic.update(cx, transition));
        self.cx.run_until_parked();
    }

    fn photo(&mut self, index: usize) -> Bounds<Pixels> {
        let photo = self.cx.update(|_, cx| self.mosaic.read(cx).photo(index));
        photo.expect("the item is on screen").origin()
    }

    fn hover_item(&mut self, index: usize) {
        let middle = self.photo(index).center();
        self.hover_at(middle);
    }

    fn hover_at(&mut self, point: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(point, None, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn item_with_actions(&mut self) -> Option<String> {
        tree(self.cx)
            .nodes()
            .iter()
            .find_map(|node| node.name().strip_prefix("Actions for ").map(str::to_owned))
    }

    fn selected(&mut self) -> Vec<usize> {
        self.cx
            .update(|_, cx| self.mosaic.read(cx).selection().indices().collect())
    }
}

fn start_probe(cx: &mut TestAppContext, total: usize) -> Probe<'_> {
    let (events, notices) = (EventLog::default(), Rc::<Cell<usize>>::default());
    let (clicks, event_log, counted) = (events.clone(), events.clone(), Rc::clone(&notices));
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let dialog = cx.new(|cx| Dialog::new("Delete?", "This cannot be undone.", "Delete", cx));
        let ask = dialog.clone();
        let delete = MenuCommand::new("Remove from folder").on_choose(move |window, cx| {
            ask.update(cx, |dialog, cx| dialog.open(window, cx));
        });
        let menu = cx.new(|cx| PopupMenu::new("Item actions", [delete.into()], cx));
        let options = menu.clone();
        let mosaic = cx.new(|cx| {
            Mosaic::new(Arc::new(BadgedTiles(total)), cx).with_actions(move |index, _| {
                let clicks = clicks.clone();
                vec![
                    IconButton::new("favorite", Icon::Star, "Favorite")
                        .on_click(move |_, _, _| clicks.annotate(format!("favorite {index}"))),
                    IconButton::new("more", Icon::Options, "More actions")
                        .on_click(PopupMenu::toggler(&options)),
                ]
            })
        });
        cx.subscribe(&mosaic, move |_, event, _| {
            if let MosaicEvent::Opened(index) = event {
                event_log.annotate(format!("opened {index}"));
            }
        })
        .detach();
        cx.observe(&mosaic, move |_, _| counted.set(counted.get() + 1))
            .detach();
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .w(px(600.0))
                .child(div().h(px(400.0)).child(mosaic.clone()))
                .child(menu.clone())
                .child(dialog.clone())
        })
    });
    Probe {
        mosaic: kept.expect("the mosaic was built"),
        events,
        notices,
        cx,
    }
}

fn on_star(photo: Bounds<Pixels>) -> Point<Pixels> {
    point(
        photo.right() - px(4.0 + 2.0 + 28.0 + 2.0 + 14.0),
        photo.top() + px(4.0 + 2.0 + 14.0),
    )
}

const CHANGES: [fn(&mut Probe<'_>); 2] = [
    |probe| {
        probe.cx.update(|window, cx| {
            probe.mosaic.update(cx, |mosaic, cx| {
                mosaic.set_source(Arc::new(BadgedTiles(301)), window, cx);
            });
        });
    },
    |probe| {
        probe.change(|mosaic, cx| {
            mosaic.remove(&Selection::only(0), Arc::new(BadgedTiles(299)), cx);
        });
    },
];

#[gpui::test]
fn the_actions_follow_the_mouse_and_vanish_when_it_leaves(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    assert_eq!(probe.item_with_actions(), None);
    probe.hover_item(2);
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 3"));
    probe.hover_item(4);
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 5"));
    let in_gap = probe.photo(0).origin - point(px(6.0), px(6.0));
    probe.hover_at(in_gap);
    assert_eq!(probe.item_with_actions(), None);
    probe.hover_item(4);
    probe.hover_at(point(px(2.0), px(2.0)));
    assert_eq!(probe.item_with_actions(), None);
}

#[gpui::test]
fn clicking_the_action_neither_selects_nor_opens_and_the_keyboard_stays_on_the_mosaic(
    cx: &mut TestAppContext,
) {
    let mut probe = start_probe(cx, 300);
    probe.change(|mosaic, cx| mosaic.set_selection(Selection::only(3), cx));
    probe.hover_item(2);
    let star = on_star(probe.photo(2));
    probe.hover_at(star);
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 3"));
    click_at(probe.cx, star, 2);
    assert_eq!(probe.events.events(), ["favorite 2", "favorite 2"]);
    assert_eq!(probe.selected(), [3]);
    press_key(probe.cx, "right");
    assert_eq!(probe.selected(), [4]);
}

#[gpui::test]
fn tab_reaches_the_focused_items_actions(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    press_key(probe.cx, "right right");
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 2"));
    press_key(probe.cx, "tab");
    assert_eq!(tree(probe.cx).focused_name(), "Favorite");
    press_key(probe.cx, "enter");
    assert_eq!(probe.events.events(), ["favorite 1"]);
    press_key(probe.cx, "tab");
    assert_eq!(tree(probe.cx).focused_name(), "More actions");
    press_key(probe.cx, "shift-tab shift-tab right");
    assert_eq!(probe.selected(), [2]);
}

#[gpui::test]
fn when_the_item_with_the_focused_action_leaves_focus_returns_to_the_mosaic(
    cx: &mut TestAppContext,
) {
    let mut probe = start_probe(cx, 300);
    press_key(probe.cx, "right tab");
    assert_eq!(tree(probe.cx).focused_name(), "Favorite");
    probe.change(|mosaic, cx| {
        mosaic.remove(&Selection::only(0), Arc::new(BadgedTiles(299)), cx);
    });
    press_key(probe.cx, "right");
    assert_eq!(probe.selected().len(), 1);
}

#[gpui::test]
fn scrolling_hides_the_actions_until_the_screen_settles(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    probe.hover_item(1);
    let position = probe.photo(1).center();
    probe.cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-196.0))),
        ..ScrollEvent::default()
    });
    assert_eq!(probe.item_with_actions(), None);
    probe.cx.executor().advance_clock(AFTER_SCROLL);
    probe.cx.run_until_parked();
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 5"));
}

#[gpui::test]
fn in_list_there_are_no_actions_over_the_row(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    probe.change(|mosaic, cx| mosaic.set_view(ViewMode::List, cx));
    probe.hover_item(2);
    assert_eq!(probe.item_with_actions(), None);
}

#[gpui::test]
fn screen_reader_says_the_badge_and_an_idle_screen_requests_no_frames(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 3);
    probe.hover_item(1);
    let tree = tree(probe.cx);
    assert_eq!(tree.node("ListBoxOption", "Item 2").description(), "0:12");
    assert_eq!(tree.node("ListBoxOption", "Item 1").description(), "");
    assert_eq!(requested_frames(probe.cx), 0);
}

#[gpui::test]
fn replacing_the_list_with_the_action_pressed_does_not_act_on_another_item(
    cx: &mut TestAppContext,
) {
    for replace in CHANGES {
        let mut probe = start_probe(cx, 300);
        probe.hover_item(2);
        let star = on_star(probe.photo(2));
        probe.hover_at(star);
        let no_modifiers = Modifiers::default();
        probe
            .cx
            .simulate_mouse_down(star, MouseButton::Left, no_modifiers);
        replace(&mut probe);
        probe.cx.run_until_parked();
        probe
            .cx
            .simulate_mouse_up(star, MouseButton::Left, no_modifiers);
        assert_eq!(probe.events.events(), Vec::<String>::new());
        click_at(probe.cx, star, 1);
        assert_eq!(probe.events.events(), ["favorite 2"]);
    }
}

#[gpui::test]
fn releasing_before_the_new_list_shows_does_not_act_on_the_old_ones_item(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    probe.hover_item(2);
    let position = on_star(probe.photo(2));
    probe.hover_at(position);
    probe
        .cx
        .simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
    probe.cx.update(|window, cx| {
        probe.mosaic.update(cx, |mosaic, cx| {
            mosaic.set_source(Arc::new(BadgedTiles(301)), window, cx);
        });
        let mouse_up = MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: 1,
            ..MouseUpEvent::default()
        };
        window.dispatch_event(mouse_up.to_platform_input(), cx);
    });
    assert_eq!(probe.events.events(), Vec::<String>::new());
}

#[gpui::test]
fn closing_the_action_menu_returns_the_keyboard_to_the_button(cx: &mut TestAppContext) {
    let mut probe = start_probe(cx, 300);
    press_key(probe.cx, "right right tab tab enter");
    assert_eq!(tree(probe.cx).focused_name(), "Remove from folder");
    assert_eq!(probe.item_with_actions().as_deref(), Some("Item 2"));
    press_key(probe.cx, "escape");
    assert_eq!(tree(probe.cx).focused_name(), "More actions");
    press_key(probe.cx, "enter enter");
    assert_eq!(tree(probe.cx).focused_name(), "Delete");
    press_key(probe.cx, "escape");
    assert_eq!(tree(probe.cx).focused_name(), "More actions");
    press_key(probe.cx, "shift-tab shift-tab right");
    assert_eq!(probe.selected(), [2]);
}

#[gpui::test]
fn if_the_item_leaves_with_the_menu_open_the_keyboard_returns_to_the_mosaic(
    cx: &mut TestAppContext,
) {
    let mut probe = start_probe(cx, 300);
    press_key(probe.cx, "right right tab tab enter");
    probe.change(|mosaic, cx| {
        mosaic.remove(&Selection::only(1), Arc::new(BadgedTiles(299)), cx);
    });
    press_key(probe.cx, "escape right");
    assert_eq!(probe.selected().len(), 1);
}

#[gpui::test]
fn mouse_requests_a_redraw_only_when_the_actions_move_to_another_item(cx: &mut TestAppContext) {
    for view in [ViewMode::Mosaic, ViewMode::List] {
        let mut probe = start_probe(cx, 300);
        probe.change(|mosaic, cx| mosaic.set_view(view, cx));
        probe.hover_item(2);
        let (before, middle) = (probe.notices.get(), probe.photo(2).center());
        for step in 0..10 {
            probe.hover_at(middle + point(px(step as f32), px(0.0)));
        }
        assert_eq!(probe.notices.get(), before, "{view:?}");
    }
}

#[gpui::test]
fn second_click_does_not_act_on_the_item_that_took_the_first_ones_place(cx: &mut TestAppContext) {
    for replace in CHANGES {
        let mut probe = start_probe(cx, 300);
        probe.hover_item(2);
        let photo = probe.photo(2);
        click_once(probe.cx, on_star(photo), 1);
        replace(&mut probe);
        probe.cx.run_until_parked();
        click_once(probe.cx, on_star(photo), 2);
        click_once(probe.cx, photo.center(), 2);
        assert_eq!(probe.events.events(), ["favorite 2"]);
        click_at(probe.cx, on_star(photo), 2);
        assert_eq!(probe.events.events().len(), 3);
        click_at(probe.cx, photo.center(), 2);
        assert_eq!(probe.events.events()[3], "opened 2");
    }
}

#[gpui::test]
fn a_repeated_enter_on_the_action_acts_only_once(cx: &mut TestAppContext) {
    for replace in CHANGES {
        let mut probe = start_probe(cx, 300);
        press_key(probe.cx, "right right tab enter");
        replace(&mut probe);
        press_key(probe.cx, "enter enter");
        let events = probe.events.events();
        let from_action = events.iter().filter(|event| event.starts_with("favorite"));
        assert_eq!(from_action.collect::<Vec<_>>(), ["favorite 1"]);
    }
}

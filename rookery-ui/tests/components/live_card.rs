use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    Modifiers, MouseButton, MouseExitEvent, MouseMoveEvent, ParentElement, Pixels, Point, Render,
    ScrollDelta, ScrollEvent, StatefulInteractiveElement, Styled, TestAppContext,
    VisualTestContext, WeakEntity, Window, canvas, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{
    DraggedItems, LiveCard, Mosaic, MosaicEvent, Motion, Selection, Tile, TileSource, ViewMode,
    set_motion,
};

use crate::support::{EventLog, build, click_at, place, press_key, tree, with_motion};

const REST: Duration = Duration::from_millis(250);
const A_MOMENT: Duration = Duration::from_millis(50);
const LONG_ENOUGH: Duration = Duration::from_secs(2);
const WITHOUT_CONTENT: usize = 2;

struct Squares(usize);

impl TileSource for Squares {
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ready {
    WhenTold,
    AtOnce,
    WhenDrawn,
}

struct Toy {
    log: EventLog,
    card: LiveCard,
    ready: Ready,
    focus: FocusHandle,
    draws: Rc<RefCell<Vec<bool>>>,
}

impl Render for Toy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (clicked, moved) = (self.log.clone(), self.log.clone());
        let (draws, card, ready) = (Rc::clone(&self.draws), self.card.clone(), self.ready);
        div()
            .id("toy")
            .track_focus(&self.focus)
            .size_full()
            .on_click(move |_, _, _| clicked.annotate("the content was clicked"))
            .child(
                canvas(
                    |_, _, _| {},
                    move |area, _, window, cx| {
                        draws
                            .borrow_mut()
                            .push(!window.content_mask().bounds.is_empty());
                        if ready == Ready::WhenDrawn {
                            card.ready(cx);
                        }
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, _| {
                            if phase.bubble() && area.contains(&event.position) {
                                moved.annotate("the content saw the pointer");
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}

struct Given {
    index: usize,
    card: LiveCard,
    toy: WeakEntity<Toy>,
}

#[derive(Clone)]
struct Toys {
    log: EventLog,
    ready: Ready,
    given: Rc<RefCell<Vec<Given>>>,
    draws: Rc<RefCell<Vec<bool>>>,
}

impl Toys {
    fn give(&self, index: usize, card: LiveCard, cx: &mut App) -> Option<AnyView> {
        if index == WITHOUT_CONTENT {
            self.log.annotate("nothing to give");
            return None;
        }
        self.draws.borrow_mut().clear();
        let toy = cx.new(|cx| Toy {
            log: self.log.clone(),
            card: card.clone(),
            ready: self.ready,
            focus: cx.focus_handle(),
            draws: Rc::clone(&self.draws),
        });
        if self.ready == Ready::AtOnce {
            card.ready(cx);
        }
        self.given.borrow_mut().push(Given {
            index,
            card,
            toy: toy.downgrade(),
        });
        Some(toy.into())
    }
}

struct Probe<'a> {
    mosaic: Entity<Mosaic>,
    toys: Toys,
    on_screen: Rc<Cell<bool>>,
    cx: &'a mut VisualTestContext,
}

impl Probe<'_> {
    fn center(&mut self, index: usize) -> Point<Pixels> {
        let photo = self.cx.update(|_, cx| self.mosaic.read(cx).photo(index));
        photo.expect("the item is on screen").origin().center()
    }

    fn move_to(&mut self, position: Point<Pixels>) {
        self.cx
            .simulate_mouse_move(position, None, Modifiers::default());
    }

    fn wait(&mut self, time: Duration) {
        self.cx.executor().advance_clock(time);
        self.cx.run_until_parked();
    }

    fn rest_on(&mut self, index: usize) {
        let center = self.center(index);
        self.move_to(center);
        self.wait(REST);
    }

    fn change(&mut self, change: impl FnOnce(&mut Mosaic, &mut Window, &mut Context<Mosaic>)) {
        self.cx.update(|window, cx| {
            self.mosaic
                .update(cx, |mosaic, cx| change(mosaic, window, cx))
        });
        self.cx.run_until_parked();
    }

    fn redraw(&mut self) {
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn asked(&self) -> Vec<usize> {
        let given = self.toys.given.borrow();
        given.iter().map(|given| given.index).collect()
    }

    fn alive(&mut self) -> Vec<usize> {
        self.redraw();
        let given = self.toys.given.borrow();
        given
            .iter()
            .filter(|given| given.toy.upgrade().is_some())
            .map(|given| given.index)
            .collect()
    }

    fn say_ready(&mut self) {
        let card = self
            .toys
            .given
            .borrow()
            .last()
            .map(|given| given.card.clone());
        self.cx
            .update(|_, cx| card.expect("the content was asked for").ready(cx));
        self.cx.run_until_parked();
    }

    fn shows_the_content(&self) -> bool {
        *self
            .toys
            .draws
            .borrow()
            .last()
            .expect("the content is drawn")
    }
}

fn with_toys(cx: &mut TestAppContext, ready: Ready) -> Probe<'_> {
    let toys = Toys {
        log: EventLog::default(),
        ready,
        given: Rc::default(),
        draws: Rc::default(),
    };
    let (giver, log) = (toys.clone(), toys.log.clone());
    let on_screen = Rc::new(Cell::new(true));
    let draws_it = Rc::clone(&on_screen);
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let mosaic = cx.new(|cx| {
            Mosaic::new(Arc::new(Squares(1_000)), cx)
                .with_live_cards(move |index, card, cx| giver.give(index, card, cx))
        });
        let events = log.clone();
        cx.subscribe(&mosaic, move |_, event, _| match event {
            MosaicEvent::Opened(index) => events.annotate(format!("opened {index}")),
            MosaicEvent::MenuRequested(_) => events.annotate("menu"),
            MosaicEvent::PreviewRequested(_) | MosaicEvent::SelectionChanged => {}
        })
        .detach();
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            let dropped = log.clone();
            div()
                .flex()
                .child(
                    div()
                        .debug_selector(|| "mosaic".into())
                        .w(px(600.0))
                        .h(px(400.0))
                        .children(draws_it.get().then(|| mosaic.clone())),
                )
                .child(
                    div()
                        .debug_selector(|| "folder".into())
                        .size(px(100.0))
                        .on_drop(move |items: &DraggedItems, _, _| {
                            let items: Vec<_> = items.selection().indices().collect();
                            dropped.annotate(format!("dropped {items:?}"));
                        }),
                )
        })
    });
    with_motion(cx);
    Probe {
        mosaic: kept.expect("the mosaic was built"),
        toys,
        on_screen,
        cx,
    }
}

#[gpui::test]
fn only_a_pointer_at_rest_asks_for_content(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::WhenTold);
    for index in [0, 1, 4, 3, 0, 1] {
        let center = probe.center(index);
        probe.move_to(center);
        probe.wait(A_MOMENT);
        probe.move_to(center + point(px(5.0), px(5.0)));
        probe.wait(A_MOMENT);
    }
    assert!(probe.asked().is_empty());
    probe.wait(REST);
    assert_eq!(probe.asked(), [1]);
    let elsewhere_in_the_card = probe.center(1) + point(px(20.0), px(20.0));
    probe.move_to(elsewhere_in_the_card);
    probe.wait(REST);
    assert_eq!(probe.asked(), [1]);
    probe.rest_on(4);
    assert_eq!(probe.asked(), [1, 4]);
    assert_eq!(probe.alive(), [4]);
}

#[gpui::test]
fn an_item_without_content_is_asked_only_once(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::WhenTold);
    probe.rest_on(WITHOUT_CONTENT);
    let center = probe.center(WITHOUT_CONTENT);
    probe.move_to(center + point(px(9.0), px(0.0)));
    probe.wait(REST);
    assert_eq!(probe.toys.log.events(), ["nothing to give"]);
}

#[gpui::test]
fn the_image_stays_until_the_content_is_ready(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::WhenTold);
    probe.rest_on(0);
    probe.wait(LONG_ENOUGH);
    probe.redraw();
    assert!(!probe.shows_the_content());
    probe.say_ready();
    assert!(probe.shows_the_content());
}

#[gpui::test]
fn content_can_be_ready_before_it_is_drawn(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(0);
    assert!(probe.shows_the_content());
}

#[gpui::test]
fn content_can_be_ready_while_it_is_drawn(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::WhenDrawn);
    probe.rest_on(0);
    crate::support::requested_frames(probe.cx);
    assert!(probe.shows_the_content());
}

#[gpui::test]
fn the_content_goes_away_with_the_pointer(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    let mosaic = place(probe.cx, "mosaic");
    let gap = mosaic.origin + point(px(4.0), px(4.0));
    let outside = place(probe.cx, "folder").center();
    for away in [gap, outside] {
        probe.rest_on(0);
        assert_eq!(probe.alive(), [0]);
        probe.move_to(away);
        assert!(probe.alive().is_empty(), "{away:?}");
    }
    probe.rest_on(0);
    assert_eq!(probe.alive(), [0]);
    let position = probe.center(0);
    probe.cx.simulate_event(MouseExitEvent {
        position,
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    assert!(probe.alive().is_empty(), "the pointer left the window");
}

#[gpui::test]
fn the_content_goes_away_when_the_card_does(cx: &mut TestAppContext) {
    type Change = fn(&mut Mosaic, &mut Window, &mut Context<Mosaic>);
    let changes: [(&str, Change); 8] = [
        ("scroll", |mosaic, _, cx| mosaic.scroll_to(30.0, cx)),
        ("reveal", |mosaic, _, cx| mosaic.reveal(500, cx)),
        ("another list", |mosaic, window, cx| {
            mosaic.set_source(Arc::new(Squares(900)), window, cx);
        }),
        ("another order", |mosaic, _, cx| {
            mosaic.rearrange(Arc::new(Squares(900)), Some, cx);
        }),
        ("removed", |mosaic, _, cx| {
            mosaic.remove(&Selection::only(0), Arc::new(Squares(899)), cx);
        }),
        ("another width", |mosaic, _, cx| {
            mosaic.set_column_width(260.0, cx)
        }),
        ("another view", |mosaic, _, cx| {
            mosaic.set_view(ViewMode::List, cx)
        }),
        ("waiting", |mosaic, _, cx| {
            mosaic.show_waiting("Searching", cx)
        }),
    ];
    let mut probe = with_toys(cx, Ready::AtOnce);
    for (name, change) in changes {
        let away = place(probe.cx, "folder").center();
        probe.move_to(away);
        probe.rest_on(0);
        assert_eq!(probe.alive(), [0], "before {name}");
        probe.change(change);
        assert!(probe.alive().is_empty(), "{name}");
        probe.change(|mosaic, _, cx| {
            mosaic.set_view(ViewMode::Mosaic, cx);
            mosaic.scroll_to(0.0, cx);
        });
        probe.wait(LONG_ENOUGH);
        probe.redraw();
    }
}

#[gpui::test]
fn placeholders_do_not_come_alive(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    let under_a_placeholder = probe.center(0);
    probe.change(|mosaic, _, cx| mosaic.show_waiting("Searching", cx));
    probe.move_to(under_a_placeholder);
    probe.wait(REST);
    assert!(probe.asked().is_empty());
}

#[gpui::test]
fn a_mosaic_that_comes_back_under_no_pointer_shows_the_image(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    let away = place(probe.cx, "folder").center();
    probe.rest_on(0);
    probe.on_screen.set(false);
    probe.redraw();
    probe.move_to(away);
    probe.on_screen.set(true);
    assert!(probe.alive().is_empty());
}

#[gpui::test]
fn a_list_that_changes_off_the_screen_does_not_ask_for_an_old_position(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    let center = probe.center(5);
    probe.move_to(center);
    probe.wait(A_MOMENT);
    probe.on_screen.set(false);
    probe.redraw();
    probe.change(|mosaic, window, cx| mosaic.set_source(Arc::new(Squares(2)), window, cx));
    probe.wait(LONG_ENOUGH);
    assert!(probe.asked().is_empty());
}

#[gpui::test]
fn a_list_that_changes_off_the_screen_drops_the_content(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(5);
    probe.on_screen.set(false);
    probe.redraw();
    assert_eq!(probe.alive(), [5]);
    probe.change(|mosaic, window, cx| mosaic.set_source(Arc::new(Squares(2)), window, cx));
    assert!(probe.alive().is_empty());
}

#[gpui::test]
fn scrolling_with_the_wheel_brings_the_image_back(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(0);
    assert_eq!(probe.alive(), [0]);
    let position = probe.center(0);
    probe.cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-6.0))),
        ..ScrollEvent::default()
    });
    assert!(probe.alive().is_empty());
    probe.wait(LONG_ENOUGH);
    assert_eq!(probe.asked(), [0], "the pointer has to move again");
}

#[gpui::test]
fn clicks_and_the_menu_belong_to_the_item(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(1);
    let center = probe.center(1);
    probe
        .cx
        .simulate_mouse_down(center, MouseButton::Left, Modifiers::default());
    let trembling = center + point(px(1.0), px(0.0));
    probe
        .cx
        .simulate_mouse_move(trembling, MouseButton::Left, Modifiers::default());
    probe
        .cx
        .simulate_mouse_up(trembling, MouseButton::Left, Modifiers::default());
    let selected = |probe: &mut Probe| {
        let mosaic = probe.mosaic.clone();
        probe
            .cx
            .update(|_, cx| mosaic.read(cx).selection().indices().collect::<Vec<_>>())
    };
    assert_eq!(selected(&mut probe), [1]);
    assert_eq!(probe.alive(), [1], "a click leaves the content there");
    assert_eq!(tree(probe.cx).focused_name(), "Item 2");
    probe
        .cx
        .simulate_mouse_down(center, MouseButton::Right, Modifiers::default());
    click_at(probe.cx, center, 2);
    let events = probe.toys.log.events();
    let of_the_item: Vec<_> = events
        .iter()
        .filter(|event| !event.contains("pointer"))
        .collect();
    assert_eq!(of_the_item, ["menu", "opened 1"]);
    assert!(probe.alive().is_empty(), "the item was opened");
}

#[gpui::test]
fn dragging_takes_the_item_and_brings_the_image_back(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(1);
    let start = probe.center(1);
    let end = place(probe.cx, "folder").center();
    probe
        .cx
        .simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    let on_the_way = start + point(px(9.0), px(0.0));
    probe
        .cx
        .simulate_mouse_move(on_the_way, MouseButton::Left, Modifiers::default());
    assert!(probe.alive().is_empty());
    probe
        .cx
        .simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    probe
        .cx
        .simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    let events = probe.toys.log.events();
    assert_eq!(events.last().map(String::as_str), Some("dropped [1]"));
    probe.wait(LONG_ENOUGH);
    assert_eq!(probe.asked(), [1]);
}

#[gpui::test]
fn the_content_follows_the_pointer_by_the_window(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(0);
    assert!(probe.toys.log.events().is_empty());
    let nearby = probe.center(0) + point(px(12.0), px(0.0));
    probe.move_to(nearby);
    assert_eq!(probe.toys.log.events(), ["the content saw the pointer"]);
}

#[gpui::test]
fn the_keyboard_stays_as_it_is(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.rest_on(1);
    press_key(probe.cx, "tab right right");
    assert_eq!(tree(probe.cx).focused_name(), "Item 2");
    assert!(probe.alive().is_empty(), "the keyboard took over");
}

#[gpui::test]
fn reduced_motion_asks_for_nothing(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    probe.cx.update(|_, cx| set_motion(cx, Motion::Reduced));
    probe.rest_on(0);
    probe.wait(LONG_ENOUGH);
    assert!(probe.asked().is_empty());
}

#[gpui::test]
fn the_grid_comes_alive_and_the_list_keeps_the_image(cx: &mut TestAppContext) {
    let mut probe = with_toys(cx, Ready::AtOnce);
    for (view, asked) in [(ViewMode::List, vec![]), (ViewMode::Grid, vec![1])] {
        probe.change(|mosaic, _, cx| mosaic.set_view(view, cx));
        probe.wait(LONG_ENOUGH);
        probe.redraw();
        probe.rest_on(1);
        assert_eq!(probe.asked(), asked, "{view:?}");
    }
}

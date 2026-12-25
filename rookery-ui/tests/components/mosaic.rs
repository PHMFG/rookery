use std::sync::Arc;

use gpui::{
    AppContext, Entity, Focusable, InteractiveElement, Modifiers, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{DraggedItems, Mosaic, MosaicEvent, Selection, Tile, TileSource};

use crate::support::{EventLog, build, place, press_key, tree};

const TOTAL: usize = 100_000;
const STEP: f32 = 196.0;
const CMD: Modifiers = Modifiers {
    platform: true,
    ..NO_MODIFIERS
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NO_MODIFIERS
};
const NO_MODIFIERS: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

struct Squares;

impl TileSource for Squares {
    fn total(&self) -> usize {
        TOTAL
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

    fn name(&self, index: usize) -> String {
        format!("photo {index}")
    }
}

fn with_mosaic(cx: &mut TestAppContext) -> (Entity<Mosaic>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let (events, floating) = (log.clone(), log.clone());
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(Squares), cx));
        cx.subscribe(&mosaic, move |_, event, _| match event {
            MosaicEvent::SelectionChanged => {}
            MosaicEvent::Opened(index) => log.annotate(format!("opened {index}")),
            MosaicEvent::PreviewRequested(index) => log.annotate(format!("preview {index}")),
            MosaicEvent::MenuRequested(_) => log.annotate("menu"),
        })
        .detach();
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            let floating = floating.clone();
            div()
                .flex()
                .child(
                    div()
                        .debug_selector(|| "mosaic".into())
                        .w(px(600.0))
                        .h(px(400.0))
                        .child(mosaic.clone()),
                )
                .child(
                    div()
                        .debug_selector(|| "folder".into())
                        .size(px(100.0))
                        .on_drop(move |items: &DraggedItems, _, _| {
                            floating.annotate(format!("dropped {}", items.0.len()));
                        }),
                )
        })
    });
    (kept.expect("the mosaic was built"), events, cx)
}

fn item(cx: &mut VisualTestContext, column: u8, row: u8) -> Point<Pixels> {
    let middle = |position: u8| px(12.0 + 92.0 + STEP * f32::from(position));
    place(cx, "mosaic").origin + point(middle(column), middle(row))
}

fn click_on(cx: &mut VisualTestContext, column: u8, row: u8, keys: Modifiers) {
    let point = item(cx, column, row);
    cx.simulate_click(point, keys);
}

fn selected(mosaic: &Entity<Mosaic>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| mosaic.read(cx).selection().indices().take(20).collect())
}

#[gpui::test]
fn click_selects_cmd_adds_and_removes_and_shift_extends(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    click_on(cx, 1, 0, NO_MODIFIERS);
    assert_eq!(selected(&mosaic, cx), [1]);
    click_on(cx, 0, 1, CMD);
    assert_eq!(selected(&mosaic, cx), [1, 3]);
    click_on(cx, 2, 1, SHIFT);
    assert_eq!(selected(&mosaic, cx), [1, 3, 4, 5]);
    click_on(cx, 1, 1, CMD);
    assert_eq!(selected(&mosaic, cx), [1, 3, 5]);
    click_on(cx, 2, 0, NO_MODIFIERS);
    assert_eq!(selected(&mosaic, cx), [2]);
}

#[gpui::test]
fn clicking_the_gap_clears_the_selection(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    click_on(cx, 0, 0, NO_MODIFIERS);
    let gap = place(cx, "mosaic").origin + point(px(4.0), px(4.0));
    cx.simulate_click(gap, CMD);
    assert_eq!(selected(&mosaic, cx), [0]);
    cx.simulate_click(gap, NO_MODIFIERS);
    assert!(selected(&mosaic, cx).is_empty());
}

#[gpui::test]
fn arrows_move_and_shift_extends_without_the_mouse(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    press_key(cx, "down");
    assert_eq!(selected(&mosaic, cx), [0]);
    press_key(cx, "right down");
    assert_eq!(selected(&mosaic, cx), [4]);
    press_key(cx, "shift-right shift-down");
    assert_eq!(selected(&mosaic, cx), [4, 5, 6, 7, 8]);
    press_key(cx, "left up up up");
    assert_eq!(selected(&mosaic, cx), [1]);
}

#[gpui::test]
fn the_screen_follows_the_focused_item(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    let scroll = |cx: &mut VisualTestContext| cx.update(|_, cx| mosaic.read(cx).scroll_offset());
    press_key(cx, "home down down down");
    assert_eq!(scroll(cx), 396.0);
    press_key(cx, "up");
    assert_eq!(scroll(cx), 392.0);
    press_key(cx, "end");
    let max_scroll = cx.update(|_, cx| mosaic.read(cx).max_scroll());
    assert_eq!(scroll(cx), max_scroll);
    assert_eq!(selected(&mosaic, cx), [TOTAL - 1]);
    press_key(cx, "home");
    assert_eq!(scroll(cx), 0.0);
}

#[gpui::test]
fn enter_and_double_click_open_and_space_asks_for_the_preview(cx: &mut TestAppContext) {
    let (_, events, cx) = with_mosaic(cx);
    press_key(cx, "right right enter space");
    assert_eq!(events.events(), ["opened 1", "preview 1"]);
    let position = item(cx, 2, 1);
    cx.simulate_click(position, NO_MODIFIERS);
    cx.simulate_event(MouseDownEvent {
        position,
        modifiers: NO_MODIFIERS,
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    assert_eq!(events.events(), ["opened 1", "preview 1", "opened 5"]);
}

#[gpui::test]
fn cmd_a_selects_all_and_esc_clears(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    press_key(cx, "cmd-a");
    let (count, bands) = cx.update(|_, cx| {
        let selection = mosaic.read(cx).selection();
        (selection.len(), selection.ranges().len())
    });
    assert_eq!((count, bands), (TOTAL, 1));
    press_key(cx, "escape");
    assert!(cx.update(|_, cx| mosaic.read(cx).selection().is_empty()));
}

#[gpui::test]
fn dragging_a_selected_item_takes_all_and_keeps_the_selection(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    click_on(cx, 0, 0, NO_MODIFIERS);
    click_on(cx, 2, 0, SHIFT);
    let (start, end) = (item(cx, 1, 0), place(cx, "folder").center());
    cx.simulate_mouse_down(start, MouseButton::Left, NO_MODIFIERS);
    cx.simulate_mouse_move(
        start + point(px(9.0), px(0.0)),
        MouseButton::Left,
        NO_MODIFIERS,
    );
    cx.simulate_mouse_move(end, MouseButton::Left, NO_MODIFIERS);
    cx.simulate_mouse_up(end, MouseButton::Left, NO_MODIFIERS);
    assert_eq!(events.events(), ["dropped 3"]);
    assert_eq!(selected(&mosaic, cx), [0, 1, 2]);
}

#[gpui::test]
fn dragging_an_unselected_item_takes_only_it(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    click_on(cx, 0, 0, NO_MODIFIERS);
    let (start, end) = (item(cx, 1, 1), place(cx, "folder").center());
    cx.simulate_mouse_down(start, MouseButton::Left, NO_MODIFIERS);
    cx.simulate_mouse_move(
        start + point(px(9.0), px(0.0)),
        MouseButton::Left,
        NO_MODIFIERS,
    );
    cx.simulate_mouse_move(end, MouseButton::Left, NO_MODIFIERS);
    cx.simulate_mouse_up(end, MouseButton::Left, NO_MODIFIERS);
    assert_eq!(events.events(), ["dropped 1"]);
    assert_eq!(selected(&mosaic, cx), [4]);
}

#[gpui::test]
fn right_click_selects_the_item_and_asks_for_the_menu(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    let point = item(cx, 1, 0);
    cx.simulate_mouse_down(point, MouseButton::Right, NO_MODIFIERS);
    assert_eq!(events.events(), ["menu"]);
    assert_eq!(selected(&mosaic, cx), [1]);
}

#[gpui::test]
fn screen_reader_gets_only_the_items_in_view(cx: &mut TestAppContext) {
    let (_, _, cx) = with_mosaic(cx);
    press_key(cx, "right right");
    let tree = tree(cx);
    tree.node("ListBox", "Items");
    let items = tree
        .nodes()
        .iter()
        .filter(|node| node.role() == "ListBoxOption")
        .count();
    assert_eq!(items, 6);
    assert_eq!(tree.focused_name(), "photo 1");
    assert!(tree.node("ListBoxOption", "photo 1").selected());
    assert!(!tree.node("ListBoxOption", "photo 0").selected());
    assert!(tree.node("ListBoxOption", "photo 0").accepts("Click"));
}

#[gpui::test]
fn replacing_the_selection_from_outside_moves_focus_to_the_first(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    cx.update(|_, cx| {
        mosaic.update(cx, |mosaic, cx| {
            mosaic.set_selection(Selection::from_range(3..5), cx);
        });
    });
    press_key(cx, "enter");
    assert_eq!(events.events(), ["opened 3"]);
}

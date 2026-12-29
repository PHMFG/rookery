use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext,
    Window, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{
    DraggedItems, Icon, Mosaic, MosaicEvent, NavItem, Selection, Tile, TileSource, ViewMode,
};

use crate::support::{EventLog, build, hold_key, place, press_key, tree};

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

    fn name(&self, index: usize) -> String {
        format!("photo {index}")
    }
}

fn with_mosaic(cx: &mut TestAppContext) -> (Entity<Mosaic>, EventLog, &mut VisualTestContext) {
    let log = EventLog::default();
    let (events, floating, received) = (log.clone(), log.clone(), log.clone());
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(Squares(TOTAL)), cx));
        cx.subscribe(&mosaic, move |_, event, _| match event {
            MosaicEvent::SelectionChanged => {}
            MosaicEvent::Opened(index) => log.annotate(format!("opened {index}")),
            MosaicEvent::PreviewRequested(index) => log.annotate(format!("preview {index}")),
            MosaicEvent::MenuRequested(point) => log.annotate(format!("menu {point:?}")),
        })
        .detach();
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            let (floating, received) = (floating.clone(), received.clone());
            let changed = mosaic.clone();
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
                        .on_drop(move |items: &DraggedItems, _, cx| {
                            let total = changed.update(cx, |_, _| items.selection().len());
                            floating.annotate(format!("dropped {total}"));
                        }),
                )
                .child(
                    div()
                        .w(px(120.0))
                        .child(div().debug_selector(|| "trash".into()).child(
                            NavItem::new("trash", Icon::Trash, "Trash").on_receive(
                                move |items, _, _| {
                                    let items: Vec<_> = items.selection().indices().collect();
                                    received.annotate(format!("received {items:?}"));
                                },
                            ),
                        )),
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
    assert_eq!(events.events(), [format!("menu {point:?}")]);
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

#[gpui::test]
fn a_held_enter_or_space_acts_only_once(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    press_key(cx, "right");
    hold_key(cx, "enter", 5);
    assert_eq!(events.events(), ["opened 0"]);
    hold_key(cx, "space", 5);
    assert_eq!(events.events(), ["opened 0", "preview 0"]);
    hold_key(cx, "right", 2);
    assert_eq!(selected(&mosaic, cx), [2]);
}

type Change = fn(&mut Mosaic, &mut Window, &mut Context<Mosaic>);

const WITHOUT_SELECTION: [(&str, Change); 5] = [
    ("at first", |_, _, _| {}),
    ("set_source", |mosaic, window, cx| {
        mosaic.set_source(Arc::new(Squares(TOTAL)), window, cx);
    }),
    ("remove", |mosaic, _, cx| {
        mosaic.remove(&Selection::only(0), Arc::new(Squares(TOTAL - 1)), cx);
    }),
    ("rearrange", |mosaic, _, cx| {
        mosaic.rearrange(Arc::new(Squares(TOTAL)), Some, cx);
    }),
    ("cleared", |mosaic, _, cx| {
        mosaic.set_selection(Selection::none(), cx);
    }),
];

#[gpui::test]
fn without_a_selected_item_enter_and_space_do_nothing(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    for (name, change) in WITHOUT_SELECTION {
        cx.update(|window, cx| mosaic.update(cx, |mosaic, cx| change(mosaic, window, cx)));
        cx.run_until_parked();
        press_key(cx, "enter space");
        assert_eq!(events.events(), Vec::<String>::new(), "{name}");
        assert_eq!(tree(cx).focused_name(), "Items", "{name}");
        press_key(cx, "right");
        assert_eq!(selected(&mosaic, cx), [0], "{name}");
        assert_eq!(tree(cx).focused_name(), "photo 0", "{name}");
    }
}

#[gpui::test]
fn an_item_taken_out_of_the_selection_does_not_open(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    click_on(cx, 0, 0, NO_MODIFIERS);
    click_on(cx, 1, 0, CMD);
    click_on(cx, 1, 0, CMD);
    assert_eq!(selected(&mosaic, cx), [0]);
    press_key(cx, "enter space");
    assert_eq!(events.events(), ["opened 0", "preview 0"]);
    assert_eq!(tree(cx).focused_name(), "photo 0");
    press_key(cx, "right");
    assert_eq!(selected(&mosaic, cx), [1]);
}

fn has_an_outline(cx: &mut VisualTestContext) -> bool {
    let mosaic = place(cx, "mosaic");
    cx.update(|window, _| {
        let area = mosaic.scale(window.scale_factor());
        let quads = window.painted_quads();
        quads
            .iter()
            .any(|quad| quad.bounds == area && quad.border_widths.top.0 > 0.0)
    })
}

#[gpui::test]
fn the_keyboard_outlines_the_mosaic_only_without_a_selected_item(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    press_key(cx, "right");
    assert!(!has_an_outline(cx), "with an item selected");
    press_key(cx, "escape");
    assert!(selected(&mosaic, cx).is_empty());
    assert!(has_an_outline(cx), "with nothing selected");
    click_on(cx, 0, 0, NO_MODIFIERS);
    click_on(cx, 0, 0, CMD);
    assert!(selected(&mosaic, cx).is_empty());
    assert!(!has_an_outline(cx), "with the mouse");
}

#[gpui::test]
fn an_item_without_an_image_does_not_count_as_waiting_for_one(cx: &mut TestAppContext) {
    let (mosaic, _, cx) = with_mosaic(cx);
    let count = cx.update(|_, cx| mosaic.read(cx).count());
    assert!(count.visible > 0);
    assert_eq!(count.visible_ready, count.visible);
}

fn drag_and_change(
    cx: &mut VisualTestContext,
    mosaic: &Entity<Mosaic>,
    to: &'static str,
    change: impl FnOnce(&mut Mosaic, &mut Window, &mut Context<Mosaic>),
) {
    let (start, end) = (item(cx, 1, 0), place(cx, to).center());
    cx.simulate_mouse_down(start, MouseButton::Left, NO_MODIFIERS);
    let away = start + point(px(9.0), px(0.0));
    cx.simulate_mouse_move(away, MouseButton::Left, NO_MODIFIERS);
    cx.update(|window, cx| mosaic.update(cx, |mosaic, cx| change(mosaic, window, cx)));
    cx.run_until_parked();
    cx.simulate_mouse_move(end, MouseButton::Left, NO_MODIFIERS);
    cx.simulate_mouse_up(end, MouseButton::Left, NO_MODIFIERS);
}

#[gpui::test]
fn a_list_changed_during_the_drag_delivers_the_same_items(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    drag_and_change(cx, &mosaic, "trash", |mosaic, window, cx| {
        mosaic.set_source(Arc::new(Squares(TOTAL + 1)), window, cx);
        mosaic.set_selection(Selection::only(2), cx);
    });
    assert_eq!(events.events(), ["received [2]"]);
}

#[gpui::test]
fn a_list_changed_without_a_new_selection_delivers_nothing(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    for to in ["trash", "folder"] {
        drag_and_change(cx, &mosaic, to, |mosaic, window, cx| {
            mosaic.set_source(Arc::new(Squares(TOTAL + 1)), window, cx);
        });
    }
    assert_eq!(events.events(), ["dropped 0"]);
}

#[gpui::test]
fn a_list_changed_before_the_drag_leaves_the_window_gives_the_right_files(cx: &mut TestAppContext) {
    let asked = EventLog::default();
    let log = asked.clone();
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let mosaic = cx.new(|cx| {
            Mosaic::new(Arc::new(Squares(TOTAL)), cx).drag_files(move |selection, _| {
                let items: Vec<_> = selection.indices().collect();
                log.annotate(format!("files of {items:?}"));
                Vec::new()
            })
        });
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaic".into())
                .w(px(600.0))
                .h(px(400.0))
                .child(mosaic.clone())
        })
    });
    let mosaic = kept.expect("the mosaic was built");
    let outside = point(px(-20.0), px(100.0));
    for selected_again in [Selection::none(), Selection::only(2)] {
        let start = item(cx, 1, 0);
        cx.simulate_mouse_down(start, MouseButton::Left, NO_MODIFIERS);
        let away = start + point(px(9.0), px(0.0));
        cx.simulate_mouse_move(away, MouseButton::Left, NO_MODIFIERS);
        cx.update(|window, cx| {
            mosaic.update(cx, |mosaic, cx| {
                mosaic.set_source(Arc::new(Squares(TOTAL + 1)), window, cx);
                mosaic.set_selection(selected_again, cx);
            });
        });
        cx.run_until_parked();
        cx.simulate_mouse_move(outside, MouseButton::Left, NO_MODIFIERS);
        cx.simulate_mouse_up(outside, MouseButton::Left, NO_MODIFIERS);
    }
    assert_eq!(asked.events(), ["files of [2]"]);
}

fn below_the_photo(
    mosaic: &Entity<Mosaic>,
    index: usize,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    let photo = cx.update(|_, cx| mosaic.read(cx).photo(index));
    let photo = photo.expect("the item is on screen").origin();
    point(photo.left(), photo.bottom() + px(4.0))
}

#[gpui::test]
fn a_key_asks_for_the_menu_of_the_selected_item(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    press_key(cx, "shift-f10 ctrl-enter");
    assert_eq!(events.events(), Vec::<String>::new());
    press_key(cx, "right right");
    let expected = below_the_photo(&mosaic, 1, cx);
    press_key(cx, "shift-f10 ctrl-enter");
    assert_eq!(
        events.events(),
        [format!("menu {expected:?}"), format!("menu {expected:?}")]
    );
    assert_eq!(selected(&mosaic, cx), [1]);
}

#[gpui::test]
fn the_menu_key_applies_to_all_the_selected_items(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    click_on(cx, 0, 0, NO_MODIFIERS);
    click_on(cx, 2, 0, SHIFT);
    let expected = below_the_photo(&mosaic, 2, cx);
    press_key(cx, "shift-f10");
    assert_eq!(events.events(), [format!("menu {expected:?}")]);
    assert_eq!(selected(&mosaic, cx), [0, 1, 2]);
}

#[gpui::test]
fn the_menu_key_brings_the_item_back_to_the_screen(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    press_key(cx, "right");
    cx.update(|_, cx| mosaic.update(cx, |mosaic, cx| mosaic.scroll_to(9_000.0, cx)));
    cx.run_until_parked();
    press_key(cx, "shift-f10");
    let expected = below_the_photo(&mosaic, 0, cx);
    assert_eq!(events.events(), [format!("menu {expected:?}")]);
}

#[gpui::test]
fn in_the_list_the_menu_key_points_below_the_row(cx: &mut TestAppContext) {
    let (mosaic, events, cx) = with_mosaic(cx);
    cx.update(|_, cx| mosaic.update(cx, |mosaic, cx| mosaic.set_view(ViewMode::List, cx)));
    press_key(cx, "right down shift-f10");
    let below_the_second_row = point(px(12.0), px(12.0 + 2.0 * 36.0 + 4.0));
    let expected = place(cx, "mosaic").origin + below_the_second_row;
    assert_eq!(events.events(), [format!("menu {expected:?}")]);
}

#[gpui::test]
fn the_reader_offers_the_menu_of_every_item_on_the_screen(cx: &mut TestAppContext) {
    let (_, _, cx) = with_mosaic(cx);
    press_key(cx, "right");
    let tree = tree(cx);
    let items = tree
        .nodes()
        .into_iter()
        .filter(|node| node.role() == "ListBoxOption");
    let (offering, silent): (Vec<_>, Vec<_>) =
        items.partition(|node| node.accepts("ShowContextMenu"));
    assert_eq!((offering.len(), silent.len()), (6, 0));
}

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::{
    AppContext, Context, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Point, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{ListColumn, Mosaic, Selection, Tile, TileSource, ViewMode};

use crate::support::{build_without_reader, place, press_key, tree};

const TOTAL: usize = 100_000;
const HEADER: Pixels = px(28.0);
const ROW_HEIGHT: f64 = 36.0;

#[derive(Default)]
struct DetailsSource {
    requests: Arc<AtomicUsize>,
}

impl TileSource for DetailsSource {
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

    fn badge(&self, _index: usize) -> Option<String> {
        Some("3D".to_owned())
    }

    fn data(&self, index: usize, column: usize) -> String {
        self.requests.fetch_add(1, Ordering::Relaxed);
        match column {
            0 => "PNG".to_owned(),
            1 if index == 1 => String::new(),
            _ => format!("{index} KB"),
        }
    }
}

fn as_list(cx: &mut TestAppContext) -> (Entity<Mosaic>, &mut VisualTestContext) {
    let (mosaic, cx) = with_details_source(cx, DetailsSource::default());
    cx.simulate_accessibility_activation();
    (mosaic, cx)
}

fn with_details_source(
    cx: &mut TestAppContext,
    details: DetailsSource,
) -> (Entity<Mosaic>, &mut VisualTestContext) {
    let mut kept = None;
    let cx = build_without_reader(cx, |window, cx| {
        let mosaic = cx.new(|cx| {
            let mut mosaic = Mosaic::new(Arc::new(details), cx);
            mosaic.show_columns(
                [
                    ListColumn::new("Format", 80.0),
                    ListColumn::new("Size", 80.0).number(),
                ],
                cx,
            );
            mosaic.set_view(ViewMode::List, cx);
            mosaic
        });
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaic".into())
                .w(px(600.0))
                .h(px(400.0))
                .child(mosaic.clone())
        })
    });
    (kept.expect("the mosaic was built"), cx)
}

fn change(
    mosaic: &Entity<Mosaic>,
    cx: &mut VisualTestContext,
    transition: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>),
) {
    cx.update(|_, cx| mosaic.update(cx, transition));
    cx.run_until_parked();
}

fn in_header(cx: &mut VisualTestContext) -> Point<Pixels> {
    place(cx, "mosaic").origin + point(px(100.0), HEADER / 2.0)
}

fn selected(mosaic: &Entity<Mosaic>, cx: &mut VisualTestContext) -> Vec<usize> {
    cx.update(|_, cx| mosaic.read(cx).selection().indices().collect())
}

#[gpui::test]
fn the_rows_start_and_end_outside_the_header(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    let area = place(cx, "mosaic");
    let first = cx.update(|_, cx| mosaic.read(cx).photo(0));
    let first = first.expect("the first row is on screen").origin();
    assert_eq!(first.center().y, area.top() + HEADER + px(18.0));
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.scroll_to(f64::MAX, cx);
    });
    let last = cx.update(|_, cx| mosaic.read(cx).photo(TOTAL - 1));
    let last = last.expect("the last row is on screen").origin();
    assert!(last.bottom() <= area.bottom());
}

#[gpui::test]
fn header_does_not_pass_the_click_to_the_row_below_it(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.scroll_to(100.0 * ROW_HEIGHT, cx);
        mosaic.set_selection(Selection::only(3), cx);
    });
    let spot = in_header(cx);
    cx.simulate_click(spot, Modifiers::default());
    assert_eq!(selected(&mosaic, cx), [3]);
    cx.simulate_click(spot + point(px(0.0), HEADER), Modifiers::default());
    let below = selected(&mosaic, cx);
    assert!(below == [99] || below == [100], "{below:?}");
}

#[gpui::test]
fn a_click_on_the_edges_of_the_header_does_not_clear_the_selection(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    let area = place(cx, "mosaic");
    for scrolled in [0.0, 100.0 * ROW_HEIGHT] {
        change(&mosaic, cx, |mosaic, cx| {
            mosaic.scroll_to(scrolled, cx);
            mosaic.set_selection(Selection::only(3), cx);
        });
        for x in [0.0, 1.0, 11.0, 13.0, 300.0, 587.0, 589.0, 599.0] {
            for y in [0.0, 14.0, 27.0] {
                let spot = area.origin + point(px(x), px(y));
                cx.simulate_click(spot, Modifiers::default());
                assert_eq!(selected(&mosaic, cx), [3], "{x} {y} {scrolled}");
            }
        }
        let beside_the_rows = area.origin + point(px(5.0), HEADER + px(20.0));
        cx.simulate_click(beside_the_rows, Modifiers::default());
        assert_eq!(selected(&mosaic, cx), Vec::<usize>::new(), "{scrolled}");
    }
}

#[gpui::test]
fn screen_reader_says_each_value_with_the_column_name(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    let before = tree(cx);
    let description = |name: &str| before.node("ListBoxOption", name).description().to_owned();
    assert_eq!(description("Item 3"), "Format: PNG, Size: 2 KB");
    assert_eq!(
        description("Item 2"),
        "Format: PNG",
        "empty data is not spoken"
    );
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.show_columns([], cx);
    });
    assert_eq!(tree(cx).node("ListBoxOption", "Item 3").description(), "");
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
    });
    assert_eq!(tree(cx).node("ListBoxOption", "Item 3").description(), "3D");
}

#[gpui::test]
fn the_key_takes_the_row_below_the_header(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.scroll_to(200.0 * ROW_HEIGHT, cx);
        mosaic.set_selection(Selection::only(200), cx);
    });
    press_key(cx, "up up up up");
    assert_eq!(selected(&mosaic, cx), [196]);
    let photo = cx.update(|_, cx| mosaic.read(cx).photo(196));
    let photo = photo.expect("the focused row is on screen").origin();
    assert!(photo.top() >= place(cx, "mosaic").top() + HEADER);
}

#[gpui::test]
fn each_value_is_requested_once_per_frame(cx: &mut TestAppContext) {
    let requests = Arc::new(AtomicUsize::new(0));
    let details = DetailsSource {
        requests: Arc::clone(&requests),
    };
    let (mosaic, cx) = with_details_source(cx, details);
    let per_row = |is_wide: f32, cx: &mut VisualTestContext| {
        change(&mosaic, cx, |mosaic, cx| {
            let columns = [("Format", 80.0), ("Size", is_wide)];
            let columns = columns.map(|(name, width)| ListColumn::new(name, width));
            mosaic.show_columns(columns, cx);
        });
        requests.store(0, Ordering::Relaxed);
        change(&mosaic, cx, |_, cx| cx.notify());
        let rows = cx.update(|_, cx| mosaic.read(cx).count().visible);
        requests.load(Ordering::Relaxed) as f32 / rows as f32
    };
    assert_eq!(per_row(80.0, cx), 2.0);
    assert_eq!(per_row(4000.0, cx), 1.0, "the second one did not fit");
    cx.simulate_accessibility_activation();
    assert_eq!(per_row(4000.0, cx), 2.0);
    let tree = tree(cx);
    let item = tree.node("ListBoxOption", "Item 3");
    assert_eq!(item.description(), "Format: PNG, Size: 2 KB");
}

#[gpui::test]
fn removing_the_columns_at_the_end_of_the_list_does_not_go_past_the_end(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    change(&mosaic, cx, |mosaic, cx| mosaic.scroll_to(f64::MAX, cx));
    change(&mosaic, cx, |mosaic, cx| mosaic.show_columns([], cx));
    let (scroll, max_scroll) = cx.update(|_, cx| {
        let mosaic = mosaic.read(cx);
        (mosaic.scroll_offset(), mosaic.max_scroll())
    });
    assert_eq!(scroll, max_scroll);
}

#[gpui::test]
fn with_the_header_the_rectangle_selects_the_rows_it_touches(cx: &mut TestAppContext) {
    let (mosaic, cx) = as_list(cx);
    let corner = place(cx, "mosaic").origin;
    for first in [1, 101] {
        change(&mosaic, cx, |mosaic, cx| {
            mosaic.scroll_to((first - 1) as f64 * ROW_HEIGHT, cx);
        });
        let in_row = |index: usize, x: f32, cx: &mut VisualTestContext| {
            let photo = cx.update(|_, cx| mosaic.read(cx).photo(index));
            let photo = photo.expect("the row is on screen").origin();
            point(corner.x + px(x), photo.center().y)
        };
        let (from, to) = (in_row(first, 5.0, cx), in_row(first + 2, 300.0, cx));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        let touched: Vec<usize> = (first..=first + 2).collect();
        assert_eq!(selected(&mosaic, cx), touched);
    }
}

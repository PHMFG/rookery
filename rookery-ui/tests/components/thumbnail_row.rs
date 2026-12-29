use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AppContext, Bounds, Entity, Focusable, InteractiveElement, ParentElement, Pixels, Point,
    Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Chosen, ImageViewer, Photo, ThumbnailRow, Tile, TileSource};

use crate::support::{
    EventLog, advance, build, click_at, place, press_key, requested_frames, tree, with_motion,
};

const TOTAL: usize = 100_000;
const STEP: f32 = 608.0 / 6.0;

struct Birds(&'static str);

impl TileSource for Birds {
    fn total(&self) -> usize {
        TOTAL
    }

    fn tile(&self, _index: usize) -> Tile {
        Tile {
            width: 3.0,
            height: 2.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn name(&self, index: usize) -> String {
        format!("{} {index}", self.0)
    }
}

struct Probe<'a> {
    row: Entity<ThumbnailRow>,
    log: EventLog,
    cx: &'a mut VisualTestContext,
}

impl Probe<'_> {
    fn go_to(&mut self, current: usize) {
        self.cx
            .update(|_, cx| self.row.update(cx, |row, cx| row.set_current(current, cx)));
        self.cx.run_until_parked();
    }

    fn slot(&mut self, slot: u8) -> Point<Pixels> {
        let middle = point(px(STEP * (f32::from(slot) + 0.5) - 4.0), px(32.0));
        place(self.cx, "row").origin + middle
    }

    fn photos(&mut self) -> Vec<(String, bool, Option<u64>)> {
        let nodes = tree(self.cx).nodes().into_iter();
        nodes
            .filter(|node| node.role() == "ListBoxOption")
            .map(|node| {
                let position = node.position_in_list();
                (node.name().to_owned(), node.selected(), position)
            })
            .collect()
    }
}

fn under_a_viewer(cx: &mut TestAppContext) -> Probe<'_> {
    let log = EventLog::default();
    let events = log.clone();
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let row = cx.new(|cx| ThumbnailRow::new(Arc::new(Birds("bird")), 4, cx));
        let viewer = cx.new(|cx| {
            let mut viewer = ImageViewer::new(cx);
            let photo = Photo::new("bird 4", neutral::N300, Bounds::default(), 2.0 / 3.0);
            viewer.show(photo, || None, cx);
            viewer
        });
        let clicks = events.clone();
        cx.subscribe(&row, move |_, Chosen(index), _| {
            clicks.annotate(format!("chose {index}"))
        })
        .detach();
        viewer.focus_handle(cx).focus(window, cx);
        kept = Some(row.clone());
        Box::new(move |_, _| {
            let keys = events.clone();
            div()
                .w(px(600.0))
                .h(px(400.0))
                .flex()
                .flex_col()
                .on_key_down(move |event, _, _| {
                    keys.annotate(format!("key {}", event.keystroke.key));
                })
                .child(div().flex_1().min_h_0().child(viewer.clone()))
                .child(div().debug_selector(|| "row".into()).child(row.clone()))
        })
    });
    cx.run_until_parked();
    Probe {
        row: kept.expect("the row was built"),
        log,
        cx,
    }
}

#[gpui::test]
fn the_reader_reads_the_names_and_which_one_is_the_current(cx: &mut TestAppContext) {
    let mut probe = under_a_viewer(cx);
    tree(probe.cx).node("ListBox", "Thumbnails");
    for (current, first) in [(4, 1), (0, 0), (50_000, 49_997), (99_999, 99_994)] {
        probe.go_to(current);
        let expected: Vec<_> = (first..first + 6)
            .map(|index| {
                let position = Some(index as u64 + 1);
                (format!("bird {index}"), index == current, position)
            })
            .collect();
        assert_eq!(probe.photos(), expected);
    }
}

#[gpui::test]
fn a_click_reports_the_position_and_leaves_the_rest_to_the_app(cx: &mut TestAppContext) {
    let mut probe = under_a_viewer(cx);
    for slot in [0, 5, 3] {
        let middle = probe.slot(slot);
        click_at(probe.cx, middle, 1);
    }
    assert_eq!(probe.log.events(), ["chose 1", "chose 6", "chose 4"]);
    let current = probe.cx.update(|_, cx| probe.row.read(cx).current());
    assert_eq!(current, 4);
}

#[gpui::test]
fn the_arrows_still_reach_the_app_even_after_a_click(cx: &mut TestAppContext) {
    let mut probe = under_a_viewer(cx);
    press_key(probe.cx, "right");
    let first = probe.slot(0);
    click_at(probe.cx, first, 1);
    press_key(probe.cx, "left");
    assert_eq!(probe.log.events(), ["key right", "chose 1", "key left"]);
}

#[gpui::test]
fn a_click_that_began_on_the_old_list_does_nothing_on_the_new_one(cx: &mut TestAppContext) {
    let mut probe = under_a_viewer(cx);
    let first = probe.slot(0);
    let (button, none) = (gpui::MouseButton::Left, gpui::Modifiers::default());
    probe.cx.simulate_mouse_down(first, button, none);
    probe.cx.update(|window, cx| {
        probe.row.update(cx, |row, cx| {
            row.set_source(Arc::new(Birds("fish")), 4, window, cx);
        });
    });
    probe.cx.run_until_parked();
    probe.cx.simulate_mouse_up(first, button, none);
    assert_eq!(probe.log.events(), Vec::<String>::new());
    assert_eq!(probe.photos()[0].0, "fish 1");
}

#[gpui::test]
fn the_row_slides_to_the_new_place_and_then_rests(cx: &mut TestAppContext) {
    let mut probe = under_a_viewer(cx);
    with_motion(probe.cx);
    probe.go_to(5);
    advance(probe.cx, Duration::from_millis(48));
    assert!(requested_frames(probe.cx) > 0);
    assert_eq!(probe.photos().len(), 7, "one leaves while another comes in");
    advance(probe.cx, Duration::from_millis(500));
    assert_eq!(requested_frames(probe.cx), 0);
    assert_eq!(probe.photos().len(), 6);
    assert_eq!(probe.photos()[0].0, "bird 2");
}

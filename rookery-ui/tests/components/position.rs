use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::{
    AppContext, Context, Entity, InteractiveElement, Modifiers, ParentElement, Pixels, ScrollDelta,
    ScrollEvent, ScrollSource, Styled, TestAppContext, TouchPhase, VisualTestContext, Window, div,
    point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Captions, Mosaic, Selection, Tile, TileSource, ViewMode};

use crate::support::{build, place};

const TOTAL: usize = 1_000;
const FAR: usize = 700;
const MARGIN: f32 = 12.0;

type Painted = Arc<Mutex<Vec<usize>>>;
type Change = fn(&mut Mosaic, &mut Window, &mut Context<Mosaic>);

struct Photos {
    total: usize,
    painted: Painted,
}

impl TileSource for Photos {
    fn total(&self) -> usize {
        self.total
    }

    fn tile(&self, index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: [0.5, 1.0, 1.6][index % 3],
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }

    fn name(&self, index: usize) -> String {
        self.painted.lock().expect("nobody else failed").push(index);
        format!("photo {index}")
    }
}

fn list_of(total: usize) -> Arc<Photos> {
    Arc::new(Photos {
        total,
        painted: Painted::default(),
    })
}

struct Screen<'a> {
    mosaic: Entity<Mosaic>,
    on_screen: Rc<Cell<bool>>,
    width: Rc<Cell<f32>>,
    painted: Painted,
    cx: &'a mut VisualTestContext,
}

impl Screen<'_> {
    fn change(&mut self, change: impl FnOnce(&mut Mosaic, &mut Window, &mut Context<Mosaic>)) {
        let mosaic = self.mosaic.clone();
        self.cx.update(|window, cx| {
            mosaic.update(cx, |mosaic, cx| change(mosaic, window, cx));
        });
        self.cx.run_until_parked();
    }

    fn show(&mut self, on_screen: bool) {
        self.on_screen.set(on_screen);
        self.cx.update(|_, cx| cx.refresh_windows());
        self.cx.run_until_parked();
    }

    fn scroll(&mut self) -> f64 {
        self.cx.update(|_, cx| self.mosaic.read(cx).scroll_offset())
    }

    fn shows(&mut self, index: usize) -> bool {
        self.shows_inside(index, px(0.0))
    }

    fn shows_with_margin(&mut self, index: usize) -> bool {
        self.shows_inside(index, px(MARGIN))
    }

    fn shows_inside(&mut self, index: usize, margin: Pixels) -> bool {
        let area = place(self.cx, "mosaic");
        self.cx
            .update(|_, cx| self.mosaic.read(cx).photo(index))
            .is_some_and(|photo| {
                let photo = photo.origin();
                photo.top() >= area.top() + margin && photo.bottom() <= area.bottom() - margin
            })
    }
}

fn on_screen(cx: &mut TestAppContext) -> Screen<'_> {
    let (on_screen, width) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(600.0)));
    let painted = Painted::default();
    let source = Arc::new(Photos {
        total: TOTAL,
        painted: Arc::clone(&painted),
    });
    let (shown, wide) = (Rc::clone(&on_screen), Rc::clone(&width));
    let mut kept = None;
    let cx = build(cx, |_, cx| {
        let mosaic = cx.new(|cx| Mosaic::new(source, cx));
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaic".into())
                .w(px(wide.get()))
                .h(px(400.0))
                .children(shown.get().then(|| mosaic.clone()))
        })
    });
    Screen {
        mosaic: kept.expect("the mosaic was built"),
        on_screen,
        width,
        painted,
        cx,
    }
}

const CHANGES: [(&str, Change); 5] = [
    ("grid", |mosaic, _, cx| mosaic.set_view(ViewMode::Grid, cx)),
    ("list", |mosaic, _, cx| mosaic.set_view(ViewMode::List, cx)),
    ("wider", |mosaic, _, cx| mosaic.set_column_width(260.0, cx)),
    ("another list", |mosaic, window, cx| {
        mosaic.set_source(list_of(TOTAL - 100), window, cx);
    }),
    ("removed", |mosaic, _, cx| {
        let removed = Selection::from_range(0..3);
        mosaic.remove(&removed, list_of(TOTAL - 3), cx);
    }),
];

#[gpui::test]
fn reveal_right_after_a_change_brings_the_item_onto_the_screen(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let mut out_of_sight = Vec::new();
    for (name, change) in CHANGES {
        for index in [FAR, 0] {
            screen.change(|mosaic, window, cx| {
                change(mosaic, window, cx);
                mosaic.reveal(index, cx);
            });
            if !screen.shows(index) {
                out_of_sight.push((name, index));
            }
            screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
        }
    }
    assert!(out_of_sight.is_empty(), "{out_of_sight:?}");
}

#[gpui::test]
fn reveal_works_after_a_change_made_with_the_mosaic_off_the_screen(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let mut out_of_sight = Vec::new();
    for (name, change) in CHANGES {
        screen.show(false);
        screen.change(change);
        screen.change(|mosaic, _, cx| mosaic.reveal(FAR, cx));
        screen.show(true);
        if !screen.shows(FAR) {
            out_of_sight.push(name);
        }
        screen.change(|mosaic, _, cx| {
            mosaic.set_view(ViewMode::Mosaic, cx);
            mosaic.scroll_to(0.0, cx);
        });
    }
    assert!(out_of_sight.is_empty(), "{out_of_sight:?}");
}

#[gpui::test]
fn reveal_off_the_screen_counts_when_the_mosaic_comes_back_with_another_width(
    cx: &mut TestAppContext,
) {
    let mut screen = on_screen(cx);
    screen.show(false);
    screen.change(|mosaic, _, cx| mosaic.reveal(FAR, cx));
    screen.width.set(1_000.0);
    screen.show(true);
    assert!(screen.shows(FAR));
}

#[gpui::test]
fn the_old_position_is_never_painted_before_the_revealed_one(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.show_captions(Captions::Visible, cx));
    screen.painted.lock().expect("nobody else failed").clear();
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.reveal(FAR, cx);
    });
    let painted = screen.painted.lock().expect("nobody else failed").clone();
    assert!(painted.contains(&FAR));
    assert!(painted.iter().all(|index| *index > FAR - 50), "{painted:?}");
}

#[gpui::test]
fn an_item_already_in_sight_does_not_move_the_screen(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(9_000.0, cx));
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Grid, cx));
    let without = screen.scroll();
    let in_sight = (0..TOTAL)
        .find(|index| screen.shows(*index))
        .expect("something is in sight");
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.reveal(in_sight, cx);
    });
    assert_eq!(screen.scroll(), without);
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
    assert_eq!(screen.scroll(), 9_000.0);
}

#[gpui::test]
fn a_reveal_of_an_item_in_sight_does_not_count_for_a_later_change_of_view(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.width.set(1_200.0);
    screen.change(|mosaic, _, cx| mosaic.set_column_width(120.0, cx));
    let mut moved = Vec::new();
    for view in [ViewMode::Grid, ViewMode::List] {
        let mut positions = Vec::new();
        for reveals in [false, true] {
            screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
            if reveals {
                let last = (0..TOTAL)
                    .rfind(|index| screen.shows_with_margin(*index))
                    .expect("something is in sight");
                screen.change(|mosaic, _, cx| mosaic.reveal(last, cx));
                assert_eq!(screen.scroll(), 6_000.0);
            }
            screen.change(|mosaic, _, cx| mosaic.set_view(view, cx));
            let there = screen.scroll();
            screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
            positions.push((there, screen.scroll()));
        }
        if positions[0] != positions[1] {
            moved.push((view, positions));
        }
    }
    assert!(moved.is_empty(), "{moved:?}");
}

#[gpui::test]
fn scrolling_or_another_list_cancels_a_reveal_still_waiting(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let cancel: [(&str, Change); 3] = [
        ("scroll_to", |mosaic, _, cx| mosaic.scroll_to(0.0, cx)),
        ("another list", |mosaic, window, cx| {
            mosaic.set_source(list_of(TOTAL), window, cx);
        }),
        ("another item", |mosaic, _, cx| mosaic.reveal(0, cx)),
    ];
    for (name, cancel) in cancel {
        screen.change(|mosaic, window, cx| {
            mosaic.set_source(list_of(TOTAL), window, cx);
            mosaic.reveal(FAR, cx);
            cancel(mosaic, window, cx);
        });
        assert_eq!(screen.scroll(), 0.0, "{name}");
    }
}

#[gpui::test]
fn after_a_reveal_the_person_can_scroll_away(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.reveal(FAR, cx);
    });
    let before = screen.scroll();
    let position = place(screen.cx, "mosaic").center();
    screen.cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(2_000.0))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    screen.cx.run_until_parked();
    assert_eq!(screen.scroll(), before - 2_000.0);
    screen.width.set(620.0);
    screen.show(true);
    assert!(!screen.shows(FAR));
}

#[gpui::test]
fn an_index_that_no_longer_exists_is_ignored(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(3_000.0, cx));
    screen.change(|mosaic, window, cx| {
        mosaic.set_source(list_of(TOTAL - 100), window, cx);
        mosaic.reveal(TOTAL - 1, cx);
    });
    assert_eq!(screen.scroll(), 3_000.0);
}

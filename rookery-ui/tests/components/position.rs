use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::{
    AppContext, Context, Entity, InteractiveElement, Modifiers, ParentElement, Pixels,
    PlatformInput, Point, ScrollDelta, ScrollEvent, ScrollSource, Styled, TestAppContext,
    TouchPhase, VisualTestContext, Window, div, point, px,
};
use rookery_tokens::{height, neutral};
use rookery_ui::{Captions, ListColumn, Mosaic, Selection, Tile, TileSource, ViewMode, scaled};

use crate::support::{build, place};

const TOTAL: usize = 1_000;
const FAR: usize = 700;
const MARGIN: f32 = 12.0;
const ONE_ROW: usize = 4;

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

    fn start_over(&mut self, position: f64) {
        self.change(|mosaic, window, cx| {
            mosaic.set_source(list_of(TOTAL), window, cx);
            mosaic.set_view(ViewMode::Mosaic, cx);
            mosaic.scroll_to(position, cx);
        });
        assert_eq!(self.scroll(), position);
    }

    fn show(&mut self, on_screen: bool) {
        self.on_screen.set(on_screen);
        self.cx.update(|_, cx| cx.refresh_windows());
        self.cx.run_until_parked();
    }

    fn scroll(&mut self) -> f64 {
        self.cx.update(|_, cx| self.mosaic.read(cx).scroll_offset())
    }

    fn top(&mut self) -> usize {
        let mosaic = self.mosaic.clone();
        self.cx
            .update(|_, cx| (0..TOTAL).find(|index| mosaic.read(cx).photo(*index).is_some()))
            .expect("something is in sight")
    }

    fn in_sight(&mut self) -> Vec<usize> {
        (0..TOTAL).filter(|index| self.shows(*index)).collect()
    }

    fn shows(&mut self, index: usize) -> bool {
        self.shows_inside(index, px(0.0))
    }

    fn shows_a_part_of(&mut self, index: usize) -> bool {
        self.cx
            .update(|_, cx| self.mosaic.read(cx).photo(index))
            .is_some()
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
    open(true, cx)
}

fn open(shown_at_first: bool, cx: &mut TestAppContext) -> Screen<'_> {
    open_between_margins(0.0, shown_at_first, cx)
}

fn open_between_margins(margin: f32, shown_at_first: bool, cx: &mut TestAppContext) -> Screen<'_> {
    let on_screen = Rc::new(Cell::new(shown_at_first));
    let width = Rc::new(Cell::new(600.0));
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
                .px(scaled(margin))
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

fn wheel(position: Point<Pixels>, distance: f32) -> ScrollEvent {
    ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.0), px(distance))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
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
    screen.cx.simulate_event(wheel(position, 2_000.0));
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

#[gpui::test]
fn scroll_to_right_after_a_change_goes_to_the_place_asked_for(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let mut wrong = Vec::new();
    for (name, change) in CHANGES {
        for asked in [1_234.0, 0.0, f64::MAX] {
            screen.change(|mosaic, _, cx| {
                mosaic.set_view(ViewMode::Mosaic, cx);
                mosaic.scroll_to(6_000.0, cx);
            });
            screen.change(|mosaic, window, cx| {
                change(mosaic, window, cx);
                mosaic.scroll_to(asked, cx);
            });
            let end = screen
                .cx
                .update(|_, cx| screen.mosaic.read(cx).max_scroll());
            let stopped = screen.scroll();
            if stopped != asked.min(end) {
                wrong.push((name, asked, stopped));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[gpui::test]
fn scroll_to_before_the_first_draw_counts(cx: &mut TestAppContext) {
    let mut screen = open(false, cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(1_234.0, cx));
    screen.show(true);
    assert_eq!(screen.scroll(), 1_234.0);
}

#[gpui::test]
fn between_reveal_and_scroll_to_the_last_one_called_wins(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.reveal(FAR, cx);
        mosaic.scroll_to(1_234.0, cx);
    });
    assert_eq!(screen.scroll(), 1_234.0);
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::List, cx);
        mosaic.scroll_to(1_234.0, cx);
        mosaic.reveal(FAR, cx);
    });
    assert!(screen.shows(FAR));
}

#[gpui::test]
fn the_wheel_right_after_a_change_of_view_starts_from_the_new_place(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let position = place(screen.cx, "mosaic").center();
    for view in [ViewMode::Grid, ViewMode::List] {
        screen.change(|mosaic, _, cx| mosaic.scroll_to(9_000.0, cx));
        screen.change(|mosaic, _, cx| mosaic.set_view(view, cx));
        let there = screen.scroll();
        screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
        let mosaic = screen.mosaic.clone();
        screen.cx.update(|window, cx| {
            mosaic.update(cx, |mosaic, cx| mosaic.set_view(view, cx));
            assert_eq!(mosaic.read(cx).scroll_offset(), there);
            window.dispatch_event(PlatformInput::Scroll(wheel(position, -40.0)), cx);
        });
        screen.cx.run_until_parked();
        assert_eq!(screen.scroll(), there + 40.0);
        screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
    }
}

#[gpui::test]
fn scrolling_and_changing_the_view_together_keeps_the_new_place(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(9_000.0, cx));
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::List, cx));
    let apart = screen.scroll();
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::Mosaic, cx);
        mosaic.scroll_to(0.0, cx);
    });
    screen.change(|mosaic, _, cx| {
        mosaic.scroll_to(9_000.0, cx);
        mosaic.set_view(ViewMode::List, cx);
    });
    assert_eq!(screen.scroll(), apart);
}

fn without(gone: &[usize]) -> impl Fn(usize) -> Option<usize> + Copy + 'static {
    let first = gone.first().copied().unwrap_or(TOTAL);
    let count = gone.len();
    move |new| Some(if new < first { new } else { new + count })
}

#[gpui::test]
fn changing_the_view_and_the_order_together_keeps_the_top_item(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::List, cx));
    let one_row_less = screen.scroll() - f64::from(height::CONTROL_LARGE);
    let together: [(&str, Change); 2] = [
        ("rearrange", |mosaic, _, cx| {
            mosaic.set_view(ViewMode::List, cx);
            mosaic.rearrange(list_of(TOTAL - 1), without(&[0]), cx);
        }),
        ("remove", |mosaic, _, cx| {
            mosaic.set_view(ViewMode::List, cx);
            mosaic.remove(&Selection::only(0), list_of(TOTAL - 1), cx);
        }),
    ];
    for (name, change) in together {
        screen.start_over(6_000.0);
        screen.change(change);
        assert_eq!(screen.scroll(), one_row_less, "{name}");
    }
}

#[gpui::test]
fn changing_the_order_and_then_the_view_is_the_same_together_or_apart(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let order: Change = |mosaic, _, cx| {
        mosaic.rearrange(list_of(TOTAL - 1), without(&[0]), cx);
    };
    screen.start_over(6_000.0);
    screen.change(order);
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::List, cx));
    let apart = screen.scroll();
    screen.start_over(6_000.0);
    screen.change(|mosaic, window, cx| {
        order(mosaic, window, cx);
        mosaic.set_view(ViewMode::List, cx);
    });
    assert_eq!(screen.scroll(), apart);
}

#[gpui::test]
fn if_the_top_item_left_its_closest_neighbor_is_at_the_top(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
    let top = screen.top();
    let gone: Vec<usize> = (top - 5..top + 2).collect();
    screen.change(move |mosaic, _, cx| {
        mosaic.set_view(ViewMode::List, cx);
        mosaic.rearrange(list_of(TOTAL - gone.len()), without(&gone), cx);
    });
    assert_eq!(screen.in_sight()[0], top - 5);
}

#[gpui::test]
fn at_the_start_changing_the_view_and_the_order_stays_at_the_start(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| {
        mosaic.set_view(ViewMode::List, cx);
        mosaic.rearrange(list_of(TOTAL), |new| Some(TOTAL - 1 - new), cx);
    });
    assert_eq!(screen.scroll(), 0.0);
}

#[gpui::test]
fn a_selected_item_in_sight_stays_in_sight_and_the_way_back_is_exact(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.show_columns([ListColumn::new("Size", 60.0)], cx));
    let mut wrong = Vec::new();
    for start in [0.0, 1_500.0, 6_000.0, f64::MAX] {
        screen.change(|mosaic, _, cx| mosaic.scroll_to(start, cx));
        let start = screen.scroll();
        let visible: Vec<usize> = {
            let mosaic = screen.mosaic.clone();
            screen.cx.update(|_, cx| {
                (0..TOTAL)
                    .filter(|index| mosaic.read(cx).photo(*index).is_some())
                    .collect()
            })
        };
        for index in visible {
            screen.change(|mosaic, _, cx| mosaic.set_selection(Selection::only(index), cx));
            for view in [ViewMode::Grid, ViewMode::List, ViewMode::Grid] {
                screen.change(|mosaic, _, cx| mosaic.set_view(view, cx));
                if !screen.shows(index) {
                    wrong.push((start, index, format!("{view:?}")));
                }
            }
            screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
            let back = screen.scroll();
            if (back - start).abs() > 0.01 {
                wrong.push((start, index, format!("back at {back}")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} {wrong:?}", wrong.len());
}

#[gpui::test]
fn after_scrolling_in_the_other_view_the_new_place_counts(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
    let last = screen.in_sight().pop().expect("something is in sight");
    screen.change(|mosaic, _, cx| {
        mosaic.set_selection(Selection::only(last), cx);
        mosaic.set_view(ViewMode::Grid, cx);
    });
    screen.change(|mosaic, _, cx| mosaic.scroll_to(20_000.0, cx));
    let top = screen.top();
    screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
    assert!(screen.top().abs_diff(top) <= 3);
}

#[gpui::test]
fn with_several_selected_the_last_one_chosen_stays_in_sight(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
    let visible = screen.in_sight();
    let (first, last) = (visible[0], visible[visible.len() - 1]);
    let click = |screen: &mut Screen, index: usize, modifiers: Modifiers| {
        let center = screen
            .cx
            .update(|_, cx| screen.mosaic.read(cx).photo(index))
            .expect("it is in sight")
            .origin()
            .center();
        screen.cx.simulate_click(center, modifiers);
        screen.cx.run_until_parked();
    };
    for (start, end) in [(first, last), (last, first)] {
        click(&mut screen, start, Modifiers::default());
        click(&mut screen, end, Modifiers::command());
        screen.change(|mosaic, _, cx| {
            assert_eq!(mosaic.selection().len(), 2);
            mosaic.set_view(ViewMode::Grid, cx);
        });
        assert!(screen.shows(end), "{end} of {visible:?}");
        screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
        assert_eq!(screen.scroll(), 6_000.0);
    }
}

#[gpui::test]
fn a_selected_item_off_the_screen_changes_nothing(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    let mut places = Vec::new();
    for selection in [Selection::none(), Selection::only(0), Selection::only(FAR)] {
        screen.change(|mosaic, _, cx| {
            mosaic.scroll_to(6_000.0, cx);
            mosaic.set_selection(selection, cx);
        });
        screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Grid, cx));
        places.push(screen.scroll());
        screen.change(|mosaic, _, cx| mosaic.set_view(ViewMode::Mosaic, cx));
    }
    assert_eq!(places, [places[0]; 3]);
}

#[gpui::test]
fn the_selected_item_stays_in_sight_when_the_window_changes_width(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.change(|mosaic, _, cx| mosaic.scroll_to(6_000.0, cx));
    let last = screen.in_sight().pop().expect("something is in sight");
    screen.change(|mosaic, _, cx| {
        mosaic.set_selection(Selection::only(last), cx);
        mosaic.set_view(ViewMode::Grid, cx);
    });
    for width in [620.0, 900.0, 400.0] {
        screen.width.set(width);
        screen.show(true);
        assert!(screen.shows(last), "{width}");
    }
}

#[gpui::test]
fn a_larger_text_keeps_the_place_and_the_way_back_is_exact(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    for view in [ViewMode::Mosaic, ViewMode::Grid, ViewMode::List] {
        screen.start_over(5_000.0);
        screen.change(|mosaic, _, cx| mosaic.set_view(view, cx));
        let (top, before) = (screen.top(), screen.scroll());
        for points in [20.0, 32.0, 16.0] {
            screen.change(|_, window, _| {
                window.set_rem_size(px(points));
                window.refresh();
            });
            let now = screen.top();
            assert!(
                now.abs_diff(top) <= ONE_ROW,
                "{view:?} at {points}: {now}, not {top}"
            );
        }
        assert!(
            (screen.scroll() - before).abs() < 1.0,
            "{view:?} came back to {} and not {before}",
            screen.scroll()
        );
    }
}

#[gpui::test]
fn a_larger_text_keeps_the_chosen_item_in_sight(cx: &mut TestAppContext) {
    let mut screen = on_screen(cx);
    screen.start_over(5_000.0);
    let chosen = *screen.in_sight().last().expect("something is in sight");
    screen.change(|mosaic, _, cx| {
        mosaic.set_selection(Selection::from_range(chosen..chosen + 1), cx)
    });
    screen.change(|_, window, _| {
        window.set_rem_size(px(32.0));
        window.refresh();
    });
    assert!(screen.shows(chosen), "item {chosen}");
}

#[gpui::test]
fn an_item_revealed_together_with_a_larger_text_ends_in_sight(cx: &mut TestAppContext) {
    let mut screen = open_between_margins(20.0, true, cx);
    for view in [ViewMode::Mosaic, ViewMode::Grid, ViewMode::List] {
        for (index, points) in [(FAR, 32.0), (0, 16.0), (FAR, 20.0), (0, 16.0)] {
            screen.change(|mosaic, window, cx| {
                mosaic.set_view(view, cx);
                mosaic.reveal(index, cx);
                window.set_rem_size(px(points));
                window.refresh();
            });
            assert!(
                screen.shows_a_part_of(index),
                "{view:?}: item {index} at {points}"
            );
        }
    }
}

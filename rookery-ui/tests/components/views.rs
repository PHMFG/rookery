use std::sync::Arc;

use gpui::{
    AppContext, Bounds, Context, Entity, Focusable, InteractiveElement, Modifiers, MouseButton,
    ParentElement, Pixels, Styled, TestAppContext, VisualTestContext, div, point, px,
};
use rookery_tokens::neutral;
use rookery_ui::{Captions, Mosaic, MosaicEvent, Preview, Selection, Tile, TileSource, ViewMode};

use crate::support::{EventLog, build, place, press_key, tree};

const TOTAL: usize = 100_000;
const GAP: Pixels = px(12.0);
const RATIOS: [f32; 5] = [0.4, 1.0, 1.7, 0.75, 3.0];
const VIEW_SWITCHES: [ViewMode; 4] = [
    ViewMode::Grid,
    ViewMode::List,
    ViewMode::Grid,
    ViewMode::Mosaic,
];

struct MixedTiles;

impl TileSource for MixedTiles {
    fn total(&self) -> usize {
        TOTAL
    }

    fn tile(&self, index: usize) -> Tile {
        Tile {
            width: 1.0,
            height: RATIOS[index % RATIOS.len()],
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _index: usize) -> Option<Vec<u8>> {
        None
    }
}

fn with_mosaic(cx: &mut TestAppContext) -> (Entity<Mosaic>, &mut VisualTestContext) {
    let mut kept = None;
    let cx = build(cx, |window, cx| {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(MixedTiles), cx));
        mosaic.focus_handle(cx).focus(window, cx);
        kept = Some(mosaic.clone());
        Box::new(move |_, _| {
            div()
                .debug_selector(|| "mosaico".into())
                .w(px(600.0))
                .h(px(400.0))
                .child(mosaic.clone())
        })
    });
    (kept.expect("o mosaico foi montado"), cx)
}

fn change(
    mosaic: &Entity<Mosaic>,
    cx: &mut VisualTestContext,
    transition: impl FnOnce(&mut Mosaic, &mut Context<Mosaic>),
) {
    cx.update(|_, cx| mosaic.update(cx, transition));
    cx.run_until_parked();
}

fn in_view(mosaic: &Entity<Mosaic>, cx: &mut VisualTestContext) -> Vec<(usize, Bounds<Pixels>)> {
    let count = cx.update(|_, cx| mosaic.read(cx).count().visible);
    let matches: Vec<_> = cx.update(|_, cx| {
        let mosaic = mosaic.read(cx);
        (0..TOTAL)
            .filter_map(|index| Some((index, mosaic.photo(index)?.origin())))
            .take(count)
            .collect()
    });
    matches
}

#[gpui::test]
fn switching_views_many_times_keeps_the_selection_and_the_scroll_point(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    let selection = Selection::from_range(40..90);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.scroll_to(3_000_007.0, cx);
        mosaic.set_selection(selection.clone(), cx);
    });
    let (first, _) = in_view(&mosaic, cx)[0];
    for view in VIEW_SWITCHES.iter().cycle().take(VIEW_SWITCHES.len() * 5) {
        change(&mosaic, cx, |mosaic, cx| mosaic.set_view(*view, cx));
        let visible = in_view(&mosaic, cx);
        assert!(
            visible.iter().any(|(index, _)| *index == first),
            "{view:?} perdeu o item {first}"
        );
        let scroll = cx.update(|_, cx| mosaic.read(cx).scroll_offset());
        if *view == ViewMode::Mosaic {
            assert!((scroll - 3_000_007.0).abs() < 0.01, "parou em {scroll}");
        }
    }
    assert_eq!(
        cx.update(|_, cx| mosaic.read(cx).selection().clone()),
        selection
    );
}

#[gpui::test]
fn scrolling_after_switching_views_counts_more_than_the_saved_point(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| mosaic.scroll_to(9_000.0, cx));
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx)
    });
    change(&mosaic, cx, |mosaic, cx| mosaic.scroll_to(500_000.0, cx));
    let (first, _) = in_view(&mosaic, cx)[0];
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::List, cx)
    });
    let at_top = in_view(&mosaic, cx);
    assert!(at_top[..2].iter().any(|(index, _)| *index == first));
}

#[gpui::test]
fn scrolling_before_the_switch_is_drawn_does_not_jump_back_to_the_start(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    let transitions: [fn(&mut Mosaic, &mut Context<Mosaic>); 2] = [
        |mosaic, cx| mosaic.set_column_width(240.0, cx),
        |mosaic, cx| mosaic.set_view(ViewMode::Grid, cx),
    ];
    for replace in transitions {
        change(&mosaic, cx, |mosaic, cx| {
            mosaic.scroll_to(5_000.0, cx);
        });
        let (first, _) = in_view(&mosaic, cx)[0];
        change(&mosaic, cx, |mosaic, cx| {
            replace(mosaic, cx);
            mosaic.scroll_to(mosaic.scroll_offset() + 40.0, cx);
        });
        let visible = in_view(&mosaic, cx);
        assert!(visible.iter().any(|(index, _)| *index == first));
    }
}

#[gpui::test]
fn at_the_start_switching_views_stays_at_the_start(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    for view in VIEW_SWITCHES {
        change(&mosaic, cx, |mosaic, cx| mosaic.set_view(view, cx));
        assert_eq!(cx.update(|_, cx| mosaic.read(cx).scroll_offset()), 0.0);
    }
}

#[gpui::test]
fn in_grid_every_tile_has_the_same_size_and_there_are_no_holes(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx)
    });
    let max_scroll = cx.update(|_, cx| mosaic.read(cx).max_scroll());
    for position in [0.0, 1_234.0, max_scroll / 2.0, max_scroll] {
        change(&mosaic, cx, |mosaic, cx| mosaic.scroll_to(position, cx));
        let visible = in_view(&mosaic, cx);
        let side = visible[0].1.size;
        assert_eq!(side.width, side.height);
        assert!(visible.iter().all(|(_, tile)| tile.size == side));
        let first = visible[0].0;
        let consecutive = (first..)
            .zip(&visible)
            .all(|(expected, (index, _))| expected == *index);
        assert!(consecutive, "faltou item em {position}: {visible:?}");
        let last = visible[visible.len() - 1];
        let screen_bottom = place(cx, "mosaico").bottom();
        assert!(last.0 == TOTAL - 1 || last.1.bottom() + GAP >= screen_bottom);
    }
}

#[gpui::test]
fn in_grid_arrows_move_by_row_and_by_column(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx)
    });
    press_key(cx, "home right down down left");
    let selected = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| mosaic.read(cx).selection().indices().collect::<Vec<_>>())
    };
    assert_eq!(selected(cx), [6]);
    let second = place(cx, "mosaico").origin + point(px(300.0), px(100.0));
    change(&mosaic, cx, |mosaic, cx| mosaic.scroll_to(0.0, cx));
    cx.simulate_click(second, Modifiers::default());
    assert_eq!(selected(cx), [1]);
}

#[gpui::test]
fn in_grid_captions_make_room_and_the_screen_reader_says_the_items(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.show_captions(Captions::Visible, cx);
    });
    let visible = in_view(&mosaic, cx);
    let (top, bottom) = (visible[0].1, visible[3].1);
    assert_eq!(bottom.top() - top.bottom(), px(12.0 + 4.0 + 16.0));
    let tree = tree(cx);
    assert!(tree.node("ListBoxOption", "Item 2").accepts("Click"));
}

#[gpui::test]
fn in_grid_the_rectangle_selects_only_the_tiles_it_touches(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx);
        mosaic.show_captions(Captions::Visible, cx);
    });
    let visible = in_view(&mosaic, cx);
    let (first, last) = (visible[0].1, visible[4].1);
    let no_modifiers = Modifiers::default();
    let gap = first.origin - point(px(6.0), px(6.0));
    cx.simulate_mouse_down(gap, MouseButton::Left, no_modifiers);
    cx.simulate_mouse_move(last.center(), MouseButton::Left, no_modifiers);
    cx.simulate_mouse_up(last.center(), MouseButton::Left, no_modifiers);
    let touched: Vec<usize> = visible
        .iter()
        .filter(|(_, photo)| photo.left() < last.center().x && photo.top() < last.center().y)
        .map(|(index, _)| *index)
        .collect();
    let selected: Vec<usize> = cx.update(|_, cx| mosaic.read(cx).selection().indices().collect());
    assert_eq!(selected, touched);
    assert_eq!(selected, [0, 1, 3, 4]);
}

#[gpui::test]
fn in_grid_space_opens_the_tile_preview_and_closing_returns_focus(cx: &mut TestAppContext) {
    let (mosaic, cx) = with_mosaic(cx);
    change(&mosaic, cx, |mosaic, cx| {
        mosaic.set_view(ViewMode::Grid, cx)
    });
    let log = EventLog::default();
    let requests = log.clone();
    let preview = cx.update(|_, cx| {
        cx.subscribe(&mosaic, move |_, event, _| {
            if let MosaicEvent::PreviewRequested(index) = event {
                log.annotate(index.to_string());
            }
        })
        .detach();
        cx.new(Preview::new)
    });
    press_key(cx, "home right down space");
    assert_eq!(requests.events(), ["4"]);
    cx.update(|window, cx| {
        let photo = mosaic.read(cx).photo(4).expect("o quadro está na tela");
        assert_eq!(photo.origin().size.width, photo.origin().size.height);
        preview.update(cx, |preview, cx| preview.open(photo, window, cx));
        assert!(!mosaic.focus_handle(cx).is_focused(window));
        preview.update(cx, |preview, cx| preview.close(window, cx));
        assert!(mosaic.focus_handle(cx).is_focused(window));
    });
}

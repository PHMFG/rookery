mod screen;

use std::sync::Arc;

use gpui::{ClipboardItem, Entity, Focusable, TestAppContext, VisualTestContext};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Tile, TileSource, init};
use screen::{Screen, bind_keys};

struct PhotoTiles;

impl TileSource for PhotoTiles {
    fn total(&self) -> usize {
        3
    }

    fn tile(&self, _: usize) -> Tile {
        Tile {
            width: 4.0,
            height: 3.0,
            color: neutral::N300,
        }
    }

    fn thumbnail(&self, _: usize) -> Option<Vec<u8>> {
        None
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Screen>, &mut VisualTestContext) {
    cx.update(|cx| {
        init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
        bind_keys(cx);
    });
    let (screen, cx) = cx.add_window_view(|_, cx| Screen::new(Arc::new(PhotoTiles), cx));
    cx.write_to_clipboard(ClipboardItem::new_string("jay".into()));
    (screen, cx)
}

fn focus<V: Focusable>(
    screen: &Entity<Screen>,
    part: fn(&Screen) -> &Entity<V>,
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| {
        part(screen.read(cx)).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
}

fn is_asking(screen: &Entity<Screen>, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| screen.read(cx).question.read(cx).is_open())
}

#[gpui::test]
fn in_the_field_the_keys_only_edit_the_text(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    focus(&screen, |screen| &screen.title, cx);
    cx.simulate_keystrokes("cmd-v backspace");
    let title = cx.update(|_, cx| screen.read(cx).title.read(cx).text(cx).to_owned());
    assert_eq!(title, "ja");
    assert!(!is_asking(&screen, cx));
    assert_eq!(cx.update(|_, cx| screen.read(cx).pasted), 0);
}

#[gpui::test]
fn in_the_list_the_keys_act_on_the_photos(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    focus(&screen, |screen| &screen.mosaic, cx);
    cx.simulate_keystrokes("cmd-v backspace");
    assert_eq!(cx.update(|_, cx| screen.read(cx).pasted), 1);
    assert!(is_asking(&screen, cx));
}

#[gpui::test]
fn with_the_dialog_open_no_key_reaches_the_photos(cx: &mut TestAppContext) {
    let (screen, cx) = open(cx);
    focus(&screen, |screen| &screen.mosaic, cx);
    cx.simulate_keystrokes("backspace");
    assert!(is_asking(&screen, cx));
    cx.simulate_keystrokes("cmd-v escape");
    assert_eq!(cx.update(|_, cx| screen.read(cx).pasted), 0);
    assert!(!is_asking(&screen, cx));
    assert_eq!(cx.update(|_, cx| screen.read(cx).deleted), 0);
}

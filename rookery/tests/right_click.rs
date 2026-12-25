use std::sync::Arc;

use gpui::{
    AppContext, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div,
};
use rookery::tokens::{Brand, ColorMode, neutral};
use rookery::ui::{Mosaic, MosaicEvent, Tile, TileSource, init};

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

struct Screen {
    mosaic: Entity<Mosaic>,
    menu_selection: Vec<usize>,
}

impl Screen {
    fn new(cx: &mut Context<Self>) -> Self {
        let mosaic = cx.new(|cx| Mosaic::new(Arc::new(PhotoTiles), cx));
        cx.subscribe(&mosaic, |screen, mosaic, event, cx| {
            if let MosaicEvent::MenuRequested(_) = event {
                screen.menu_selection = mosaic.read(cx).selection().indices().collect();
            }
        })
        .detach();
        Self {
            mosaic,
            menu_selection: Vec::new(),
        }
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.mosaic.clone())
    }
}

fn click(
    screen: &Entity<Screen>,
    button: MouseButton,
    modifiers: Modifiers,
    photo: usize,
    cx: &mut VisualTestContext,
) {
    let photo = cx.update(|_, cx| screen.read(cx).mosaic.read(cx).photo(photo));
    let center = photo.expect("the photo is on screen").origin().center();
    cx.simulate_mouse_down(center, button, modifiers);
    cx.simulate_mouse_up(center, button, modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn menu_applies_to_the_photo_under_the_mouse_or_to_all_selected_ones(cx: &mut TestAppContext) {
    cx.update(|cx| init(cx, Brand::NEUTRAL, ColorMode::Light))
        .expect("the fonts come with the package");
    let (screen, cx) = cx.add_window_view(|_, cx| Screen::new(cx));
    cx.run_until_parked();
    let plain = Modifiers::default();
    click(&screen, MouseButton::Left, plain, 0, cx);
    click(&screen, MouseButton::Left, Modifiers::command(), 1, cx);
    for (photo, menu_selection) in [(1, vec![0, 1]), (2, vec![2])] {
        click(&screen, MouseButton::Right, plain, photo, cx);
        assert_eq!(
            cx.update(|_, cx| screen.read(cx).menu_selection.clone()),
            menu_selection
        );
    }
}

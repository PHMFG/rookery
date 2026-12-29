use gpui::{Context, KeyBinding, Pixels, Point, Window, actions, point};
use rookery_tokens::space;

use super::arrangement::{ViewMode, Viewport};
use super::{CONTEXT, Mosaic, MosaicEvent};

actions!(mosaic, [OpenItemMenu]);

pub(super) fn keys() -> [KeyBinding; 2] {
    ["shift-f10", "ctrl-enter"].map(|keys| KeyBinding::new(keys, OpenItemMenu, Some(CONTEXT)))
}

impl Mosaic {
    pub(super) fn on_menu_key(
        &mut self,
        _: &OpenItemMenu,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.focused() {
            Some(index) => self.request_menu_below(index, cx),
            None => cx.propagate(),
        }
    }

    pub(super) fn request_menu_from_reader(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        if self.has_drawn_this_source() {
            if !self.selection().contains(index) {
                self.select(cx, |choice| choice.only(index));
            }
            self.request_menu_below(index, cx);
        }
    }

    fn request_menu_below(&mut self, index: usize, cx: &mut Context<Self>) {
        self.reveal(index, cx);
        if let Some(point) = self.point_below(index) {
            cx.emit(MosaicEvent::MenuRequested(point));
        }
    }

    fn point_below(&self, index: usize) -> Option<Point<Pixels>> {
        let arrangement = self.arrangement.as_ref()?;
        let place = arrangement.layout.rect_of(index)?;
        let tile = self.source.tile(index);
        let viewport = Viewport {
            area: self.area,
            scroll: self.scroll_offset,
        };
        let slot = arrangement.slot(&place, tile.height / tile.width, viewport);
        let bottom = match self.view {
            ViewMode::Mosaic | ViewMode::Grid => slot.photo.bottom(),
            ViewMode::List => slot.item.bottom(),
        };
        Some(point(slot.item.left(), bottom + self.scale.draw(space::S4)))
    }
}

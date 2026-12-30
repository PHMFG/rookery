use gpui::{
    App, AppContext, Context, Entity, Focusable, IntoElement, ParentElement, Render, Styled,
    Window, div,
};
use rookery_tokens::space;
use rookery_ui::{Modal, Mosaic, SearchBox, Selection, ViewMode, scaled};

use crate::motions::photos::Birds;

const WIDTH: f32 = 536.0;
const HEIGHT: f32 = 400.0;

struct Chooser {
    search: Entity<SearchBox>,
    images: Entity<Mosaic>,
}

pub(crate) fn chooser(cx: &mut App) -> Entity<Modal> {
    let search = cx.new(|cx| SearchBox::new("Search the library", cx));
    let first = search.focus_handle(cx);
    let images = cx.new(|cx| {
        let mut images = Mosaic::new(Birds::new(0..18), cx);
        images.set_view(ViewMode::Grid, cx);
        images.set_selection(Selection::only(1), cx);
        images
    });
    let content = cx.new(|_| Chooser { search, images });
    cx.new(|cx| {
        Modal::new("Choose images", scaled(WIDTH), content, cx)
            .height(scaled(HEIGHT))
            .first_focus(&first)
    })
}

impl Render for Chooser {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(scaled(space::S4))
            .child(div().px(scaled(space::S12)).child(self.search.clone()))
            .child(div().flex_1().min_h_0().child(self.images.clone()))
    }
}

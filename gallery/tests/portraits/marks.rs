use gpui::{AnyElement, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use rookery_tokens::{neutral, space};
use rookery_ui::{NumberedMark, State, to_hsla};

use crate::motions::photos::Photo;

const HEIGHT: f32 = 64.0;
const BUSY_PHOTO: usize = 4;
const MARKS: [(usize, State); 4] = [
    (1, State::Normal),
    (2, State::Active),
    (28, State::Normal),
    (128, State::Normal),
];

pub(crate) struct Marks;

fn over(name: &'static str, background: impl IntoElement) -> AnyElement {
    div()
        .relative()
        .h(px(HEIGHT))
        .overflow_hidden()
        .child(div().absolute().inset_0().child(background))
        .child(
            div()
                .relative()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(space::S24))
                .children(MARKS.map(|(number, state)| {
                    NumberedMark::new((name, number), number, "Annotation").state(state)
                })),
        )
        .into_any_element()
}

impl Render for Marks {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let plain = |color| div().size_full().bg(to_hsla(color));
        div()
            .flex()
            .flex_col()
            .child(over("light", plain(neutral::N0)))
            .child(over("dark", plain(neutral::N950)))
            .child(over(
                "busy",
                Photo::new(BUSY_PHOTO, HEIGHT).without_corners(),
            ))
    }
}

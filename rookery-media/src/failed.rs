use gpui::{Bounds, IntoElement, ParentElement, Pixels, Styled, canvas, div};
use rookery_tokens::{space, text};
use rookery_ui::{EmptyState, Icon, Label, ThemeExt, scaled};

pub(crate) const NOT_PLAYED: &str = "macOS doesn't read this format, or the file is damaged.";

const ROOM_FOR_THE_REASON: (f32, f32) = (400.0, 140.0);

pub(crate) fn failed(icon: Icon, title: &'static str, reason: &'static str) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            let whole = div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden();
            let mut message = if has_room(area, window.rem_size()) {
                whole.child(EmptyState::new(icon, title, reason))
            } else {
                let color = cx.theme().text.medium;
                let title = Label::new(title, text::BODY_MEDIUM).color(color);
                whole
                    .p(scaled(space::S8))
                    .text_center()
                    .child(div().w_full().child(title))
            }
            .into_any_element();
            message.prepaint_as_root(area.origin, area.size.into(), window, cx);
            message
        },
        |_, mut message, window, cx| message.paint(window, cx),
    )
    .size_full()
}

fn has_room(area: Bounds<Pixels>, text_size: Pixels) -> bool {
    let (width, height) = ROOM_FOR_THE_REASON;
    let fits = |side, needed| side >= scaled(needed).to_pixels(text_size);
    fits(area.size.width, width) && fits(area.size.height, height)
}

use gpui::{Bounds, IntoElement, ParentElement, Pixels, Styled, canvas, div, px};
use rookery_tokens::{space, text};
use rookery_ui::{EmptyState, Icon, Label, ThemeExt};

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
            let mut message = if has_room(area) {
                whole.child(EmptyState::new(icon, title, reason))
            } else {
                let color = cx.theme().text.medium;
                let title = Label::new(title, text::BODY_MEDIUM).color(color);
                whole
                    .p(px(space::S8))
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

fn has_room(area: Bounds<Pixels>) -> bool {
    let (width, height) = ROOM_FOR_THE_REASON;
    area.size.width >= px(width) && area.size.height >= px(height)
}

use gpui::{IntoElement, ParentElement, Styled, div};
use rookery_ui::{EmptyState, Icon};

pub(crate) fn failed(icon: Icon, title: &'static str) -> impl IntoElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(EmptyState::new(
            icon,
            title,
            "macOS doesn't read this format, or the file is damaged.",
        ))
}

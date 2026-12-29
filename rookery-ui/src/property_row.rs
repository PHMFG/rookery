use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::color_copy::{CopyFeedback, copy_value, feedback};
use crate::control::{Availability, ControlParts, part};
use crate::scale::scaled;
use crate::size;

#[derive(IntoElement)]
pub struct PropertyRow {
    id: ElementId,
    name: SharedString,
    value: SharedString,
}

impl PropertyRow {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            value: value.into(),
        }
    }
}

impl RenderOnce for PropertyRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let copy = CopyFeedback::of(part(&self.id, "copy"), window, cx);
        let feedback = feedback(&copy, theme.accent_text, window, cx);
        let value = self.value.clone();
        let button = ControlParts::new(
            self.id,
            Role::Button,
            format!("Copy {}", self.name),
            radius::CELL,
        )
        .build(div(), &Availability::Enabled, window, cx)
        .aria_value(self.value.clone())
        .flex()
        .items_center()
        .min_w_0()
        .h_full()
        .px(scaled(space::S4))
        .mr(scaled(-space::S4))
        .rounded(scaled(radius::CELL))
        .hover(|element| element.bg(to_hsla(theme.background.control)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(to_hsla(theme.text.strong))
                .child(self.value),
        )
        .on_click(move |_, _, cx| copy_value(&copy, &value, cx))
        .children(feedback);
        with_style(div(), text::BODY_MEDIUM)
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(scaled(space::S8))
            .h(scaled(size::PROPERTY_HEIGHT))
            .child(
                div()
                    .flex_none()
                    .text_color(to_hsla(theme.text.weak))
                    .child(self.name),
            )
            .child(button)
    }
}

use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div,
};
use rookery_tokens::{space, text};

use crate::appearance::ThemeExt;
use crate::icon::Icon;
use crate::label::Label;
use crate::scale::scaled;
use crate::size;

#[derive(IntoElement)]
pub struct EmptyState {
    icon: Icon,
    title: SharedString,
    phrase: SharedString,
    action: Option<AnyElement>,
}

impl EmptyState {
    pub fn new(
        icon: Icon,
        title: impl Into<SharedString>,
        phrase: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            title: title.into(),
            phrase: phrase.into(),
            action: None,
        }
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .max_w_full()
            .gap(scaled(space::S16))
            .child(self.icon.at_size(size::EMPTY_STATE_ICON, theme.text.weak))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .max_w_full()
                    .gap(scaled(space::S4))
                    .text_center()
                    .child(Label::new(self.title, text::TITLE_SMALL))
                    .child(Label::new(self.phrase, text::BODY_MEDIUM).color(theme.text.medium)),
            )
            .children(self.action)
    }
}

use gpui::{App, Div, IntoElement, RenderOnce, SharedString, Styled, Window, div};
use gpui::{InteractiveElement, ParentElement, Role, StatefulInteractiveElement};
use rookery_tokens::{Color, height, space, stroke, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::Host;
use crate::scale::scaled;

pub(crate) fn divider_slot() -> Div {
    div()
        .relative()
        .flex_none()
        .h(scaled(stroke::THIN))
        .my(scaled(space::S4))
}

pub(crate) fn title_slot(color: Color) -> Div {
    with_style(div(), text::LABEL_SMALL)
        .flex()
        .flex_none()
        .items_center()
        .h(scaled(height::CONTROL))
        .px(scaled(space::S8))
        .text_color(to_hsla(color))
        .whitespace_nowrap()
}

#[derive(IntoElement)]
pub struct Divider;

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        divider_slot().bg(to_hsla(cx.theme().border.subtle))
    }
}

#[derive(IntoElement)]
pub struct GroupTitle {
    name: SharedString,
    on: Host,
}

impl GroupTitle {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            on: Host::Panel,
        }
    }

    pub fn on(mut self, on: Host) -> Self {
        self.on = on;
        self
    }
}

impl RenderOnce for GroupTitle {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = match self.on {
            Host::Panel => theme.text.weak,
            Host::Chrome => theme.chrome.text_medium,
            Host::Plate => theme.on_accent,
        };
        title_slot(color)
            .id(self.name.clone())
            .role(Role::Heading)
            .aria_label(self.name.clone())
            .child(self.name)
    }
}

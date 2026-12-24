use std::panic::Location;
use std::sync::Arc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Text, Window, div,
};
use rookery_tokens::{Color, TypeStyle};

use crate::appearance::{ThemeExt, to_hsla, with_style};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Truncation {
    Nothing,
    End,
    Middle,
}

#[derive(IntoElement)]
pub struct Label {
    id: Option<ElementId>,
    content: SharedString,
    style: TypeStyle,
    color: Option<Color>,
    truncation: Truncation,
}

impl Label {
    #[track_caller]
    pub fn new(content: impl Into<SharedString>, style: TypeStyle) -> Self {
        let content = content.into();
        let place = ElementId::CodeLocation(*Location::caller());
        Self {
            id: Some(ElementId::NamedChild(Arc::new(place), content.clone())),
            content,
            style,
            color: None,
            truncation: Truncation::Nothing,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn silent(mut self) -> Self {
        self.id = None;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn truncated(mut self) -> Self {
        self.truncation = Truncation::End;
        self
    }

    pub fn truncated_middle(mut self) -> Self {
        self.truncation = Truncation::Middle;
        self
    }
}

impl RenderOnce for Label {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| cx.theme().text.strong);
        let frame = with_style(div(), self.style).text_color(to_hsla(color));
        let frame = match self.truncation {
            Truncation::Nothing => frame,
            Truncation::End => frame.min_w_0().truncate(),
            Truncation::Middle => frame
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle(),
        };
        frame.child(match self.id {
            Some(id) => Text::new(id, self.content),
            None => Text::new_inaccessible(self.content),
        })
    }
}

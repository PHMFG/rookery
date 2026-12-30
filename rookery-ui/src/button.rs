use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{Color, height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, ControlParts};
use crate::control_place::control_focus;
use crate::icon::Icon;
use crate::motion::background::Tones;
use crate::scale::scaled;

pub(crate) type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Primary,
    Secondary,
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Medium,
    Large,
}

impl ButtonSize {
    fn height(self) -> f32 {
        match self {
            Self::Medium => height::CONTROL,
            Self::Large => height::CONTROL_LARGE,
        }
    }
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    emphasis: Emphasis,
    size: ButtonSize,
    icon: Option<Icon>,
    availability: Availability,
    focus: Option<FocusHandle>,
    on_click: Option<OnClick>,
}

struct Colors {
    background: Option<Color>,
    hover: Color,
    peck: Color,
    text: Color,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            emphasis: Emphasis::Secondary,
            size: ButtonSize::Medium,
            icon: None,
            availability: Availability::Enabled,
            focus: None,
            on_click: None,
        }
    }

    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(action));
        self
    }

    fn colors(&self, cx: &App) -> Colors {
        let theme = cx.theme();
        match self.emphasis {
            Emphasis::Primary => Colors {
                background: Some(theme.accent),
                hover: theme.accent_hover,
                peck: theme.accent,
                text: theme.on_accent,
            },
            Emphasis::Secondary => Colors {
                background: Some(theme.background.control),
                hover: theme.background.control_hover,
                peck: theme.background.control,
                text: theme.text.strong,
            },
            Emphasis::Ghost => Colors {
                background: None,
                hover: theme.background.control,
                peck: theme.background.control_hover,
                text: theme.text.strong,
            },
        }
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors(cx);
        let focus = match self.focus {
            Some(focus) => focus,
            None => control_focus(&self.id, window, cx),
        };
        let left_padding = match self.icon {
            Some(_) => space::S8,
            None => space::S12,
        };
        let enabled = self.availability.is_enabled();
        ControlParts::new(self.id, Role::Button, self.label.clone(), radius::CONTROL)
            .tones(Tones {
                rest: colors.background,
                hover: Some(colors.hover),
                peck: Some(colors.peck),
            })
            .build_with_focus(
                with_style(div(), text::LABEL_MEDIUM),
                &self.availability,
                &focus,
                window,
                cx,
            )
            .flex()
            .flex_none()
            .items_center()
            .gap(scaled(space::S4))
            .h(scaled(self.size.height()))
            .pl(scaled(left_padding))
            .pr(scaled(space::S12))
            .rounded(scaled(radius::CONTROL))
            .whitespace_nowrap()
            .text_color(to_hsla(colors.text))
            .children(self.icon.map(|icon| icon.draw(colors.text)))
            .child(self.label)
            .when_some(self.on_click.filter(|_| enabled), |element, action| {
                element.on_click(action)
            })
    }
}

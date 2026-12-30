use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Toggled,
    Window, div,
};
use rookery_tokens::{Color, height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::OnClick;
use crate::control::{Availability, ControlParts, State};
use crate::icon::Icon;
use crate::motion::background::Tones;
use crate::scale::scaled;
use crate::size;

type OnRemove = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct TagChip {
    id: ElementId,
    name: SharedString,
    state: State,
    on_click: Option<OnClick>,
    on_remove: Option<OnRemove>,
}

struct Colors {
    background: Color,
    hover: Color,
    text: Color,
}

impl TagChip {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            state: State::Normal,
            on_click: None,
            on_remove: None,
        }
    }

    pub fn state(mut self, state: State) -> Self {
        self.state = state;
        self
    }

    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(action));
        self
    }

    pub fn on_remove(mut self, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(action));
        self
    }

    fn colors(&self, cx: &App) -> Colors {
        let theme = cx.theme();
        match (self.state, &self.on_remove) {
            (State::Active, _) => Colors {
                background: theme.accent,
                hover: theme.accent_hover,
                text: theme.on_accent,
            },
            (State::Normal, Some(_)) => Colors {
                background: theme.soft,
                hover: theme.soft,
                text: theme.accent_text,
            },
            (State::Normal, None) => Colors {
                background: theme.background.control,
                hover: theme.background.control_hover,
                text: theme.text.strong,
            },
        }
    }
}

impl RenderOnce for TagChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors(cx);
        let right_padding = match self.on_remove {
            Some(_) => space::S2,
            None => space::S8,
        };
        let base = with_style(div(), text::LABEL_SMALL)
            .flex()
            .flex_none()
            .items_center()
            .h(scaled(height::CHIP))
            .pl(scaled(space::S8))
            .pr(scaled(right_padding))
            .gap(scaled(space::S2))
            .rounded(scaled(radius::CELL))
            .text_color(to_hsla(colors.text))
            .whitespace_nowrap();
        let name = self.name.clone();
        let close = self.on_remove.clone().map(|remove| {
            ControlParts::new(
                "close",
                Role::Button,
                format!("Remove {}", self.name),
                radius::CELL,
            )
            .build(div(), &Availability::Enabled, window, cx)
            .flex_none()
            .p(scaled((size::MIN_TARGET - size::SMALL_ICON) / 2.0))
            .m(scaled((size::SMALL_ICON - size::MIN_TARGET) / 2.0))
            .child(Icon::CloseSmall.at_size(size::SMALL_ICON, colors.text))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| remove(window, cx))
        });
        let Some(action) = self.on_click else {
            return base
                .id(self.id)
                .role(Role::Label)
                .aria_label(self.name)
                .bg(to_hsla(colors.background))
                .child(name)
                .children(close)
                .into_any_element();
        };
        let state = self.state;
        ControlParts::new(self.id, Role::Button, self.name, radius::CELL)
            .tones(Tones {
                peck: Some(colors.background),
                ..Tones::default()
            })
            .build(base, &Availability::Enabled, window, cx)
            .aria_toggled(match state {
                State::Active => Toggled::True,
                State::Normal => Toggled::False,
            })
            .bg(to_hsla(colors.background))
            .hover(|element| element.bg(to_hsla(colors.hover)))
            .on_click(action)
            .when_some(self.on_remove, |element, remove| {
                element.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "backspace" | "delete") {
                        remove(window, cx);
                        cx.stop_propagation();
                    }
                })
            })
            .child(name)
            .children(close)
            .into_any_element()
    }
}

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Toggled, Window, div,
};
use rookery_tokens::{Color, height, radius};

use crate::appearance::ThemeExt;
use crate::button::OnClick;
use crate::control::{Availability, ControlParts, Host, State, part};
use crate::icon::Icon;
use crate::motion::background::Tones;
use crate::scale::scaled;
use crate::sparkle::Sparkle;
use crate::tooltip::Tooltip;

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: Icon,
    tooltip: Tooltip,
    name: SharedString,
    on: Host,
    state: Option<State>,
    on_activate: OnActivate,
    availability: Availability,
    on_click: Option<OnClick>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OnActivate {
    Swap,
    Sparkle,
}

struct Colors {
    icon: Color,
    hover: Color,
    active: Color,
    active_icon: Color,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, name: impl Into<SharedString>) -> Self {
        let name = name.into();
        Self {
            id: id.into(),
            icon,
            tooltip: Tooltip::new(name.clone()),
            name,
            on: Host::Panel,
            state: None,
            on_activate: OnActivate::Swap,
            availability: Availability::Enabled,
            on_click: None,
        }
    }

    pub fn on(mut self, on: Host) -> Self {
        self.on = on;
        self
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.tooltip = self.tooltip.shortcut(shortcut);
        self
    }

    pub fn state(mut self, state: State) -> Self {
        self.state = Some(state);
        self
    }

    pub fn sparkle(mut self) -> Self {
        self.on_activate = OnActivate::Sparkle;
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_click(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(action));
        self
    }

    pub(crate) fn only_if(
        mut self,
        can: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_click = self.on_click.take().map(|action| -> OnClick {
            Box::new(move |click, window, cx| {
                if can(click, window, cx) {
                    action(click, window, cx);
                }
            })
        });
        self
    }

    fn colors(&self, cx: &App) -> Colors {
        let theme = cx.theme();
        match self.on {
            Host::Panel => Colors {
                icon: theme.text.strong,
                hover: theme.background.control,
                active: theme.soft,
                active_icon: theme.accent_text,
            },
            Host::Chrome => Colors {
                icon: theme.chrome.text,
                hover: theme.chrome.hover,
                active: theme.chrome.active,
                active_icon: theme.accent_text,
            },
            Host::Plate => Colors {
                icon: theme.on_accent,
                hover: theme.accent_hover,
                active: theme.accent_hover,
                active_icon: theme.on_accent,
            },
        }
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = self.colors(cx);
        let enabled = self.availability.is_enabled();
        let active = self.state == Some(State::Active);
        let sparkle = (self.on_activate == OnActivate::Sparkle).then(|| {
            let state = self.state.unwrap_or_default();
            Sparkle::at(part(&self.id, "sparkle"), state, window, cx)
        });
        let filled = sparkle.map_or(active, |sparkle| sparkle.full);
        let (icon, color) = if filled {
            (self.icon.filled(), colors.active_icon)
        } else {
            (self.icon, colors.icon)
        };
        let theme = cx.theme();
        let tones = if active {
            Tones {
                rest: Some(colors.active),
                hover: None,
                peck: Some(colors.hover),
            }
        } else {
            Tones {
                rest: None,
                hover: Some(colors.hover),
                peck: Some(colors.active),
            }
        };
        ControlParts::new(self.id, Role::Button, self.name, radius::CONTROL)
            .on(self.on)
            .tones(tones)
            .build(div(), &self.availability, window, cx)
            .when_some(self.state, |element, state| {
                element.aria_toggled(match state {
                    State::Active => Toggled::True,
                    State::Normal => Toggled::False,
                })
            })
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(scaled(height::CONTROL))
            .rounded(scaled(radius::CONTROL))
            .child(icon.draw(color))
            .children(
                sparkle.and_then(|sparkle| sparkle.sparks(theme.background.inverse, theme.accent)),
            )
            .when(enabled, |element| {
                element
                    .tooltip_show_delay(Tooltip::delay(cx))
                    .tooltip(self.tooltip.on_hover())
                    .when_some(self.on_click, |element, action| element.on_click(action))
            })
    }
}

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Toggled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::card_frame::Frame;
use crate::control::{Availability, ControlParts, part, with_min_target};
use crate::scale::scaled;
use crate::size;
use crate::switch_track::Track;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchState {
    Off,
    On,
}

impl SwitchState {
    pub fn toggled(self) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On => Self::Off,
        }
    }

    fn to_toggled(self) -> Toggled {
        match self {
            Self::Off => Toggled::False,
            Self::On => Toggled::True,
        }
    }
}

type OnToggle = Box<dyn Fn(SwitchState, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    name: SharedString,
    state: SwitchState,
    availability: Availability,
    on_toggle: Option<OnToggle>,
}

impl Switch {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        state: SwitchState,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            state,
            availability: Availability::Enabled,
            on_toggle: None,
        }
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_toggle(
        mut self,
        action: impl Fn(SwitchState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Box::new(action));
        self
    }
}

fn with_toggle(
    element: Stateful<Div>,
    state: SwitchState,
    availability: &Availability,
    on_toggle: Option<OnToggle>,
) -> Stateful<Div> {
    element.aria_toggled(state.to_toggled()).when_some(
        on_toggle.filter(|_| availability.is_enabled()),
        |element, action| {
            element.on_click(move |_, window, cx| action(state.toggled(), window, cx))
        },
    )
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let track = Track::new(part(&self.id, "track"), self.state);
        let element = ControlParts::new(self.id, Role::Switch, self.name, radius::CONTROL)
            .inset_ring((size::MIN_TARGET - height::CHIP) / 2.0)
            .build(div(), &self.availability, window, cx)
            .flex_none()
            .child(track);
        with_toggle(
            with_min_target(element, height::CHIP),
            self.state,
            &self.availability,
            self.on_toggle,
        )
    }
}

#[derive(IntoElement)]
pub struct SettingRow {
    id: ElementId,
    label: SharedString,
    help: Option<SharedString>,
    state: SwitchState,
    availability: Availability,
    on_toggle: Option<OnToggle>,
}

impl SettingRow {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        state: SwitchState,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            help: None,
            state,
            availability: Availability::Enabled,
            on_toggle: None,
        }
    }

    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_toggle(
        mut self,
        action: impl Fn(SwitchState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Box::new(action));
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let track = Track::new(part(&self.id, "track"), self.state);
        let element = ControlParts::new(self.id, Role::Switch, self.label.clone(), radius::CONTROL)
            .build(div(), &self.availability, window, cx)
            .when_some(self.help.clone(), |element, help| {
                element.aria_description(help)
            })
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(scaled(space::S16))
            .h(scaled(size::SETTING_HEIGHT))
            .rounded(scaled(radius::CONTROL))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        with_style(div(), text::BODY_MEDIUM)
                            .truncate()
                            .text_color(to_hsla(theme.text.strong))
                            .child(self.label),
                    )
                    .children(self.help.map(|help| {
                        with_style(div(), text::LABEL_SMALL)
                            .truncate()
                            .text_color(to_hsla(theme.text.weak))
                            .child(help)
                    })),
            )
            .child(track);
        with_toggle(element, self.state, &self.availability, self.on_toggle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckState {
    Empty,
    Partial,
    Checked,
}

impl CheckState {
    pub fn next(self) -> Self {
        match self {
            Self::Empty | Self::Partial => Self::Checked,
            Self::Checked => Self::Empty,
        }
    }

    fn to_toggled(self) -> Toggled {
        match self {
            Self::Empty => Toggled::False,
            Self::Partial => Toggled::Mixed,
            Self::Checked => Toggled::True,
        }
    }
}

type OnCheck = Box<dyn Fn(CheckState, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    name: SharedString,
    check_state: CheckState,
    availability: Availability,
    on_toggle: Option<OnCheck>,
}

impl Checkbox {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        check_state: CheckState,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            check_state,
            availability: Availability::Enabled,
            on_toggle: None,
        }
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_toggle(
        mut self,
        action: impl Fn(CheckState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Box::new(action));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let check_state = self.check_state;
        let enabled = self.availability.is_enabled();
        let frame = Frame::new(part(&self.id, "box"), check_state);
        let element = ControlParts::new(self.id, Role::CheckBox, self.name, radius::CELL)
            .inset_ring((size::MIN_TARGET - height::CHIP) / 2.0)
            .build(div(), &self.availability, window, cx)
            .flex_none()
            .aria_toggled(check_state.to_toggled())
            .child(frame)
            .when_some(self.on_toggle.filter(|_| enabled), |element, action| {
                element.on_click(move |_, window, cx| action(check_state.next(), window, cx))
            });
        with_min_target(element, height::CHIP)
    }
}

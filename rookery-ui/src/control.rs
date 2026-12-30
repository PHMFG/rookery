use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement, ParentElement, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::Color;

use crate::appearance::{StagePart, ThemeExt, stage_part, to_hsla};
use crate::control_place::control_focus;
use crate::motion::background::{Background, Tones};
use crate::scale::scaled;
use crate::size;
use crate::tooltip::Tooltip;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Host {
    #[default]
    Panel,
    Chrome,
    Plate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Normal,
    Active,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Availability {
    #[default]
    Enabled,
    Disabled(SharedString),
}

impl From<bool> for State {
    fn from(active: bool) -> Self {
        if active { Self::Active } else { Self::Normal }
    }
}

impl Availability {
    pub fn is_enabled(&self) -> bool {
        matches!(self, Self::Enabled)
    }
}

pub(crate) struct ControlParts {
    pub id: ElementId,
    pub role: Role,
    pub name: SharedString,
    pub radius: f32,
    pub on: Host,
    pub ring_inset: f32,
    pub inner_ring: Option<Color>,
    pub tones: Option<Tones>,
}

impl ControlParts {
    pub fn new(
        id: impl Into<ElementId>,
        role: Role,
        name: impl Into<SharedString>,
        radius: f32,
    ) -> Self {
        Self {
            id: id.into(),
            role,
            name: name.into(),
            radius,
            on: Host::Panel,
            ring_inset: 0.0,
            inner_ring: None,
            tones: None,
        }
    }

    pub fn tones(mut self, tones: Tones) -> Self {
        self.tones = Some(tones);
        self
    }

    pub fn inset_ring(mut self, indent: f32) -> Self {
        self.ring_inset = indent;
        self
    }

    pub fn ring_inside(mut self, color: Color) -> Self {
        self.inner_ring = Some(color);
        self
    }

    pub fn on(mut self, on: Host) -> Self {
        self.on = on;
        self
    }

    pub fn build(
        self,
        base: Div,
        availability: &Availability,
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let focus = control_focus(&self.id, window, cx);
        self.build_with_focus(base, availability, &focus, window, cx)
    }

    pub fn build_with_focus(
        self,
        base: Div,
        availability: &Availability,
        focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let background = self.tones.map(|tones| {
            let tones = match availability {
                Availability::Enabled => tones,
                Availability::Disabled(_) => Tones {
                    rest: tones.rest,
                    ..Tones::default()
                },
            };
            Background::new(part(&self.id, "background"), self.radius, tones)
        });
        let element = base
            .relative()
            .children(background)
            .id(self.id)
            .role(self.role)
            .aria_label(self.name);
        match availability {
            Availability::Enabled if stage_part(cx) == Some(StagePart::Ghost) => element,
            Availability::Enabled => {
                element
                    .track_focus(focus)
                    .when(focus_visible(focus, window), |element| {
                        let ring = self.inner_ring.map_or_else(
                            || outline(self.radius, self.on, window, cx),
                            |color| inner_outline(self.radius - self.ring_inset, color),
                        );
                        element.child(div().absolute().inset(scaled(self.ring_inset)).child(ring))
                    })
            }
            Availability::Disabled(reason) => disable(element, reason.clone()),
        }
    }
}

pub(crate) fn disable(element: Stateful<Div>, reason: SharedString) -> Stateful<Div> {
    element
        .opacity(size::DISABLED_OPACITY)
        .aria_description(reason.clone())
        .a11y_synthetic_children(|tree| tree.parent_node().set_disabled())
        .tooltip(Tooltip::new(reason).on_hover())
}

pub(crate) fn with_min_target(element: Stateful<Div>, height: f32) -> Stateful<Div> {
    let leftover = (size::MIN_TARGET - height) / 2.0;
    element.p(scaled(leftover)).m(scaled(-leftover))
}

pub(crate) fn part(id: &ElementId, name: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), name.into())
}

pub(crate) fn focus_visible(focus: &FocusHandle, window: &Window) -> bool {
    focus.is_focused(window) && window.last_input_was_keyboard()
}

pub(crate) fn outline(radius: f32, on: Host, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    match on {
        Host::Panel => ring(radius, ring_color(window, cx)),
        Host::Chrome => inner_outline(radius, theme.chrome.text),
        Host::Plate => inner_outline(radius, theme.on_accent),
    }
}

pub(crate) fn ring_color(window: &Window, cx: &App) -> Color {
    let theme = cx.theme();
    if window.is_window_active() {
        theme.accent_text
    } else {
        theme.border.strong
    }
}

pub(crate) fn ring(radius: f32, color: Color) -> Div {
    let outside = size::RING + size::RING_GAP;
    div()
        .absolute()
        .inset(scaled(-outside))
        .rounded(scaled(radius + outside))
        .border(scaled(size::RING))
        .border_color(to_hsla(color))
}

pub(crate) fn inner_outline(radius: f32, color: Color) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(scaled(radius))
        .border(scaled(size::RING))
        .border_color(to_hsla(color))
}

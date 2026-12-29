use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, Div, ElementId, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Text, Window, div,
};
use rookery_tokens::{Color, Theme, height, neutral, radius, space, stroke, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::OnClick;
use crate::control::{Availability, ControlParts, State, focus_visible, part};
use crate::control_place::control_focus;
use crate::motion::background::{Background, Tones};
use crate::scale::scaled;
use crate::size;
use crate::tooltip::Tooltip;

const TARGET_INSET: f32 = (height::CONTROL - height::CHIP) / 2.0;
const STANDS_OUT: f64 = 3.0;

#[derive(IntoElement)]
pub struct NumberedMark {
    id: ElementId,
    number: usize,
    name: SharedString,
    state: State,
    on_click: Option<OnClick>,
}

struct Colors {
    tones: Tones,
    number: Color,
}

impl NumberedMark {
    pub fn new(id: impl Into<ElementId>, number: usize, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            number,
            name: name.into(),
            state: State::Normal,
            on_click: None,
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
}

fn colors(state: State, theme: &Theme) -> Colors {
    match state {
        State::Normal => Colors {
            tones: Tones {
                rest: Some(theme.accent),
                hover: Some(theme.accent_hover),
                peck: Some(theme.accent),
            },
            number: theme.on_accent,
        },
        State::Active => Colors {
            tones: Tones {
                rest: Some(theme.on_accent),
                hover: None,
                peck: Some(theme.accent),
            },
            number: theme.accent,
        },
    }
}

fn blends_into_an_image(color: Color) -> bool {
    [neutral::N0, neutral::N950]
        .into_iter()
        .any(|extreme| color.contrast(extreme) < STANDS_OUT)
}

fn edge(color: Color) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(scaled(radius::CELL))
        .border(scaled(stroke::THIN))
        .border_color(to_hsla(color))
}

fn plate_behind_the_ring(color: Color) -> Div {
    div()
        .absolute()
        .inset(scaled(TARGET_INSET - size::RING_GAP))
        .rounded(scaled(radius::CELL + size::RING_GAP))
        .bg(to_hsla(color))
}

impl RenderOnce for NumberedMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Colors { tones, number } = colors(self.state, &cx.theme());
        let focus = control_focus(&self.id, window, cx);
        let plate = focus_visible(&focus, window)
            .then(|| plate_behind_the_ring(cx.theme().background.panel));
        let square = with_style(div(), text::LABEL_SMALL)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(scaled(height::CHIP))
            .min_w(scaled(height::CHIP))
            .px(scaled(space::S2))
            .rounded(scaled(radius::CELL))
            .text_color(to_hsla(number))
            .child(Background::new(
                part(&self.id, "background"),
                radius::CELL,
                tones,
            ))
            .children(
                tones
                    .rest
                    .is_some_and(blends_into_an_image)
                    .then(|| edge(number)),
            )
            .child(Text::new_inaccessible(self.number.to_string().into()));
        let spoken = format!("{}, {}", self.number, self.name);
        ControlParts::new(self.id, Role::Button, spoken, radius::CELL)
            .inset_ring(TARGET_INSET)
            .build_with_focus(div(), &Availability::Enabled, &focus, window, cx)
            .aria_expanded(self.state == State::Active)
            .flex_none()
            .p(scaled(TARGET_INSET))
            .when(self.state == State::Normal, |mark| {
                mark.tooltip_show_delay(Tooltip::delay(cx))
                    .tooltip(Tooltip::new(self.name).on_hover())
            })
            .children(plate)
            .child(square)
            .when_some(self.on_click, |mark, action| mark.on_click(action))
    }
}

#[cfg(test)]
mod tests {
    use rookery_tokens::{Brand, ColorMode};

    use super::*;

    #[test]
    fn only_a_mark_close_to_white_or_black_needs_an_edge() {
        for color in [
            neutral::N0,
            neutral::N100,
            neutral::N900,
            Color::hex(0xFFD400),
        ] {
            assert!(blends_into_an_image(color), "{color:?}");
        }
        for color in [Color::hex(0x005DFF), Color::hex(0xD03A2B)] {
            assert!(!blends_into_an_image(color), "{color:?}");
        }
    }

    #[test]
    fn the_number_can_be_read_and_the_open_mark_is_another_color() {
        for mode in [ColorMode::Light, ColorMode::Dark] {
            let theme = Theme::new(&Brand::NEUTRAL, mode);
            let [normal, open] = [State::Normal, State::Active].map(|state| colors(state, &theme));
            for Colors { tones, number } in [&normal, &open] {
                for background in [tones.rest, tones.hover].into_iter().flatten() {
                    assert!(number.contrast(background) >= 4.5, "{mode:?}");
                }
            }
            let backgrounds = normal.tones.rest.zip(open.tones.rest);
            assert!(backgrounds.is_some_and(|(one, other)| one.contrast(other) >= 4.5));
        }
    }
}

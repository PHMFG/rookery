use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{Color, height, neutral, radius, stroke};

use crate::appearance::{ThemeExt, to_hsla};
use crate::color_copy::{CopyFeedback, copy_value, feedback};
use crate::control::{
    Availability, ControlParts, focus_visible, inner_outline, part, with_min_target,
};
use crate::control_place::control_focus;
use crate::motion::background::{Background, Tones};
use crate::scale::scaled;
use crate::size;
use crate::tooltip::Tooltip;

const PALETTE_COLORS: usize = 6;
const ALMOST_BLACK: f64 = 1.35;

fn code(color: Color) -> SharedString {
    format!("#{:06X}", color.rgba() >> 8).into()
}

fn is_almost_black(color: Color) -> bool {
    color.contrast(neutral::N950) < ALMOST_BLACK
}

fn on_color(color: Color) -> Color {
    if color.contrast(neutral::N0) > color.contrast(neutral::N950) {
        neutral::N0
    } else {
        neutral::N950
    }
}

fn with_color(element: Div, color: Color, cx: &App) -> Div {
    element
        .bg(to_hsla(color))
        .when(is_almost_black(color), |element| {
            element
                .border(scaled(stroke::THIN))
                .border_color(to_hsla(cx.theme().border.swatch))
        })
}

fn press_tones(color: Color) -> Tones {
    Tones {
        peck: Some(on_color(color)),
        ..Tones::default()
    }
}

#[derive(IntoElement)]
pub struct ColorSwatch {
    id: ElementId,
    color: Color,
}

impl ColorSwatch {
    pub fn new(id: impl Into<ElementId>, color: Color) -> Self {
        Self {
            id: id.into(),
            color,
        }
    }
}

impl RenderOnce for ColorSwatch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (color, code) = (self.color, code(self.color));
        let copy = CopyFeedback::of(part(&self.id, "copy"), window, cx);
        let feedback = feedback(&copy, color, window, cx);
        let swatch_fill = with_color(div(), color, cx)
            .relative()
            .flex_none()
            .size(scaled(height::CHIP))
            .rounded(scaled(radius::CELL))
            .child(Background::new(
                part(&self.id, "press"),
                radius::CELL,
                press_tones(color),
            ))
            .children(feedback);
        let element =
            ControlParts::new(self.id, Role::Button, format!("Copy {code}"), radius::CELL)
                .inset_ring((size::MIN_TARGET - height::CHIP) / 2.0)
                .build(div(), &Availability::Enabled, window, cx)
                .flex_none()
                .when(!copy.read(cx).done(), |element| {
                    element
                        .tooltip_show_delay(Tooltip::delay(cx))
                        .tooltip(Tooltip::new(code.clone()).on_hover())
                })
                .child(swatch_fill)
                .on_click(move |_, _, cx| copy_value(&copy, &code, cx));
        with_min_target(element, height::CHIP)
    }
}

#[derive(IntoElement)]
pub struct Palette {
    id: ElementId,
    colors: Vec<Color>,
}

impl Palette {
    pub fn new(id: impl Into<ElementId>, colors: impl IntoIterator<Item = Color>) -> Self {
        Self {
            id: id.into(),
            colors: colors.into_iter().take(PALETTE_COLORS).collect(),
        }
    }
}

fn piece(
    index: usize,
    total: usize,
    color: Color,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let id = ElementId::from(("color", index));
    let code = code(color);
    let copy = CopyFeedback::of(part(&id, "copy"), window, cx);
    let feedback = feedback(&copy, color, window, cx);
    let focus = control_focus(&id, window, cx);
    let has_focus = focus_visible(&focus, window);
    let curve = scaled(radius::CONTROL);
    with_color(div(), color, cx)
        .id(id.clone())
        .role(Role::Button)
        .aria_label(format!("Copy {code}"))
        .aria_position_in_set(index + 1)
        .aria_size_of_set(total)
        .track_focus(&focus)
        .relative()
        .flex_1()
        .h_full()
        .when(index == 0, |element| element.rounded_l(curve))
        .when(index + 1 == total, |element| element.rounded_r(curve))
        .when(has_focus, |element| {
            element.child(inner_outline(radius::CELL, on_color(color)))
        })
        .when(!copy.read(cx).done(), |element| {
            element
                .tooltip_show_delay(Tooltip::delay(cx))
                .tooltip(Tooltip::new(code.clone()).on_hover())
        })
        .child(Background::new(part(&id, "press"), 0.0, press_tones(color)))
        .children(feedback)
        .on_click(move |_, _, cx| copy_value(&copy, &code, cx))
}

impl RenderOnce for Palette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let total = self.colors.len();
        window.with_element_namespace(self.id.clone(), |window| {
            let pieces: Vec<_> = self
                .colors
                .into_iter()
                .enumerate()
                .map(|(index, color)| piece(index, total, color, window, cx).into_any_element())
                .collect();
            div()
                .id(self.id)
                .role(Role::Group)
                .aria_label("Palette")
                .flex()
                .w_full()
                .h(scaled(height::CONTROL))
                .children(pieces)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_has_six_characters_and_leaves_out_the_opacity() {
        assert_eq!(code(Color::hex(0x00_5D_FF)), "#005DFF");
        assert_eq!(code(Color::hex(0x0A0A0A).with_opacity(45)), "#0A0A0A");
    }

    #[test]
    fn only_almost_black_gets_an_outline() {
        assert!(is_almost_black(Color::hex(0x000000)) && is_almost_black(Color::hex(0x141414)));
        assert!(!is_almost_black(Color::hex(0x5A3A2A)) && !is_almost_black(Color::hex(0xFFFFFF)));
    }
}

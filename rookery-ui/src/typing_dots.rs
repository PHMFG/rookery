use std::time::Duration;

use gpui::{
    App, Bounds, ElementId, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div, point, size,
};
use rookery_tokens::{Color, cell, curve, duration, height, space, text};

use crate::appearance::ThemeExt;
use crate::control::part;
use crate::label::Label;
use crate::motion::clock::waiting;
use crate::motion::curve::{progress, span};
use crate::motion::painting::paint_plain;
use crate::motion::playback::{beats, lap};
use crate::placeholder_card::{Delay, Patience};
use crate::scale::{UiScale, scaled};

const DOTS: usize = 3;
const SIDE: f32 = 2.0 * cell::MOTION;
const LIFT: f32 = 4.0;
const HALF_JUMP: f32 = 0.45;

fn component_height(index: usize, elapsed: Duration) -> f32 {
    let lap_position = lap(elapsed, duration::WAIT) as f32 / beats(duration::WAIT) as f32;
    let jump_phase = lap_position * DOTS as f32 - index as f32;
    if !(0.0..1.0).contains(&jump_phase) {
        return 0.0;
    }
    let rise = progress(curve::EASE_OUT, span(jump_phase, 0.0, HALF_JUMP));
    let descend = progress(curve::EASE_IN, span(jump_phase, HALF_JUMP, 2.0 * HALF_JUMP));
    ((rise - descend) * LIFT).round()
}

#[derive(IntoElement)]
pub struct TypingDots {
    id: ElementId,
    phrase: SharedString,
    colors: [Color; DOTS],
}

impl TypingDots {
    pub fn new(
        id: impl Into<ElementId>,
        phrase: impl Into<SharedString>,
        colors: [Color; DOTS],
    ) -> Self {
        Self {
            id: id.into(),
            phrase: phrase.into(),
            colors,
        }
    }
}

fn paint(
    area: Bounds<Pixels>,
    colors: [Color; DOTS],
    elapsed: Option<Duration>,
    window: &mut Window,
) {
    let scale = UiScale::of(window);
    for (index, color) in colors.into_iter().enumerate() {
        let shifted_up = elapsed.map_or(0.0, |elapsed| component_height(index, elapsed));
        let origin = point(
            area.left() + scale.draw((SIDE + space::S4) * index as f32),
            area.bottom() - scale.draw(SIDE + shifted_up * cell::MOTION),
        );
        let dot = Bounds::new(origin, size(scale.draw(SIDE), scale.draw(SIDE)));
        paint_plain(dot, 0.0, color, window);
    }
}

impl RenderOnce for TypingDots {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let patience = Delay::of(part(&self.id, "delay"), window, cx);
        let colors = self.colors;
        let width = SIDE * DOTS as f32 + space::S4 * (DOTS - 1) as f32;
        let dots = canvas(
            |_, _, _| (),
            move |area, (), window, cx| {
                let elapsed = waiting(window, cx);
                paint(area, colors, elapsed, window);
            },
        );
        let explains = patience == Patience::Explain;
        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(self.phrase.clone())
            .flex()
            .items_center()
            .gap(scaled(space::S8))
            .h(scaled(height::CONTROL))
            .child(dots.w(scaled(width)).h(scaled(SIDE + LIFT * cell::MOTION)))
            .children(explains.then(|| {
                Label::new(self.phrase, text::BODY_MEDIUM)
                    .silent()
                    .color(cx.theme().text.medium)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heights(beat: u32) -> [f32; DOTS] {
        std::array::from_fn(|index| component_height(index, duration::BEAT * beat))
    }

    #[test]
    fn they_jump_one_after_another() {
        assert_eq!(heights(0), [0.0, 0.0, 0.0]);
        assert!(heights(12)[0] >= LIFT - 1.0 && heights(12)[1] == 0.0);
        assert!(heights(40)[1] >= LIFT - 1.0 && heights(40)[0] == 0.0);
        assert!(heights(68)[2] >= LIFT - 1.0 && heights(68)[1] == 0.0);
    }

    #[test]
    fn they_rise_fast_and_fall_gaining_speed() {
        assert!(heights(4)[0] >= 2.0);
        assert!(heights(18)[0] >= LIFT - 1.0);
        assert_eq!(heights(27)[0], 0.0);
    }
}

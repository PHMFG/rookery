use std::ops::RangeInclusive;
use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, Bounds, ElementId, Entity, Hitbox, HitboxBehavior, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, canvas, div, px, relative,
};
use rookery_tokens::{height, radius};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::{Availability, ControlParts, part};
use crate::layer::{Layer, Placement, suspend};
use crate::scale::{UiScale, scaled};
use crate::tooltip::bubble;
use crate::unfold::Unfold;

const TRACK: f32 = 4.0;
const KNOB: f32 = 12.0;
const STEPS_IN_RANGE: f32 = 100.0;
const LARGE_STEPS: f32 = 10.0;

type OnChange = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type Describe = Rc<dyn Fn(f32) -> String>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Hand {
    #[default]
    Released,
    Dragging,
}

#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    name: SharedString,
    value: f32,
    scale: Scale,
    describe: Describe,
    availability: Availability,
    on_change: Option<OnChange>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    min: f32,
    max: f32,
    step: f32,
}

impl Scale {
    fn snap(self, value: f32) -> f32 {
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    fn fraction(self, value: f32) -> f32 {
        let width = self.max - self.min;
        if width > 0.0 {
            ((value - self.min) / width).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn at_point(self, x: Pixels, area: Bounds<Pixels>, scale: UiScale) -> f32 {
        let route = scale.points(area.size.width) - KNOB;
        let fraction = (scale.points(x - area.left()) - KNOB / 2.0) / route.max(1.0);
        self.snap(self.min + fraction.clamp(0.0, 1.0) * (self.max - self.min))
    }

    fn value_for_key(self, event: &KeyDownEvent, value: f32) -> Option<f32> {
        let keys = &event.keystroke;
        if keys.modifiers.platform || keys.modifiers.control || keys.modifiers.alt {
            return None;
        }
        let step = if keys.modifiers.shift {
            self.step * LARGE_STEPS
        } else {
            self.step
        };
        let new = match keys.key.as_str() {
            "right" | "up" => value + step,
            "left" | "down" => value - step,
            "home" => self.min,
            "end" => self.max,
            _ => return None,
        };
        Some(self.snap(new))
    }
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: f32,
        range: RangeInclusive<f32>,
    ) -> Self {
        let (smallest, largest) = (*range.start(), range.end().max(*range.start()));
        Self {
            id: id.into(),
            name: name.into(),
            value: value.clamp(smallest, largest),
            scale: Scale {
                min: smallest,
                max: largest,
                step: ((largest - smallest) / STEPS_IN_RANGE).max(f32::EPSILON),
            },
            describe: Rc::new(|value| format!("{value:.0}")),
            availability: Availability::Enabled,
            on_change: None,
        }
    }

    pub fn step(mut self, step: f32) -> Self {
        self.scale.step = step.max(f32::EPSILON);
        self
    }

    pub fn describe(mut self, describe: impl Fn(f32) -> String + 'static) -> Self {
        self.describe = Rc::new(describe);
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_change(mut self, action: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

fn follow_hand(
    target: Hitbox,
    hand: &Entity<Hand>,
    scale: Scale,
    action: &OnChange,
    window: &mut Window,
    cx: &App,
) {
    let area = target.bounds;
    let (on_press, held_hand) = (Rc::clone(action), hand.clone());
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        let on_track = event.button == MouseButton::Left && target.is_hovered(window);
        if phase.bubble() && on_track {
            held_hand.update(cx, |hand, cx| {
                *hand = Hand::Dragging;
                cx.notify();
            });
            on_press(
                scale.at_point(event.position.x, area, UiScale::of(window)),
                window,
                cx,
            );
        }
    });
    if *hand.read(cx) == Hand::Released {
        return;
    }
    let on_move = Rc::clone(action);
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
            on_move(
                scale.at_point(event.position.x, area, UiScale::of(window)),
                window,
                cx,
            );
        }
    });
    let release = hand.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase.bubble() {
            release.update(cx, |hand, cx| {
                *hand = Hand::Released;
                cx.notify();
            });
        }
    });
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (value, scale) = (self.value, self.scale);
        let fraction = scale.fraction(value);
        let spoken = SharedString::from((self.describe)(value));
        let hand = window.use_keyed_state(part(&self.id, "hand"), cx, |_, _| Hand::default());
        let dragging = *hand.read(cx) == Hand::Dragging;
        let action = self.on_change.filter(|_| self.availability.is_enabled());
        let track = div()
            .absolute()
            .left_0()
            .right_0()
            .top(scaled((height::CONTROL - TRACK) / 2.0))
            .h(scaled(TRACK))
            .rounded(scaled(radius::CELL))
            .bg(to_hsla(theme.background.control_hover))
            .child(
                div()
                    .h_full()
                    .w(relative(fraction))
                    .rounded(scaled(radius::CELL))
                    .bg(to_hsla(theme.accent_text)),
            );
        let key = div()
            .absolute()
            .top(scaled((height::CONTROL - KNOB) / 2.0))
            .left(relative(fraction))
            .ml(scaled(-KNOB * fraction))
            .size(scaled(KNOB))
            .rounded(scaled(radius::CELL))
            .bg(to_hsla(theme.accent_text))
            .children(dragging.then(|| {
                let tooltip = bubble(spoken.clone(), None, Unfold::ready(), window, cx);
                suspend(tooltip, Placement::Below, Layer::Notice)
            }));
        let from_pointer = action.clone().map(|action| {
            canvas(
                |area, window, _| window.insert_hitbox(area, HitboxBehavior::Normal),
                move |_, target, window, cx| follow_hand(target, &hand, scale, &action, window, cx),
            )
            .absolute()
            .inset(px(0.0))
        });
        ControlParts::new(self.id, Role::Slider, self.name, radius::CONTROL)
            .build(div(), &self.availability, window, cx)
            .aria_value(spoken)
            .aria_numeric_value(f64::from(value))
            .aria_min_numeric_value(f64::from(scale.min))
            .aria_max_numeric_value(f64::from(scale.max))
            .aria_numeric_value_step(f64::from(scale.step))
            .w_full()
            .h(scaled(height::CONTROL))
            .child(track)
            .child(key)
            .children(from_pointer)
            .when_some(action, |element, action| {
                let (add, remove, write) =
                    (Rc::clone(&action), Rc::clone(&action), Rc::clone(&action));
                element
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        add(scale.snap(value + scale.step), window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        remove(scale.snap(value - scale.step), window, cx);
                    })
                    .on_a11y_action(AccessibleAction::SetValue, move |new, window, cx| {
                        if let Some(ActionData::NumericValue(new)) = new {
                            write(scale.snap(*new as f32), window, cx);
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        if let Some(new) = scale.value_for_key(event, value) {
                            if new != value {
                                action(new, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    const SCALE: Scale = Scale {
        min: 120.0,
        max: 320.0,
        step: 10.0,
    };

    #[test]
    fn point_becomes_a_value_snapped_to_the_step() {
        let area = Bounds::new(point(px(50.0), px(0.0)), size(px(212.0), px(28.0)));
        let at = |x: f32| SCALE.at_point(px(x), area, UiScale::default());
        assert_eq!((at(0.0), at(56.0)), (120.0, 120.0));
        assert_eq!(at(156.0), 220.0);
        assert_eq!(at(160.0), 220.0);
        assert_eq!((at(256.0), at(999.0)), (320.0, 320.0));
    }

    #[test]
    fn a_range_of_a_single_value_does_not_break() {
        let scale = Scale {
            min: 5.0,
            max: 5.0,
            step: 1.0,
        };
        assert_eq!((scale.fraction(5.0), scale.snap(9.0)), (0.0, 5.0));
    }
}

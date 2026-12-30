use std::rc::Rc;

use gpui::accesskit::ActionData;
use gpui::prelude::FluentBuilder;
use gpui::{
    AccessibleAction, App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{radius, space};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::{Availability, ControlParts};
use crate::scale::scaled;
use crate::size;

const CELLS: u8 = 5;
const SIDE: f32 = 12.0;

type OnChange = Rc<dyn Fn(u8, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Meter {
    id: ElementId,
    name: SharedString,
    filled: u8,
    on_change: Option<OnChange>,
}

impl Meter {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, filled: u8) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            filled: filled.min(CELLS),
            on_change: None,
        }
    }

    pub fn on_change(mut self, action: impl Fn(u8, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(action));
        self
    }
}

fn value_for_key(key: &str, filled: u8) -> Option<u8> {
    match key {
        "right" | "up" => Some((filled + 1).min(CELLS)),
        "left" | "down" => Some(filled.saturating_sub(1)),
        "home" => Some(0),
        "end" => Some(CELLS),
        number => number.parse().ok().filter(|number| *number <= CELLS),
    }
}

fn from_click(cell: u8, filled: u8) -> u8 {
    if cell == filled { 0 } else { cell }
}

impl RenderOnce for Meter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let filled = self.filled;
        let action = self.on_change;
        let cells = (1..=CELLS).map(|cell| {
            let color = if cell <= filled {
                theme.accent_text
            } else {
                theme.background.control_hover
            };
            div()
                .id(("cell", usize::from(cell)))
                .py(scaled((size::MIN_TARGET - SIDE) / 2.0))
                .pr(scaled(space::S2))
                .child(
                    div()
                        .size(scaled(SIDE))
                        .rounded(scaled(radius::CELL))
                        .bg(to_hsla(color)),
                )
                .when_some(action.clone(), |element, action| {
                    element.on_click(move |_, window, cx| {
                        action(from_click(cell, filled), window, cx);
                    })
                })
        });
        let cells: Vec<_> = cells.collect();
        let base = div().flex().flex_none().children(cells);
        let value = format!("{filled} of {CELLS}");
        let Some(action) = action else {
            return base
                .id(self.id)
                .role(Role::Meter)
                .aria_label(self.name)
                .aria_value(value)
                .aria_numeric_value(f64::from(filled))
                .aria_min_numeric_value(0.0)
                .aria_max_numeric_value(f64::from(CELLS))
                .into_any_element();
        };
        let (add, remove, write) = (Rc::clone(&action), Rc::clone(&action), Rc::clone(&action));
        ControlParts::new(self.id, Role::Slider, self.name, radius::CELL)
            .build(base, &Availability::Enabled, window, cx)
            .aria_value(value)
            .aria_numeric_value(f64::from(filled))
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(f64::from(CELLS))
            .aria_numeric_value_step(1.0)
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                add((filled + 1).min(CELLS), window, cx);
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                remove(filled.saturating_sub(1), window, cx);
            })
            .on_a11y_action(AccessibleAction::SetValue, move |value, window, cx| {
                if let Some(ActionData::NumericValue(value)) = value {
                    let new = value.round().clamp(0.0, f64::from(CELLS));
                    write(new as u8, window, cx);
                }
            })
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                if let Some(new) = value_for_key(&event.keystroke.key, filled) {
                    if new != filled {
                        action(new, window, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_and_numbers_change_the_rating_without_going_past_the_ends() {
        assert_eq!(value_for_key("right", 5), Some(5));
        assert_eq!(value_for_key("left", 0), Some(0));
        assert_eq!(value_for_key("3", 1), Some(3));
        assert_eq!(value_for_key("7", 1), None);
        assert_eq!(
            (value_for_key("home", 3), value_for_key("end", 3)),
            (Some(0), Some(5))
        );
    }

    #[test]
    fn clicking_the_last_filled_cell_clears_the_rating() {
        assert_eq!((from_click(3, 3), from_click(3, 1)), (0, 3));
    }
}

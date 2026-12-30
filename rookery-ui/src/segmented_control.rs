use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Toggled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, ControlParts, part};
use crate::icon::Icon;
use crate::keyboard::{Direction, neighbor};
use crate::motion::background::{Background, Tones};
use crate::motion::leap::Leap;
use crate::scale::scaled;
use crate::size;
use crate::tooltip::Tooltip;

pub(crate) type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

struct Segment {
    name: SharedString,
    icon: Option<Icon>,
}

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    name: SharedString,
    selected: usize,
    options: Vec<Segment>,
    availability: Availability,
    on_choose: Option<OnChoose>,
}

impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            selected,
            options: Vec::new(),
            availability: Availability::Enabled,
            on_choose: None,
        }
    }

    pub fn option(mut self, name: impl Into<SharedString>) -> Self {
        self.options.push(Segment {
            name: name.into(),
            icon: None,
        });
        self
    }

    pub fn option_with_icon(mut self, icon: Icon, name: impl Into<SharedString>) -> Self {
        self.options.push(Segment {
            name: name.into(),
            icon: Some(icon),
        });
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.availability = Availability::Disabled(reason.into());
        self
    }

    pub fn on_choose(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(action));
        self
    }
}

pub(crate) fn with_arrows(
    selected: usize,
    total: usize,
    on_choose: OnChoose,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let direction = match event.keystroke.key.as_str() {
            "left" | "up" => Direction::Previous,
            "right" | "down" => Direction::Next,
            _ => return,
        };
        if let Some(new) = neighbor(Some(selected), direction, total, |_| true) {
            on_choose(new, window, cx);
        }
        cx.stop_propagation();
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let action = self.on_choose.filter(|_| self.availability.is_enabled());
        let total = self.options.len();
        let selected = self.selected;
        let enabled = self.availability.is_enabled();
        let leap = Leap::of(part(&self.id, "leap"), window, cx);
        let options = self.options.into_iter().enumerate().map(|(index, option)| {
            let active = index == selected;
            let color = if active {
                theme.accent_text
            } else {
                theme.text.medium
            };
            let label = match option.icon {
                Some(icon) => icon.draw(color).into_any_element(),
                None => with_style(div(), text::LABEL_SMALL)
                    .text_color(to_hsla(if active { theme.text.strong } else { color }))
                    .whitespace_nowrap()
                    .child(option.name.clone())
                    .into_any_element(),
            };
            let padding = match option.icon {
                Some(_) => space::S4,
                None => space::S8,
            };
            div()
                .id(("option", index))
                .role(Role::RadioButton)
                .aria_label(option.name.clone())
                .aria_toggled(if active {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .aria_position_in_set(index + 1)
                .aria_size_of_set(total)
                .when(active, |element| element.aria_active_descendant())
                .flex()
                .flex_none()
                .items_center()
                .h(scaled(height::CONTROL))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(scaled(height::CONTROL))
                        .h(scaled(height::CHIP))
                        .px(scaled(padding))
                        .relative()
                        .child(leap.measure_option(index))
                        .when(enabled && !active, |element| {
                            element.child(Background::new(
                                ("hover", index).into(),
                                radius::CELL,
                                Tones {
                                    hover: Some(theme.background.control_hover),
                                    ..Tones::default()
                                },
                            ))
                        })
                        .child(div().relative().child(label)),
                )
                .when(option.icon.is_some(), |element| {
                    element
                        .tooltip_show_delay(Tooltip::delay(cx))
                        .tooltip(Tooltip::new(option.name).on_hover())
                })
                .when_some(action.clone(), |element, action| {
                    element.on_click(move |_, window, cx| action(index, window, cx))
                })
        });
        let options: Vec<_> = options.collect();
        let cramped = size::is_cramped(window);
        ControlParts::new(self.id, Role::RadioGroup, self.name, radius::CONTROL)
            .build(div(), &self.availability, window, cx)
            .flex()
            .flex_none()
            .h(scaled(height::CONTROL))
            .px(scaled(space::S4))
            .rounded(scaled(radius::CONTROL))
            .bg(to_hsla(theme.background.control))
            .when(cramped, |options| options.h_auto().flex_wrap().max_w_full())
            .child(leap.mark(selected, radius::CELL, theme.background.panel))
            .children(options)
            .when_some(action, |element, action| {
                element.on_key_down(with_arrows(selected, total, action))
            })
    }
}

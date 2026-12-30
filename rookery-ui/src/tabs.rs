use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, ControlParts, part};
use crate::motion::background::{Background, Tones};
use crate::motion::leap::Leap;
use crate::scale::scaled;
use crate::segmented_control::{OnChoose, with_arrows};
use crate::size;

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    name: SharedString,
    selected: usize,
    tabs: Vec<SharedString>,
    on_choose: Option<OnChoose>,
}

impl Tabs {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: usize) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            selected,
            tabs: Vec::new(),
            on_choose: None,
        }
    }

    pub fn tab(mut self, name: impl Into<SharedString>) -> Self {
        self.tabs.push(name.into());
        self
    }

    pub fn on_choose(mut self, action: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_choose = Some(Rc::new(action));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let total = self.tabs.len();
        let selected = self.selected;
        let action = self.on_choose;
        let leap = Leap::of(part(&self.id, "leap"), window, cx);
        let tabs: Vec<_> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(index, name)| {
                let active = index == selected;
                let (style, color) = if active {
                    (text::LABEL_MEDIUM, theme.text.strong)
                } else {
                    (text::BODY_MEDIUM, theme.text.medium)
                };
                with_style(div(), style)
                    .id(("tab", index))
                    .role(Role::Tab)
                    .aria_label(name.clone())
                    .aria_selected(active)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(total)
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(scaled(height::CONTROL))
                    .px(scaled(space::S12))
                    .relative()
                    .text_color(to_hsla(color))
                    .whitespace_nowrap()
                    .child(leap.measure_option(index))
                    .map(|element| {
                        if active {
                            element.aria_active_descendant()
                        } else {
                            element.child(Background::new(
                                ("hover", index).into(),
                                radius::CONTROL,
                                Tones {
                                    hover: Some(theme.background.inset),
                                    ..Tones::default()
                                },
                            ))
                        }
                    })
                    .child(name)
                    .when_some(action.clone(), |element, action| {
                        element.on_click(move |_, window, cx| action(index, window, cx))
                    })
            })
            .collect();
        ControlParts::new(self.id, Role::TabList, self.name, radius::CONTROL)
            .build(div(), &Availability::Enabled, window, cx)
            .flex()
            .flex_none()
            .gap(scaled(space::S4))
            .rounded(scaled(radius::CONTROL))
            .when(size::is_cramped(window), |tabs| {
                tabs.flex_wrap().max_w_full()
            })
            .child(leap.mark(selected, radius::CONTROL, theme.background.control))
            .children(tabs)
            .when_some(action, |element, action| {
                element.on_key_down(with_arrows(selected, total, action))
            })
    }
}

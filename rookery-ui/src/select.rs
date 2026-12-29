use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::control::{Availability, ControlParts, State};
use crate::icon::Icon;
use crate::keyboard::{Close, Direction, neighbor};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::background::Tones;
use crate::motion::clock::now;
use crate::motion::entrance::fade_in;
use crate::popup_menu::{Scrollable, list_row, scrim, starts_with};
use crate::scale::{UiScale, scaled};
use crate::unfold::{Unfold, surface};
use crate::warning::Warning;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Closed,
    Open { highlight: Option<usize> },
}

pub struct Select {
    name: SharedString,
    placeholder: SharedString,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    list: List,
    warning: Warning,
    unfold: Unfold,
    availability: Availability,
    focus: FocusHandle,
    list_focus: FocusHandle,
}

impl EventEmitter<Chosen> for Select {}

impl Focusable for Select {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Select {
    pub fn new(
        name: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            name: name.into(),
            placeholder: "Choose".into(),
            options: options.into_iter().map(Into::into).collect(),
            chosen: None,
            list: List::Closed,
            warning: Warning::default(),
            unfold: Unfold::ready(),
            availability: Availability::Enabled,
            focus: cx.focus_handle().tab_stop(true),
            list_focus: cx.focus_handle(),
        }
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn chosen(&self) -> Option<usize> {
        self.chosen
    }

    pub fn choose(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.chosen = index.filter(|index| *index < self.options.len());
        cx.notify();
    }

    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.warning.set(error, cx);
        cx.notify();
    }

    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.availability = Availability::Disabled(reason.into());
        self.list = List::Closed;
        cx.notify();
    }

    pub fn enable(&mut self, cx: &mut Context<Self>) {
        self.availability = Availability::Enabled;
        cx.notify();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list = List::Open {
            highlight: self.chosen.or(Some(0)),
        };
        self.unfold = Unfold::from_pointer(window, cx);
        self.list_focus.focus(window, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.list = List::Closed;
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.list {
            List::Closed => self.open(window, cx),
            List::Open { .. } => self.close(window, cx),
        }
    }

    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(Some(index), cx);
        self.close(window, cx);
        cx.emit(Chosen(index));
    }

    fn set_highlight(&mut self, highlight: Option<usize>, cx: &mut Context<Self>) {
        if self.list != (List::Open { highlight }) {
            self.list = List::Open { highlight };
            cx.notify();
        }
    }

    fn press_key_while_closed(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opens = matches!(event.keystroke.key.as_str(), "up" | "down");
        if opens && self.list == List::Closed && !event.keystroke.modifiers.modified() {
            self.open(window, cx);
            cx.stop_propagation();
        }
    }

    fn press_key_while_open(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let List::Open { highlight } = self.list else {
            return;
        };
        if event.keystroke.modifiers.modified() {
            return;
        }
        let total = self.options.len();
        let all = |_| true;
        match event.keystroke.key.as_str() {
            "down" => self.set_highlight(neighbor(highlight, Direction::Next, total, all), cx),
            "up" => self.set_highlight(neighbor(highlight, Direction::Previous, total, all), cx),
            "home" => self.set_highlight(neighbor(None, Direction::Next, total, all), cx),
            "end" => self.set_highlight(neighbor(None, Direction::Previous, total, all), cx),
            "enter" | "space" => {
                if let Some(highlight) = highlight {
                    self.confirm(highlight, window, cx);
                }
            }
            letter => {
                let found = neighbor(highlight, Direction::Next, total, |index| {
                    starts_with(&self.options[index], letter)
                });
                if found.is_some() {
                    self.set_highlight(found, cx);
                }
            }
        }
        cx.stop_propagation();
    }

    fn open_list(
        &self,
        highlight: Option<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let limit = window.viewport_size().height - UiScale::of(window).draw(2.0 * space::S8);
        let (unfold, now) = (self.unfold, now(cx));
        unfold.follow(self.options.len(), window, cx);
        let options: Vec<_> = self
            .options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let chosen = self.chosen == Some(index);
                let color = cx.theme().accent_text;
                let content = div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(scaled(space::S4))
                    .child(if chosen {
                        Icon::Check.draw(color).into_any_element()
                    } else {
                        div()
                            .flex_none()
                            .size(scaled(height::ICON))
                            .into_any_element()
                    })
                    .child(div().flex_1().min_w_0().truncate().child(option.clone()));
                list_row(
                    ("option", index),
                    Role::ListBoxOption,
                    option.clone(),
                    State::from(highlight == Some(index)),
                    cx,
                )
                .aria_selected(chosen)
                .child(fade_in(content, unfold.row_arrival(index, now)))
                .on_mouse_move(cx.listener(move |select, _, _, cx| {
                    select.set_highlight(Some(index), cx);
                }))
                .on_click(cx.listener(move |select, _, window, cx| {
                    select.confirm(index, window, cx);
                }))
                .into_any_element()
            })
            .collect();
        surface(unfold, window, cx)
            .id("list")
            .role(Role::ListBox)
            .aria_label(self.name.clone())
            .track_focus(&self.list_focus)
            .w_full()
            .max_h(limit)
            .on_key_down(cx.listener(Self::press_key_while_open))
            .on_action(cx.listener(|select, _: &Close, window, cx| {
                select.close(window, cx);
            }))
            .child(Scrollable::new("options", options))
    }
}

impl Render for Select {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let chosen = self.chosen.map(|index| self.options[index].clone());
        let color = match chosen {
            Some(_) => theme.text.strong,
            None => theme.text.weak,
        };
        let shown = chosen.clone().unwrap_or_else(|| self.placeholder.clone());
        let is_open = self.list != List::Closed;
        let enabled = self.availability.is_enabled();
        let trigger =
            ControlParts::new("select", Role::ComboBox, self.name.clone(), radius::CONTROL)
                .tones(Tones {
                    rest: Some(theme.background.control),
                    hover: Some(theme.background.control_hover),
                    peck: Some(theme.background.control),
                })
                .build_with_focus(
                    with_style(div(), text::BODY_MEDIUM),
                    &self.availability,
                    &self.focus,
                    window,
                    cx,
                )
                .aria_value(shown.clone())
                .aria_expanded(is_open)
                .when_some(self.warning.phrase(), |trigger, error| {
                    trigger.aria_description(error)
                })
                .flex()
                .items_center()
                .gap(scaled(space::S4))
                .w_full()
                .h(scaled(height::CONTROL))
                .pl(scaled(space::S8))
                .pr(scaled(space::S4))
                .rounded(scaled(radius::CONTROL))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(to_hsla(color))
                        .child(shown),
                )
                .child(Icon::Down.draw(theme.text.medium))
                .when(enabled, |trigger| {
                    trigger
                        .on_key_down(cx.listener(Self::press_key_while_closed))
                        .on_click(cx.listener(|select, _, window, cx| select.toggle(window, cx)))
                });
        let root = div()
            .relative()
            .w_full()
            .child(trigger.children(self.warning.outline(radius::CONTROL)));
        let root = match self.list {
            List::Closed => root,
            List::Open { highlight } => {
                let list = self.open_list(highlight, window, cx);
                let select = cx.entity();
                root.child(scrim(Layer::PopupMenu, move |window, cx| {
                    select.update(cx, |select, cx| select.close(window, cx));
                }))
                .child(suspend(
                    list,
                    Placement::BelowSameWidth,
                    Layer::PopupMenu,
                ))
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(scaled(space::S4))
            .w_full()
            .child(root)
            .children(self.warning.caption(window, cx))
    }
}

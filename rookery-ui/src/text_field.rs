use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window, div,
};
use rookery_tokens::{height, radius, space};

use crate::appearance::{ThemeExt, to_hsla};
use crate::control::{Availability, ring, ring_color};
use crate::editor::{Editor, EditorEvent};
use crate::scale::scaled;
use crate::size;
use crate::tooltip::Tooltip;
use crate::warning::Warning;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldEvent {
    Changed,
    Confirmed,
}

pub struct TextField {
    editor: Entity<Editor>,
    warning: Warning,
    availability: Availability,
    _subscription: Subscription,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl TextField {
    pub fn new(name: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self::with_role(name.into(), Role::TextInput, cx)
    }

    pub(crate) fn with_role(name: SharedString, role: Role, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new(name, role, cx));
        let subscription = cx.subscribe(&editor, |_, _, event, cx| {
            cx.emit(match event {
                EditorEvent::Changed => TextFieldEvent::Changed,
                EditorEvent::Confirmed => TextFieldEvent::Confirmed,
            });
        });
        Self {
            editor,
            warning: Warning::default(),
            availability: Availability::Enabled,
            _subscription: subscription,
        }
    }

    pub(crate) fn editor(&self) -> &Entity<Editor> {
        &self.editor
    }

    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.editor.update(cx, |editor, cx| {
            editor.set_placeholder(placeholder.into(), cx)
        });
        self
    }

    pub fn with_text(self, text: &str, cx: &mut Context<Self>) -> Self {
        self.editor
            .update(cx, |editor, cx| editor.set_text(text, cx));
        self
    }

    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.editor.read(cx).text()
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.set_text(text, cx));
        cx.notify();
    }

    pub fn select_all(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.editor
            .update(cx, |editor, cx| editor.select_all(window, cx));
    }

    pub fn show_error(&mut self, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.editor.update(cx, |editor, cx| {
            editor.set_description(error.clone(), cx);
        });
        self.warning.set(error, cx);
        cx.notify();
    }

    pub fn disable(&mut self, reason: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.set_availability(Availability::Disabled(reason.into()), cx);
    }

    pub fn enable(&mut self, cx: &mut Context<Self>) {
        self.set_availability(Availability::Enabled, cx);
    }

    fn set_availability(&mut self, availability: Availability, cx: &mut Context<Self>) {
        self.editor.update(cx, |editor, cx| {
            editor.set_availability(availability.clone(), cx)
        });
        self.availability = availability;
        cx.notify();
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.editor.read(cx).focus().clone();
        div()
            .flex()
            .flex_col()
            .gap(scaled(space::S4))
            .child(
                frame(&focus, &self.availability, window, cx)
                    .child(self.editor.clone())
                    .children(self.warning.outline(radius::CONTROL)),
            )
            .children(self.warning.caption(window, cx))
    }
}

pub(crate) fn frame(
    focus: &FocusHandle,
    availability: &Availability,
    window: &Window,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let base = div()
        .id("box")
        .relative()
        .flex()
        .items_center()
        .w_full()
        .h(scaled(height::CONTROL))
        .rounded(scaled(radius::CONTROL));
    match availability {
        Availability::Disabled(reason) => base
            .bg(to_hsla(theme.background.control))
            .opacity(size::DISABLED_OPACITY)
            .tooltip(Tooltip::new(reason.clone()).on_hover()),
        Availability::Enabled if focus.is_focused(window) => base
            .bg(to_hsla(theme.background.panel))
            .child(ring(radius::CONTROL, ring_color(window, cx))),
        Availability::Enabled => base
            .bg(to_hsla(theme.background.control))
            .hover(|frame| frame.bg(to_hsla(theme.background.control_hover))),
    }
}

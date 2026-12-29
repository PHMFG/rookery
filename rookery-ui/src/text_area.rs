use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, Role, SharedString, Styled, Subscription, Window, div,
};
use rookery_tokens::{radius, space, text};

use crate::control::Availability;
use crate::editing::Rows;
use crate::editor::{Editor, EditorEvent};
use crate::scale::scaled;
use crate::scroll_bar::ScrollBar;
use crate::text_field::{TextFieldEvent, frame};
use crate::warning::Warning;

const DEFAULT_MIN_ROWS: usize = 3;
const DEFAULT_MAX_ROWS: usize = 12;

pub struct TextArea {
    editor: Entity<Editor>,
    warning: Warning,
    availability: Availability,
    height: (usize, usize),
    _subscription: Subscription,
}

impl EventEmitter<TextFieldEvent> for TextArea {}

impl Focusable for TextArea {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor.focus_handle(cx)
    }
}

impl TextArea {
    pub fn new(name: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let name = name.into();
        let editor =
            cx.new(|cx| Editor::with_rows(name, Role::MultilineTextInput, Rows::Multiple, cx));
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
            height: (DEFAULT_MIN_ROWS, DEFAULT_MAX_ROWS),
            _subscription: subscription,
        }
    }

    pub fn rows(mut self, min: usize, max: usize) -> Self {
        self.height = (min.max(1), max.max(min).max(1));
        self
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

fn text_area_height(rows: usize) -> f32 {
    let style = text::BODY_MEDIUM;
    (style.size * style.line_height).round() * rows as f32 + 2.0 * space::S4
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editor.read(cx);
        let (focus, scroll) = (editor.focus().clone(), editor.scroll().clone());
        let (min, max) = self.height;
        div()
            .flex()
            .flex_col()
            .gap(scaled(space::S4))
            .child(
                frame(&focus, &self.availability, window, cx)
                    .h_auto()
                    .items_stretch()
                    .min_h(scaled(text_area_height(min)))
                    .max_h(scaled(text_area_height(max)))
                    .child(self.editor.clone())
                    .child(ScrollBar::from_handle("scroll", &scroll))
                    .children(self.warning.outline(radius::CONTROL)),
            )
            .children(self.warning.caption(window, cx))
    }
}

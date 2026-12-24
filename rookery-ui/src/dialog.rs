use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px,
};
use rookery_tokens::{radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::{Button, ButtonSize, Emphasis};
use crate::keyboard::{Close, Confirm, FocusNext, FocusPrevious};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::now;
use crate::motion::entrance::{Delayed, fade_in};
use crate::popup_menu::Intent;
use crate::size;
use crate::unfold::{Sheet, Unfold};

const MAX_STEPS: usize = 10_000;
const PARTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAnswer {
    Confirmed,
    Canceled,
}

struct OpenState {
    before: Option<FocusHandle>,
    unfold: Unfold,
}

pub struct Dialog {
    question: SharedString,
    phrase: SharedString,
    confirm: SharedString,
    intent: Intent,
    content: Option<AnyView>,
    first_field: Option<FocusHandle>,
    focus: FocusHandle,
    confirm_focus: FocusHandle,
    cancel_focus: FocusHandle,
    open_state: Option<OpenState>,
}

impl EventEmitter<DialogAnswer> for Dialog {}

impl Focusable for Dialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dialog {
    pub fn new(
        question: impl Into<SharedString>,
        phrase: impl Into<SharedString>,
        confirm: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            question: question.into(),
            phrase: phrase.into(),
            confirm: confirm.into(),
            intent: Intent::Normal,
            content: None,
            first_field: None,
            focus: cx.focus_handle(),
            confirm_focus: cx.focus_handle().tab_stop(true),
            cancel_focus: cx.focus_handle().tab_stop(true),
            open_state: None,
        }
    }

    pub fn intent(mut self, intent: Intent) -> Self {
        self.intent = intent;
        self
    }

    pub fn content(
        mut self,
        content: impl Into<AnyView>,
        first_field: Option<FocusHandle>,
    ) -> Self {
        self.content = Some(content.into());
        self.first_field = first_field;
        self
    }

    pub fn is_open(&self) -> bool {
        self.open_state.is_some()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_state.is_none() {
            self.open_state = Some(OpenState {
                before: window.focused(cx),
                unfold: Unfold::from_pointer(window, cx),
            });
        }
        self.initial_focus().focus(window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open_state.take() else {
            return;
        };
        match open.before {
            Some(before) => before.focus(window, cx),
            None => window.blur(cx),
        }
        cx.notify();
    }

    fn initial_focus(&self) -> FocusHandle {
        match (self.intent, &self.first_field) {
            (Intent::Destructive, _) => self.cancel_focus.clone(),
            (Intent::Normal, Some(field)) => field.clone(),
            (Intent::Normal, None) => self.confirm_focus.clone(),
        }
    }

    fn respond(&mut self, answer: DialogAnswer, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(answer);
    }

    fn confirm_by_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.intent == Intent::Normal {
            self.respond(DialogAnswer::Confirmed, window, cx);
        }
    }

    fn press_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "enter" && self.focus.is_focused(window) {
            self.confirm_by_keyboard(window, cx);
            cx.stop_propagation();
        }
    }

    fn cycle_focus(
        &self,
        step: fn(&mut Window, &mut App),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for _ in 0..MAX_STEPS {
            step(window, cx);
            let inside = window.focused(cx).is_some_and(|focused| {
                focused != self.focus && self.focus.contains(&focused, window)
            });
            if inside {
                return;
            }
        }
        self.focus.focus(window, cx);
    }

    fn buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .justify_end()
            .gap(px(space::S8))
            .child(
                Button::new("cancelar", "Cancelar")
                    .size(ButtonSize::Large)
                    .focus(&self.cancel_focus)
                    .on_click(cx.listener(|dialog, _, window, cx| {
                        dialog.respond(DialogAnswer::Canceled, window, cx);
                    })),
            )
            .child(
                Button::new("confirmar", self.confirm.clone())
                    .size(ButtonSize::Large)
                    .emphasis(Emphasis::Primary)
                    .focus(&self.confirm_focus)
                    .on_click(cx.listener(|dialog, _, window, cx| {
                        dialog.respond(DialogAnswer::Confirmed, window, cx);
                    })),
            )
    }

    fn panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let unfold = self
            .open_state
            .as_ref()
            .map_or(Unfold::ready(), |open| open.unfold);
        unfold.follow(PARTS, window, cx);
        let now = now(cx);
        let arrived = |part| unfold.row_arrival(part, now);
        let buttons = Delayed::new(self.buttons(cx), arrived(2) > 0.0);
        let role = match self.intent {
            Intent::Normal => Role::Dialog,
            Intent::Destructive => Role::AlertDialog,
        };
        unfold
            .open(Sheet::floating(radius::PANEL, cx), cx)
            .id("dialogo")
            .role(role)
            .aria_label(self.question.clone())
            .aria_description(self.phrase.clone())
            .a11y_synthetic_children(|tree| tree.parent_node().set_modal())
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(space::S16))
            .w(px(size::DIALOG_WIDTH))
            .max_w_full()
            .p(px(space::S16))
            .child(fade_in(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::S8))
                    .child(
                        with_style(div(), text::TITLE_MEDIUM)
                            .text_color(to_hsla(theme.text.strong))
                            .child(self.question.clone()),
                    )
                    .child(
                        with_style(div(), text::BODY_MEDIUM)
                            .text_color(to_hsla(theme.text.medium))
                            .child(self.phrase.clone()),
                    ),
                arrived(0),
            ))
            .children(
                self.content
                    .clone()
                    .map(|content| Delayed::new(content, arrived(1) > 0.0)),
            )
            .child(buttons)
    }
}

impl Render for Dialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().absolute();
        let veil_color = cx.theme().background.veil;
        root.when(self.is_open(), |root| {
            let veil = div()
                .occlude()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(space::S16))
                .bg(to_hsla(veil_color))
                .on_any_mouse_down(|_, window, _| window.prevent_default())
                .on_action(cx.listener(|dialog, _: &FocusNext, window, cx| {
                    dialog.cycle_focus(Window::focus_next, window, cx);
                }))
                .on_action(cx.listener(|dialog, _: &FocusPrevious, window, cx| {
                    dialog.cycle_focus(Window::focus_prev, window, cx);
                }))
                .on_action(cx.listener(|dialog, _: &Close, window, cx| {
                    dialog.respond(DialogAnswer::Canceled, window, cx);
                }))
                .on_action(cx.listener(|dialog, _: &Confirm, window, cx| {
                    dialog.confirm_by_keyboard(window, cx);
                }))
                .on_key_down(cx.listener(Self::press_key))
                .child(self.panel(window, cx));
            root.child(suspend(veil, Placement::WholeWindow, Layer::Dialog))
        })
    }
}

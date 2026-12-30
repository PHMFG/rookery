use gpui::prelude::FluentBuilder;
use gpui::{
    AnyView, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div,
};
use rookery_tokens::{radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::button::{Button, ButtonSize, Emphasis};
use crate::keyboard::{Close, Confirm};
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::now;
use crate::motion::entrance::{Delayed, fade_in};
use crate::popup_menu::Intent;
use crate::scale::scaled;
use crate::size;
use crate::unfold::Sheet;
use crate::veil::Veil;

const PARTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogAnswer {
    Confirmed,
    Canceled,
}

pub struct Dialog {
    question: SharedString,
    phrase: SharedString,
    confirm: SharedString,
    intent: Intent,
    content: Option<AnyView>,
    first_field: Option<FocusHandle>,
    confirm_focus: FocusHandle,
    cancel_focus: FocusHandle,
    veil: Veil,
}

impl EventEmitter<DialogAnswer> for Dialog {}

impl Focusable for Dialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.veil.focus().clone()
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
            confirm_focus: cx.focus_handle().tab_stop(true),
            cancel_focus: cx.focus_handle().tab_stop(true),
            veil: Veil::new(cx),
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
        self.veil.is_open()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.initial_focus();
        let when_focus_is_lost = cx.on_focus_lost(window, |dialog, window, cx| {
            dialog.veil.take_focus_back(window, cx);
        });
        self.veil.open(&first, when_focus_is_lost, window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.veil.close(window, cx) {
            cx.notify();
        }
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
        if event.keystroke.key == "enter" && self.veil.focus().is_focused(window) {
            self.confirm_by_keyboard(window, cx);
            cx.stop_propagation();
        }
    }

    fn buttons(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(scaled(space::S8))
            .child(
                Button::new("cancel", "Cancel")
                    .size(ButtonSize::Large)
                    .focus(&self.cancel_focus)
                    .on_click(cx.listener(|dialog, _, window, cx| {
                        dialog.respond(DialogAnswer::Canceled, window, cx);
                    })),
            )
            .child(
                Button::new("confirm", self.confirm.clone())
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
        let unfold = self.veil.unfold();
        unfold.follow(PARTS, window, cx);
        let now = now(cx);
        let arrived = |part| unfold.row_arrival(part, now);
        let buttons = Delayed::new(self.buttons(cx), arrived(2) > 0.0);
        let role = match self.intent {
            Intent::Normal => Role::Dialog,
            Intent::Destructive => Role::AlertDialog,
        };
        unfold
            .open(Sheet::floating(radius::PANEL, cx), window, cx)
            .id("dialog")
            .role(role)
            .aria_label(self.question.clone())
            .aria_description(self.phrase.clone())
            .a11y_synthetic_children(|tree| tree.parent_node().set_modal())
            .track_focus(self.veil.focus())
            .flex()
            .flex_col()
            .gap(scaled(space::S16))
            .w(scaled(size::DIALOG_WIDTH))
            .max_w_full()
            .p(scaled(space::S16))
            .child(fade_in(
                div()
                    .flex()
                    .flex_col()
                    .gap(scaled(space::S8))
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
        div().absolute().when(self.is_open(), |root| {
            let veil = self
                .veil
                .cover(cx)
                .child(self.panel(window, cx))
                .on_action(cx.listener(|dialog, _: &Close, window, cx| {
                    dialog.respond(DialogAnswer::Canceled, window, cx);
                }))
                .on_action(cx.listener(|dialog, _: &Confirm, window, cx| {
                    dialog.confirm_by_keyboard(window, cx);
                }))
                .on_key_down(cx.listener(Self::press_key));
            root.child(suspend(veil, Placement::WholeWindow, Layer::Dialog))
        })
    }
}

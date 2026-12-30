use gpui::prelude::FluentBuilder;
use gpui::{
    AbsoluteLength, AnyView, App, Context, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};
use rookery_tokens::{radius, space};

use crate::keyboard::Close;
use crate::layer::{Layer, Placement, suspend};
use crate::motion::clock::now;
use crate::motion::entrance::Delayed;
use crate::scale::scaled;
use crate::unfold::Sheet;
use crate::veil::Veil;

const PARTS: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModalClosed;

pub struct Modal {
    name: SharedString,
    width: AbsoluteLength,
    height: Option<AbsoluteLength>,
    content: AnyView,
    first_focus: Option<FocusHandle>,
    veil: Veil,
}

impl EventEmitter<ModalClosed> for Modal {}

impl Focusable for Modal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.veil.focus().clone()
    }
}

impl Modal {
    pub fn new(
        name: impl Into<SharedString>,
        width: impl Into<AbsoluteLength>,
        content: impl Into<AnyView>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            name: name.into(),
            width: width.into(),
            height: None,
            content: content.into(),
            first_focus: None,
            veil: Veil::new(cx),
        }
    }

    pub fn height(mut self, height: impl Into<AbsoluteLength>) -> Self {
        self.height = Some(height.into());
        self
    }

    pub fn first_focus(mut self, focus: &FocusHandle) -> Self {
        self.first_focus = Some(focus.clone());
        self
    }

    pub fn is_open(&self) -> bool {
        self.veil.is_open()
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.first_focus.as_ref().unwrap_or(self.veil.focus());
        let when_focus_is_lost = cx.on_focus_lost(window, |modal, window, cx| {
            modal.veil.take_focus_back(window, cx);
        });
        self.veil
            .open(&first.clone(), when_focus_is_lost, window, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.veil.close(window, cx) {
            cx.emit(ModalClosed);
            cx.notify();
        }
    }

    fn panel(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unfold = self.veil.unfold();
        unfold.follow(PARTS, window, cx);
        let arrived = unfold.row_arrival(0, now(cx)) > 0.0;
        unfold
            .open(Sheet::floating(radius::PANEL, cx), window, cx)
            .id("modal")
            .role(Role::Dialog)
            .aria_label(self.name.clone())
            .a11y_synthetic_children(|tree| tree.parent_node().set_modal())
            .track_focus(self.veil.focus())
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .flex()
            .flex_col()
            .w(self.width)
            .max_w_full()
            .when_some(self.height, |panel, height| panel.h(height))
            .max_h_full()
            .p(scaled(space::S16))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow(1.0)
                    .min_h_0()
                    .child(Delayed::new(self.content.clone(), arrived)),
            )
    }
}

impl Render for Modal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().absolute().when(self.is_open(), |root| {
            let veil = self
                .veil
                .cover(cx)
                .child(self.panel(window, cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|modal, _, window, cx| modal.close(window, cx)),
                )
                .on_action(cx.listener(|modal, _: &Close, window, cx| modal.close(window, cx)));
            root.child(suspend(veil, Placement::WholeWindow, Layer::Dialog))
        })
    }
}

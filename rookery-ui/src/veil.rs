use gpui::{App, Div, FocusHandle, InteractiveElement, Styled, Subscription, Window, div};
use rookery_tokens::space;

use crate::appearance::{ThemeExt, to_hsla};
use crate::keyboard::{FocusNext, FocusPrevious};
use crate::scale::scaled;
use crate::unfold::Unfold;

const MAX_STEPS: usize = 10_000;

struct Open {
    before: Option<FocusHandle>,
    unfold: Unfold,
    _when_focus_is_lost: Subscription,
}

pub(crate) struct Veil {
    focus: FocusHandle,
    open: Option<Open>,
}

impl Veil {
    pub fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle(),
            open: None,
        }
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn unfold(&self) -> Unfold {
        self.open
            .as_ref()
            .map_or(Unfold::ready(), |open| open.unfold)
    }

    pub fn open(
        &mut self,
        first: &FocusHandle,
        when_focus_is_lost: Subscription,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.open.is_none() {
            self.open = Some(Open {
                before: window.focused(cx),
                unfold: Unfold::from_pointer(window, cx),
                _when_focus_is_lost: when_focus_is_lost,
            });
        }
        first.focus(window, cx);
    }

    pub fn take_focus_back(&self, window: &mut Window, cx: &mut App) {
        if !self.focus.is_rendered(window) {
            return;
        }
        let closest = window
            .focus_lost_restore_target(cx)
            .filter(|target| self.focus.contains(target, window));
        closest.as_ref().unwrap_or(&self.focus).focus(window, cx);
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut App) -> bool {
        let Some(open) = self.open.take() else {
            return false;
        };
        match open.before {
            Some(before) => before.focus(window, cx),
            None => window.blur(cx),
        }
        true
    }

    pub fn cover(&self, cx: &App) -> Div {
        let (next, previous) = (self.focus.clone(), self.focus.clone());
        div()
            .occlude()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(scaled(space::S16))
            .bg(to_hsla(cx.theme().background.veil))
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .on_action(move |_: &FocusNext, window, cx| {
                move_inside(&next, Window::focus_next, window, cx);
            })
            .on_action(move |_: &FocusPrevious, window, cx| {
                move_inside(&previous, Window::focus_prev, window, cx);
            })
    }
}

fn move_inside(
    panel: &FocusHandle,
    step: fn(&mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    for _ in 0..MAX_STEPS {
        step(window, cx);
        let inside = window
            .focused(cx)
            .is_some_and(|focused| focused != *panel && panel.contains(&focused, window));
        if inside {
            return;
        }
    }
    panel.focus(window, cx);
}

use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Div, Global, IntoElement, ParentElement, Render,
    SharedString, Styled, Window, div,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ThemeExt, to_hsla, with_style};
use crate::motion::clock::now;
use crate::motion::entrance::fade_in;
use crate::scale::{UiScale, scaled};
use crate::size;
use crate::unfold::{Sheet, Unfold};

#[derive(Clone, Debug, PartialEq)]
pub struct Tooltip {
    name: SharedString,
    shortcut: Option<SharedString>,
    unfold: Unfold,
}

struct AnotherJustClosed;

impl Global for AnotherJustClosed {}

impl Tooltip {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            shortcut: None,
            unfold: Unfold::ready(),
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn on_hover(self) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        move |window, cx| {
            let unfold = Unfold::from_pointer(window, cx);
            let tooltip = cx.new(|_| Self {
                unfold,
                ..self.clone()
            });
            cx.observe_release(&tooltip, |_, cx| note_closing(cx))
                .detach();
            tooltip.into()
        }
    }

    pub fn delay(cx: &App) -> Duration {
        if cx.has_global::<AnotherJustClosed>() {
            Duration::ZERO
        } else {
            size::TOOLTIP_DELAY
        }
    }
}

fn note_closing(cx: &mut App) {
    cx.set_global(AnotherJustClosed);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(size::TOOLTIP_DELAY).await;
        cx.update(|cx| {
            if cx.has_global::<AnotherJustClosed>() {
                cx.remove_global::<AnotherJustClosed>();
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.unfold.follow(1, window, cx);
        bubble(
            self.name.clone(),
            self.shortcut.clone(),
            self.unfold,
            window,
            cx,
        )
    }
}

pub(crate) fn bubble(
    name: SharedString,
    shortcut: Option<SharedString>,
    unfold: Unfold,
    window: &Window,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let sheet = Sheet {
        radius: radius::CONTROL,
        background: theme.background.inverse,
        border: None,
    };
    let content = with_style(div(), text::LABEL_SMALL)
        .flex()
        .min_w_0()
        .items_center()
        .gap(scaled(space::S8))
        .text_color(to_hsla(theme.text.inverse))
        .child(div().min_w_0().child(name))
        .children(shortcut.map(|shortcut| div().flex_none().child(shortcut)));
    unfold
        .open(sheet, window, cx)
        .flex()
        .items_center()
        .min_h(scaled(height::CONTROL))
        .max_w(window.viewport_size().width - UiScale::of(window).draw(2.0 * space::S8))
        .px(scaled(space::S8))
        .py(scaled(space::S4))
        .child(fade_in(content, unfold.row_arrival(0, now(cx))))
}

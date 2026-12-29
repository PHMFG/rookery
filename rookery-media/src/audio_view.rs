use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, px, svg,
};
use rookery_tokens::{radius, space, text};
use rookery_ui::{Icon, Label, ThemeExt, to_hsla};

use crate::failed::failed;
use crate::focus::ring;
use crate::{PlaybackBar, Player, keys};

type Cover = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

const WIDEST: f32 = 480.0;
const DRAWING: f32 = 80.0;
const BARS: &[u8] = include_bytes!("../../rookery-ui/icons/audio.svg");

pub struct AudioView {
    player: Entity<Player>,
    bar: Entity<PlaybackBar>,
    name: SharedString,
    cover: Option<Cover>,
    focus: FocusHandle,
}

impl Focusable for AudioView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AudioView {
    pub fn new(
        name: impl Into<SharedString>,
        player: Entity<Player>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&player, |_, _, cx| cx.notify()).detach();
        Self {
            bar: cx.new(|cx| PlaybackBar::new(player.clone(), cx)),
            player,
            name: name.into(),
            cover: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    pub fn cover<E: IntoElement>(
        mut self,
        cover: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.cover = Some(Rc::new(move |window, cx| {
            cover(window, cx).into_any_element()
        }));
        self
    }
}

impl Render for AudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let player = self.player.read(cx);
        let state = if player.is_playing() {
            "playing"
        } else {
            "paused"
        };
        let content = if player.failure().is_some() {
            failed(Icon::Audio, "This sound can't play").into_any_element()
        } else {
            self.sound(window, cx).into_any_element()
        };
        let on_key = self.player.clone();
        div()
            .id("audio")
            .role(Role::Audio)
            .aria_label(self.name.clone())
            .aria_value(state)
            .aria_keyshortcuts(keys::SHORTCUTS)
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .on_key_down(move |event, _, cx| {
                on_key.update(cx, |player, cx| keys::press(player, event, cx));
            })
            .child(content)
            .children(ring(&self.focus, radius::CONTROL, window, cx))
    }
}

impl AudioView {
    fn sound(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color = to_hsla(cx.theme().text.medium);
        let cover = self.cover.clone().map(|cover| cover(window, cx));
        let drawing = cover.is_none();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::S16))
            .children(cover)
            .when(drawing, |element| {
                element.child(svg().data(BARS).size(px(DRAWING)).text_color(color))
            })
            .child(
                div()
                    .max_w_full()
                    .child(Label::new(self.name.clone(), text::TITLE_SMALL).truncated_middle()),
            )
            .child(div().w_full().max_w(px(WIDEST)).child(self.bar.clone()))
    }
}

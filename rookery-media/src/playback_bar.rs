use std::time::Duration;

use gpui::{
    Context, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent,
    ParentElement, Render, SharedString, Styled, Window, div,
};
use rookery_tokens::{space, text};
use rookery_ui::{Icon, IconButton, Label, Slider, ThemeExt, scaled};

use crate::clock::clock;
use crate::{Player, keys};

const SOUND: Icon = Icon::Custom(include_bytes!("../icons/sound.svg"));
const MUTED: Icon = Icon::Custom(include_bytes!("../icons/muted.svg"));
const WIDEST_DIGIT: f32 = 8.0;
const HALF_A_SECOND: Duration = Duration::from_millis(500);
const ONE_MINUTE: Duration = Duration::from_secs(60);

pub struct PlaybackBar {
    player: Entity<Player>,
}

impl PlaybackBar {
    pub fn new(player: Entity<Player>, cx: &mut Context<Self>) -> Self {
        cx.observe(&player, |_, _, cx| cx.notify()).detach();
        cx.on_release(|bar, cx| bar.player.update(cx, Player::let_go))
            .detach();
        Self { player }
    }

    fn play_button(&self, cx: &Context<Self>) -> IconButton {
        let player = self.player.read(cx);
        let (icon, name) = if player.is_playing() {
            (Icon::Pause, "Pause")
        } else {
            (Icon::Play, "Play")
        };
        let button = IconButton::new("play", icon, name).shortcut("Space");
        match unavailable(player) {
            Some(reason) => button.disabled(reason),
            None => {
                let player = self.player.clone();
                button.on_click(move |_, _, cx| player.update(cx, Player::toggle))
            }
        }
    }

    fn time_slider(&self, cx: &Context<Self>) -> Slider {
        let player = self.player.read(cx);
        let duration = player.duration();
        let slider = Slider::new(
            "time",
            "Time",
            player.position().as_secs_f32(),
            0.0..=duration.as_secs_f32(),
        )
        .step(step(duration))
        .describe(|seconds| clock(Duration::from_secs_f32(seconds)));
        match unavailable(player) {
            Some(reason) => slider.disabled(reason),
            None => {
                let player = self.player.clone();
                slider.on_change(move |seconds, _, cx| {
                    let to = Duration::from_secs_f32(seconds);
                    player.update(cx, |player, cx| player.scrub(to, cx));
                })
            }
        }
    }

    fn time_under_the_hand(&self, cx: &Context<Self>) -> impl IntoElement {
        let on_key = self.player.clone();
        div()
            .flex_1()
            .min_w_0()
            .on_key_down(move |event, _, cx| {
                on_key.update(cx, |player, cx| keys::press(player, event, cx));
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::hold))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::let_go))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::let_go))
            .child(self.time_slider(cx))
    }

    fn hold(&mut self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.player.update(cx, Player::hold);
    }

    fn let_go(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.player.update(cx, Player::let_go);
    }

    fn sound_button(&self, cx: &Context<Self>) -> Option<IconButton> {
        let player = self.player.read(cx);
        let muted = player.is_muted();
        let (icon, name) = if muted {
            (MUTED, "Turn sound on")
        } else {
            (SOUND, "Mute")
        };
        let target = self.player.clone();
        player.has_sound().then(|| {
            IconButton::new("sound", icon, name).on_click(move |_, _, cx| {
                target.update(cx, |player, cx| player.set_muted(!muted, cx));
            })
        })
    }

    fn time(&self, cx: &Context<Self>) -> impl IntoElement {
        let player = self.player.read(cx);
        let duration = clock(player.duration() + HALF_A_SECOND);
        let widest = 2.0 * duration.len() as f32 + 3.0;
        let shown = format!("{} / {duration}", clock(player.position()));
        div()
            .flex()
            .flex_none()
            .justify_end()
            .min_w(scaled(widest * WIDEST_DIGIT))
            .child(Label::new(shown, text::LABEL_SMALL).color(cx.theme().text.medium))
    }
}

impl Render for PlaybackBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_buttons = self.player.clone();
        div()
            .id("playback")
            .flex()
            .items_center()
            .w_full()
            .gap(scaled(space::S8))
            .on_key_down(move |event, _, cx| {
                on_buttons.update(cx, |player, cx| keys::press_letter(player, event, cx));
            })
            .child(self.play_button(cx))
            .child(self.time_under_the_hand(cx))
            .child(self.time(cx))
            .children(self.sound_button(cx))
    }
}

fn unavailable(player: &Player) -> Option<SharedString> {
    if player.is_open() {
        None
    } else if player.failure().is_some() {
        Some("This file can't play".into())
    } else {
        Some("Nothing is open yet".into())
    }
}

fn step(duration: Duration) -> f32 {
    if duration < ONE_MINUTE { 0.1 } else { 1.0 }
}

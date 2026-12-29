use std::path::PathBuf;

use gpui::{
    AnyView, App, AppContext, Context, Entity, IntoElement, ParentElement, QuitMode, Render,
    Styled, Window, WindowOptions, div, px,
};
use rookery_media::{AudioView, PlaybackBar, Player, PlayerEvent, VideoView};
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{Stage, ThemeExt, init, to_hsla};

struct Screen {
    name: String,
    content: Option<AnyView>,
    bar: Option<Entity<PlaybackBar>>,
}

impl Screen {
    fn new(path: PathBuf, cx: &mut Context<Self>) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let player = cx.new(Player::new);
        cx.subscribe(&player, Self::hear).detach();
        player.update(cx, |player, cx| player.open(path, cx));
        Self {
            name,
            content: None,
            bar: None,
        }
    }

    fn hear(&mut self, player: Entity<Player>, event: &PlayerEvent, cx: &mut Context<Self>) {
        let name = self.name.clone();
        let has_picture = player.read(cx).dimensions().is_some();
        match event {
            PlayerEvent::Ended => return,
            PlayerEvent::Opened if !has_picture => {
                self.content = Some(cx.new(|cx| AudioView::new(name, player, cx)).into());
            }
            PlayerEvent::Opened | PlayerEvent::Failed(_) => {
                self.bar = Some(cx.new(|cx| PlaybackBar::new(player.clone(), cx)));
                self.content = Some(cx.new(|cx| VideoView::new(name, player, cx)).into());
            }
        }
        cx.notify();
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(space::S8))
            .p(px(space::S16))
            .bg(to_hsla(cx.theme().background.panel))
            .child(div().flex_1().min_h_0().children(self.content.clone()))
            .children(self.bar.clone())
    }
}

fn open(path: PathBuf, cx: &mut App) {
    if let Err(error) = init(cx, Brand::NEUTRAL, ColorMode::Dark) {
        eprintln!("{error}");
        return cx.quit();
    }
    cx.open_window(WindowOptions::default(), |window, cx| {
        let screen = cx.new(|cx| Screen::new(path, cx));
        cx.new(|cx| Stage::new(screen, window, cx))
    })
    .detach();
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        return eprintln!("usage: player FILE");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(path.into(), cx));
}

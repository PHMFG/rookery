use std::path::PathBuf;

use gpui::{
    App, AppContext, Context, Entity, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery_media::{ModelSource, ModelViewer};
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{Stage, ThemeExt, init, scaled, to_hsla};

struct Screen {
    viewer: Entity<ModelViewer>,
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(scaled(space::S16))
            .bg(to_hsla(cx.theme().background.panel))
            .child(self.viewer.clone())
    }
}

fn source(path: PathBuf) -> ModelSource {
    let is_model = path
        .extension()
        .is_some_and(|extension| extension == "glb" || extension == "gltf");
    if is_model {
        ModelSource::Model(path)
    } else {
        ModelSource::Texture(path)
    }
}

fn open(path: PathBuf, cx: &mut App) {
    if let Err(failure) = init(cx, Brand::NEUTRAL, ColorMode::Light) {
        eprintln!("{failure}");
        return cx.quit();
    }
    cx.open_window(WindowOptions::default(), |window, cx| {
        let viewer = cx.new(|cx| ModelViewer::new("The model", source(path), cx));
        let screen = cx.new(|_| Screen { viewer });
        cx.new(|cx| Stage::new(screen, window, cx))
    })
    .detach();
}

fn main() {
    let Some(path) = std::env::args().nth(1) else {
        return eprintln!("usage: model FILE");
    };
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| open(path.into(), cx));
}

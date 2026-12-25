use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Appearance, Backdrop, EmptyState, Icon, Stage, follow_system, init, set_appearance,
};

struct Screen;

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Backdrop::new(|theme| theme.background.panel))
            .child(EmptyState::new(
                Icon::Import,
                "Nothing here yet",
                "Drop a file.",
            ))
    }
}

pub fn open(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("the fonts come with the package");
    set_appearance(cx, Appearance::System);
    let opening = cx.open_window(WindowOptions::default(), |window, cx| {
        follow_system(window, cx);
        let screen = cx.new(|_| Screen);
        cx.new(|cx| Stage::new(screen, window, cx))
    });
    cx.spawn(async move |cx| {
        let opened = opening.await;
        cx.update(|cx| match opened {
            Ok(_) => cx.activate(true),
            Err(error) => {
                eprintln!("{error}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(open);
}

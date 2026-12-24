use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Appearance, Backdrop, EmptyState, Icon, Stage, follow_system, init, set_appearance,
};

struct Tela;

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Backdrop::new(|tema| tema.background.panel))
            .child(EmptyState::new(
                Icon::Import,
                "Nada aqui ainda",
                "Solte um arquivo.",
            ))
    }
}

pub fn abrir(cx: &mut App) {
    init(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    set_appearance(cx, Appearance::System);
    let abertura = cx.open_window(WindowOptions::default(), |janela, cx| {
        follow_system(janela, cx);
        let tela = cx.new(|_| Tela);
        cx.new(|cx| Stage::new(tela, janela, cx))
    });
    cx.spawn(async move |cx| {
        let aberta = abertura.await;
        cx.update(|cx| match aberta {
            Ok(_) => cx.activate(true),
            Err(erro) => {
                eprintln!("{erro}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn main() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(abrir);
}

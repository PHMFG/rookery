use gpui::{
    App, AppContext, Context, IntoElement, ParentElement, QuitMode, Render, Styled, Window,
    WindowOptions, div,
};
use rookery::tokens::{Brand, ColorMode};
use rookery::ui::{
    Aspecto, Chao, Icone, Palco, Vazio, acompanhar_sistema, iniciar, trocar_aspecto,
};

struct Tela;

impl Render for Tela {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .justify_center()
            .child(Chao::novo(|tema| tema.background.panel))
            .child(Vazio::novo(
                Icone::Importar,
                "Nada aqui ainda",
                "Solte um arquivo.",
            ))
    }
}

pub fn abrir(cx: &mut App) {
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    trocar_aspecto(cx, Aspecto::DoSistema);
    let abertura = cx.open_window(WindowOptions::default(), |janela, cx| {
        acompanhar_sistema(janela, cx);
        let tela = cx.new(|_| Tela);
        cx.new(|cx| Palco::novo(tela, janela, cx))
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

use std::time::Duration;

use gpui::{
    App, AppContext, AsyncApp, Context, IntoElement, Render, Window, WindowAppearance,
    WindowOptions, WindowingRequest, div,
};
use rookery_tokens::{Brand, ColorMode};
use rookery_ui::{Aspecto, ComTema, acompanhar_sistema, iniciar, trocar_aspecto, trocar_modo};

const PEDIDO: &str = "--conferir";
const ATE_O_MACOS_AVISAR: Duration = Duration::from_millis(200);

struct Nada;

impl Render for Nada {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn main() {
    if std::env::args().any(|argumento| argumento == PEDIDO) {
        return conferir();
    }
    println!("para conferir o tema do sistema: cargo test -p galeria --test theme -- {PEDIDO}");
}

fn conferir() {
    gpui_platform::application()
        .with_windowing(WindowingRequest::Headless)
        .run(|cx: &mut App| {
            conferir_quem_nao_escolhe_um_aspecto(cx);
            trocar_aspecto(cx, Aspecto::DoSistema);
            cx.spawn(async move |cx| {
                acompanhar(cx).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
        });
}

fn conferir_quem_nao_escolhe_um_aspecto(cx: &mut App) {
    let do_mac = cx.window_appearance();
    iniciar(cx, Brand::NEUTRAL, ColorMode::Light).expect("as fontes vêm no pacote");
    assert_eq!(cx.window_appearance(), do_mac, "iniciar");
    for modo in [ColorMode::Dark, ColorMode::Light] {
        trocar_modo(cx, modo);
        assert_eq!(cx.window_appearance(), do_mac, "trocar_modo com {modo:?}");
    }
    println!("sem escolher um aspecto, a janela continua com a aparência do macOS");
}

async fn acompanhar(cx: &mut AsyncApp) {
    let escondida = WindowOptions {
        focus: false,
        show: false,
        ..WindowOptions::default()
    };
    let do_mac = cx.update(|cx| modo(cx));
    println!("o macOS está em {do_mac:?}");
    let janela = cx
        .update(|cx| {
            cx.open_window(escondida, |janela, cx| {
                acompanhar_sistema(janela, cx);
                cx.new(|_| Nada)
            })
        })
        .await
        .expect("a janela escondida abre");
    conferido("a janela abriu", do_mac, cx);
    for aparencia in [
        WindowAppearance::Dark,
        WindowAppearance::Light,
        WindowAppearance::Dark,
    ] {
        muda_o_sistema(aparencia, cx).await;
        let esperado = match aparencia {
            WindowAppearance::Dark => ColorMode::Dark,
            _ => ColorMode::Light,
        };
        conferido("o macOS trocou", esperado, cx);
    }
    janela
        .update(cx, |_, _, cx| trocar_modo(cx, ColorMode::Dark))
        .expect("a janela continua aberta");
    muda_o_sistema(WindowAppearance::Light, cx).await;
    conferido("o macOS trocou, com o modo fixo", ColorMode::Dark, cx);
    janela
        .update(cx, |_, _, cx| trocar_aspecto(cx, Aspecto::DoSistema))
        .expect("a janela continua aberta");
    conferido("de volta ao do sistema, na hora", do_mac, cx);
    cx.background_executor().timer(ATE_O_MACOS_AVISAR).await;
    conferido("de volta ao do sistema, depois do aviso", do_mac, cx);
}

async fn muda_o_sistema(aparencia: WindowAppearance, cx: &mut AsyncApp) {
    cx.update(|cx| cx.set_window_appearance(Some(aparencia)));
    cx.background_executor().timer(ATE_O_MACOS_AVISAR).await;
}

fn modo(cx: &App) -> ColorMode {
    cx.tema().mode
}

fn conferido(quando: &str, esperado: ColorMode, cx: &mut AsyncApp) {
    let atual = cx.update(|cx| modo(cx));
    assert_eq!(atual, esperado, "{quando}");
    println!("{quando}: {atual:?}");
}

#[path = "../../../rookery/examples/album.rs"]
#[expect(dead_code, reason = "o retrato monta a tela sem passar pelo main")]
mod album;
mod badges;
#[path = "../../src/components/mod.rs"]
mod components;
mod documentation;
mod files;
#[path = "../../src/image_page.rs"]
mod image_page;
mod image_viewer;
#[path = "../../src/motions/mod.rs"]
mod motions;
mod stopwatch;
mod strips;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Entity, Focusable, HeadlessAppContext, IntoElement,
    Keystroke, MouseMoveEvent, ParentElement, Pixels, PlatformInput, Point, Render, Styled, Window,
    div, point, px, size,
};
use image::RgbaImage;
use rookery_tokens::{Brand, ColorMode, space};
use rookery_ui::{
    Button, Captions, Dialog, Icon, IconButton, Intent, MenuAnchor, MenuCommand, MenuEntry, Mosaic,
    Motion, Notice, Notices, PopupMenu, Selection, State, TextField, ThemeExt, ViewMode, init,
    set_motion, to_hsla,
};

use badges::ComSelos;
use components::{Assunto, Exemplo, Pecas};
use motions::Movimentos;
use motions::photos::Aves;

const PEDIDO: &str = "--retratar";
const DOCUMENTACAO: &str = "--documentar";
const CRONOMETRO: &str = "--cronometrar";
const VISOR: &str = "--cronometrar-visor";
const ATE_EXPLICAR: Duration = Duration::from_secs(6);
const NO_TUIUIU: [Gesto; 1] = [Gesto::Apontar(point(px(260.0), px(230.0)))];
const ESCREVER_SA: [Gesto; 4] = [
    Gesto::Teclar("s"),
    Gesto::Teclar("a"),
    Gesto::Teclar("down"),
    Gesto::Teclar("down"),
];
const NOMES: [(ColorMode, &str); 2] = [(ColorMode::Light, "claro"), (ColorMode::Dark, "escuro")];

struct Fundo {
    conteudo: AnyView,
}

impl Render for Fundo {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(to_hsla(cx.theme().background.panel))
            .child(self.conteudo.clone())
    }
}

fn com_menu(janela: &mut Window, cx: &mut App) -> AnyView {
    let entradas: [MenuEntry; 4] = [
        MenuCommand::new("Abrir").shortcut("↩").into(),
        MenuCommand::new("Favorito").checked(State::Active).into(),
        MenuEntry::Divider,
        MenuCommand::new("Apagar")
            .icon(Icon::Trash)
            .intent(Intent::Destructive)
            .into(),
    ];
    let menu = cx.new(|cx| PopupMenu::new("Ações", entradas, cx));
    menu.update(cx, |menu, cx| menu.open(janela, cx));
    let ancora = cx.new(|_| Ancora { menu: menu.clone() });
    ancora.into()
}

struct Ancora {
    menu: Entity<PopupMenu>,
}

impl Render for Ancora {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(space::S24))
            .child(MenuAnchor::new(Button::new("acoes", "Ações"), &self.menu))
    }
}

fn com_dialogo(janela: &mut Window, cx: &mut App) -> AnyView {
    let nome = cx.new(|cx| TextField::new("Nome da pasta", cx).with_text("Pantanal", cx));
    let primeiro = nome.focus_handle(cx);
    let dialogo = cx.new(|cx| {
        Dialog::new(
            "Criar uma pasta?",
            "Ela aparece na barra lateral.",
            "Criar",
            cx,
        )
        .content(nome, Some(primeiro))
    });
    dialogo.update(cx, |dialogo, cx| dialogo.open(janela, cx));
    dialogo.into()
}

fn com_sugestoes(janela: &mut Window, cx: &mut App) -> AnyView {
    let ave = components::writing::aves(janela, cx);
    ave.focus_handle(cx).focus(janela, cx);
    cx.new(|_| Coluna {
        conteudo: ave.into(),
    })
    .into()
}

struct Coluna {
    conteudo: AnyView,
}

impl Render for Coluna {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(space::S24))
            .child(div().w(px(240.0)).child(self.conteudo.clone()))
    }
}

fn com_aves(janela: &mut Window, cx: &mut App, vista: ViewMode) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaic::new(Aves::novas(0..18), cx);
        mosaico.show_captions(Captions::Visible, cx);
        mosaico.set_view(vista, cx);
        mosaico.set_selection(Selection::from_range(1..3), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_selos(janela: &mut Window, cx: &mut App) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaic::new(ComSelos::novas(18), cx).with_actions(|_, _| {
            vec![
                IconButton::new("favorito", Icon::Star, "Favorito"),
                IconButton::new("mais", Icon::Options, "Mais ações"),
            ]
        });
        mosaico.show_captions(Captions::Visible, cx);
        mosaico.set_selection(Selection::only(1), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_colunas(janela: &mut Window, cx: &mut App) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaic::new(ComSelos::novas(18), cx);
        mosaico.show_columns(badges::colunas(), cx);
        mosaico.set_view(ViewMode::List, cx);
        mosaico.set_selection(Selection::from_range(1..3), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_aviso(janela: &mut Window, cx: &mut App) -> AnyView {
    let avisos = cx.new(Notices::new);
    avisos.update(cx, |avisos, cx| {
        let aviso = Notice::progress("Importando 120 de 300.", 0.4).offer("Parar", |_, _| {});
        avisos.show(aviso, janela, cx);
    });
    avisos.into()
}

fn sem_janela() -> HeadlessAppContext {
    let textos = gpui_platform::current_platform(true).text_system();
    HeadlessAppContext::with_platform(textos, Arc::new(()), || {
        gpui_platform::current_headless_renderer()
    })
}

fn retratar(
    pasta: &Path,
    nome: &str,
    tamanho: (f32, f32),
    montar: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) {
    for (imagem, sufixo) in fotografar(tamanho, montar) {
        imagem
            .save(pasta.join(format!("{nome}-{sufixo}.png")))
            .expect("a pasta temporária aceita escrita");
    }
}

fn fotografar(
    tamanho: (f32, f32),
    montar: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) -> Vec<(RgbaImage, &'static str)> {
    fotografar_depois(tamanho, &[], montar)
}

#[derive(Clone, Copy)]
enum Gesto {
    Apontar(Point<Pixels>),
    Teclar(&'static str),
}

impl Gesto {
    fn fazer(self, janela: &mut Window, cx: &mut App) {
        match self {
            Self::Apontar(position) => {
                let movimento = MouseMoveEvent {
                    position,
                    ..MouseMoveEvent::default()
                };
                janela.dispatch_event(PlatformInput::MouseMove(movimento), cx);
            }
            Self::Teclar(tecla) => {
                let tecla = Keystroke::parse(tecla).expect("tecla conhecida");
                janela.dispatch_keystroke(tecla, cx);
            }
        }
    }
}

fn fotografar_depois(
    (largura, altura): (f32, f32),
    gestos: &[Gesto],
    montar: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) -> Vec<(RgbaImage, &'static str)> {
    let mut cx = sem_janela();
    NOMES
        .into_iter()
        .map(|(modo, sufixo)| {
            cx.update(|cx| {
                init(cx, Brand::NEUTRAL, modo).expect("as fontes vêm no pacote");
                set_motion(cx, Motion::Reduced);
            });
            let janela = cx
                .open_window(size(px(largura), px(altura)), |janela, cx| {
                    let conteudo = montar(janela, cx);
                    cx.new(|_| Fundo { conteudo })
                })
                .expect("a janela sem tela abre");
            cx.run_until_parked();
            cx.advance_clock(ATE_EXPLICAR);
            cx.run_until_parked();
            for gesto in gestos {
                cx.update_window(janela.into(), |_, janela, cx| gesto.fazer(janela, cx))
                    .expect("a janela sem tela está aberta");
                cx.run_until_parked();
            }
            let imagem = cx
                .capture_screenshot(janela.into())
                .expect("a placa de vídeo desenha");
            (imagem, sufixo)
        })
        .collect()
}

fn main() {
    if std::env::args().any(|argumento| argumento == CRONOMETRO) {
        return stopwatch::cronometrar();
    }
    if std::env::args().any(|argumento| argumento == VISOR) {
        return image_viewer::cronometrar();
    }
    if std::env::args().any(|argumento| argumento == DOCUMENTACAO) {
        return documentation::ilustrar();
    }
    if !std::env::args().any(|argumento| argumento == PEDIDO) {
        return println!("para ver as peças em imagem: cargo test --test portraits -- {PEDIDO}");
    }
    let pasta: PathBuf = std::env::temp_dir().join("rookery-galeria/retratos");
    std::fs::create_dir_all(&pasta).expect("a pasta temporária aceita escrita");
    retratar(&pasta, "pecas", (1100.0, 2240.0), |janela, cx| {
        cx.new(|cx| Pecas::novas(Assunto::TODOS, janela, cx)).into()
    });
    retratar(&pasta, "movimentos", (1160.0, 3240.0), |janela, cx| {
        Movimentos::novos(janela, cx).into()
    });
    retratar(&pasta, "menu", (320.0, 240.0), com_menu);
    retratar(&pasta, "dialogo", (640.0, 320.0), com_dialogo);
    retratar(&pasta, "aviso", (640.0, 120.0), com_aviso);
    retratar(&pasta, "legendas", (640.0, 480.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::Mosaic)
    });
    for (imagem, sufixo) in fotografar_depois((320.0, 320.0), &ESCREVER_SA, com_sugestoes) {
        imagem
            .save(pasta.join(format!("sugestoes-{sufixo}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    for (imagem, sufixo) in fotografar_depois((640.0, 480.0), &NO_TUIUIU, com_selos) {
        imagem
            .save(pasta.join(format!("selos-{sufixo}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    retratar(&pasta, "grade", (640.0, 480.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::Grid)
    });
    retratar(&pasta, "lista", (640.0, 320.0), |janela, cx| {
        com_aves(janela, cx, ViewMode::List)
    });
    retratar(&pasta, "colunas", (640.0, 320.0), com_colunas);
    retratar(&pasta, "colunas-estreita", (400.0, 320.0), com_colunas);
    for (nome, largura) in [("larga", 1180.0), ("media", 840.0), ("compacta", 400.0)] {
        retratar(&pasta, nome, (largura, 420.0), |_, cx| {
            cx.new(Exemplo::novo).into()
        });
    }
    for (nome, zoom) in image_viewer::ZOOMS {
        for (imagem, sufixo) in image_viewer::fotografar(zoom) {
            imagem
                .save(pasta.join(format!("{nome}-{sufixo}.png")))
                .expect("a pasta temporária aceita escrita");
        }
    }
    strips::tirar(&pasta);
    println!("retratos em {}", pasta.display());
}

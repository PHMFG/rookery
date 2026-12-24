#[path = "../../../rookery/examples/album.rs"]
#[expect(dead_code, reason = "o retrato monta a tela sem passar pelo main")]
mod album;
mod arquivos;
mod cronometro;
mod documentacao;
#[path = "../../src/imagem.rs"]
mod imagem;
#[path = "../../src/movimentos/mod.rs"]
mod movimentos;
#[path = "../../src/pecas/mod.rs"]
mod pecas;
mod selos;
mod tiras;
mod visor;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyView, App, AppContext, Context, Entity, Focusable, HeadlessAppContext, IntoElement,
    MouseMoveEvent, ParentElement, Pixels, PlatformInput, Point, Render, Styled, Window, div,
    point, px, size,
};
use image::RgbaImage;
use rookery_tokens::{Marca, Modo, espaco};
use rookery_ui::{
    Aviso, Avisos, Botao, BotaoDeIcone, Campo, ComMenu, ComTema, Dialogo, Entrada, Estado, Icone,
    ItemDeMenu, Legenda, Menu, Mosaico, Movimento, Natureza, Selecao, Vista, iniciar, tinta,
    trocar_movimento,
};

use movimentos::Movimentos;
use movimentos::fotos::Aves;
use pecas::{Assunto, Exemplo, Pecas};
use selos::ComSelos;

const PEDIDO: &str = "--retratar";
const DOCUMENTACAO: &str = "--documentar";
const CRONOMETRO: &str = "--cronometrar";
const VISOR: &str = "--cronometrar-visor";
const ATE_EXPLICAR: Duration = Duration::from_secs(6);
const NO_TUIUIU: Point<Pixels> = point(px(260.0), px(230.0));
const NOMES: [(Modo, &str); 2] = [(Modo::Claro, "claro"), (Modo::Escuro, "escuro")];

struct Fundo {
    conteudo: AnyView,
}

impl Render for Fundo {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(tinta(cx.tema().fundo.painel))
            .child(self.conteudo.clone())
    }
}

fn com_menu(janela: &mut Window, cx: &mut App) -> AnyView {
    let entradas: [Entrada; 4] = [
        ItemDeMenu::novo("Abrir").atalho("↩").into(),
        ItemDeMenu::novo("Favorito").marcado(Estado::Ativo).into(),
        Entrada::Divisor,
        ItemDeMenu::novo("Apagar")
            .icone(Icone::Lixeira)
            .natureza(Natureza::Apagar)
            .into(),
    ];
    let menu = cx.new(|cx| Menu::novo("Ações", entradas, cx));
    menu.update(cx, |menu, cx| menu.abrir(janela, cx));
    let ancora = cx.new(|_| Ancora { menu: menu.clone() });
    ancora.into()
}

struct Ancora {
    menu: Entity<Menu>,
}

impl Render for Ancora {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(espaco::E24))
            .child(ComMenu::novo(Botao::novo("acoes", "Ações"), &self.menu))
    }
}

fn com_dialogo(janela: &mut Window, cx: &mut App) -> AnyView {
    let nome = cx.new(|cx| Campo::novo("Nome da pasta", cx).com_texto("Pantanal", cx));
    let primeiro = nome.focus_handle(cx);
    let dialogo = cx.new(|cx| {
        Dialogo::novo(
            "Criar uma pasta?",
            "Ela aparece na barra lateral.",
            "Criar",
            cx,
        )
        .conteudo(nome, Some(primeiro))
    });
    dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
    dialogo.into()
}

fn com_aves(janela: &mut Window, cx: &mut App, vista: Vista) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaico::novo(Aves::novas(0..18), cx);
        mosaico.mostrar_legendas(Legenda::Visivel, cx);
        mosaico.trocar_vista(vista, cx);
        mosaico.trocar_selecao(Selecao::da_faixa(1..3), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_selos(janela: &mut Window, cx: &mut App) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaico::novo(ComSelos::novas(18), cx).com_acoes(|_, _| {
            vec![
                BotaoDeIcone::novo("favorito", Icone::Estrela, "Favorito"),
                BotaoDeIcone::novo("mais", Icone::Opcoes, "Mais ações"),
            ]
        });
        mosaico.mostrar_legendas(Legenda::Visivel, cx);
        mosaico.trocar_selecao(Selecao::so(1), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_colunas(janela: &mut Window, cx: &mut App) -> AnyView {
    let mosaico = cx.new(|cx| {
        let mut mosaico = Mosaico::novo(ComSelos::novas(18), cx);
        mosaico.mostrar_colunas(selos::colunas(), cx);
        mosaico.trocar_vista(Vista::Lista, cx);
        mosaico.trocar_selecao(Selecao::da_faixa(1..3), cx);
        mosaico
    });
    mosaico.focus_handle(cx).focus(janela, cx);
    mosaico.into()
}

fn com_aviso(janela: &mut Window, cx: &mut App) -> AnyView {
    let avisos = cx.new(Avisos::novos);
    avisos.update(cx, |avisos, cx| {
        let aviso = Aviso::andamento("Importando 120 de 300.", 0.4).oferecer("Parar", |_, _| {});
        avisos.mostrar(aviso, janela, cx);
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
    fotografar_apontando(tamanho, None, montar)
}

fn fotografar_apontando(
    (largura, altura): (f32, f32),
    mouse: Option<Point<Pixels>>,
    montar: impl Fn(&mut Window, &mut App) -> AnyView + Copy + 'static,
) -> Vec<(RgbaImage, &'static str)> {
    let mut cx = sem_janela();
    NOMES
        .into_iter()
        .map(|(modo, sufixo)| {
            cx.update(|cx| {
                iniciar(cx, Marca::NEUTRA, modo).expect("as fontes vêm no pacote");
                trocar_movimento(cx, Movimento::Reduzido);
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
            if let Some(position) = mouse {
                let movimento = MouseMoveEvent {
                    position,
                    ..MouseMoveEvent::default()
                };
                cx.update_window(janela.into(), |_, janela, cx| {
                    janela.dispatch_event(PlatformInput::MouseMove(movimento), cx);
                })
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
        return cronometro::cronometrar();
    }
    if std::env::args().any(|argumento| argumento == VISOR) {
        return visor::cronometrar();
    }
    if std::env::args().any(|argumento| argumento == DOCUMENTACAO) {
        return documentacao::ilustrar();
    }
    if !std::env::args().any(|argumento| argumento == PEDIDO) {
        return println!("para ver as peças em imagem: cargo test --test retratos -- {PEDIDO}");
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
        com_aves(janela, cx, Vista::Mosaico)
    });
    for (imagem, sufixo) in fotografar_apontando((640.0, 480.0), Some(NO_TUIUIU), com_selos) {
        imagem
            .save(pasta.join(format!("selos-{sufixo}.png")))
            .expect("a pasta temporária aceita escrita");
    }
    retratar(&pasta, "grade", (640.0, 480.0), |janela, cx| {
        com_aves(janela, cx, Vista::Grade)
    });
    retratar(&pasta, "lista", (640.0, 320.0), |janela, cx| {
        com_aves(janela, cx, Vista::Lista)
    });
    retratar(&pasta, "colunas", (640.0, 320.0), com_colunas);
    retratar(&pasta, "colunas-estreita", (400.0, 320.0), com_colunas);
    for (nome, largura) in [("larga", 1180.0), ("media", 840.0), ("compacta", 400.0)] {
        retratar(&pasta, nome, (largura, 420.0), |_, cx| {
            cx.new(Exemplo::novo).into()
        });
    }
    for (nome, zoom) in visor::ZOOMS {
        for (imagem, sufixo) in visor::fotografar(zoom) {
            imagem
                .save(pasta.join(format!("{nome}-{sufixo}.png")))
                .expect("a pasta temporária aceita escrita");
        }
    }
    tiras::tirar(&pasta);
    println!("retratos em {}", pasta.display());
}

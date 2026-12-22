use std::sync::Arc;
use std::time::Instant;

use gpui::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};
use rookery_tokens::{Marca, Modo, espaco, texto};
use rookery_ui::{Acervo, Botao, ComTema, Mosaico, Texto, iniciar, tinta, trocar_modo};

use crate::estante::Estante;
use crate::{Pedido, medicao};

const LARGURA: f32 = 1280.0;
const ALTURA: f32 = 800.0;

pub(crate) struct Galeria {
    mosaico: Entity<Mosaico>,
    aviso: SharedString,
}

pub(crate) fn abrir(pedido: Pedido, abertura: Instant) {
    gpui_platform::application().run(move |cx: &mut App| {
        let modo = if pedido.escuro {
            Modo::Escuro
        } else {
            Modo::Claro
        };
        if let Err(erro) = iniciar(cx, Marca::NEUTRA, modo) {
            eprintln!("{erro}");
            return cx.quit();
        }
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let area = Bounds::centered(None, size(px(LARGURA), px(ALTURA)), cx);
        let opcoes = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(area)),
            titlebar: Some(TitlebarOptions {
                title: Some("galeria".into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let abrindo = cx.open_window(opcoes, move |janela, cx| {
            cx.new(|cx| Galeria::nova(pedido, abertura, janela, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(erro) = abrindo.await {
                eprintln!("{erro}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

impl Galeria {
    fn nova(
        pedido: Pedido,
        abertura: Instant,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mosaico = cx.new(|_| Mosaico::novo(Arc::new(Vazio)));
        if pedido.medir {
            medicao::iniciar(mosaico.clone(), abertura, janela, cx);
        }
        let leitura = cx
            .background_executor()
            .spawn(async move { Estante::abrir(&pedido.pasta) });
        cx.spawn_in(janela, async move |galeria, cx| {
            let estante = leitura.await;
            let _janela_fechou = galeria.update_in(cx, |galeria, janela, cx| {
                galeria.receber(estante, janela, cx);
            });
        })
        .detach();
        Self {
            mosaico,
            aviso: "Abrindo".into(),
        }
    }

    fn receber(
        &mut self,
        estante: Result<Estante, rookery_store::Erro>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match estante {
            Ok(estante) => {
                self.aviso = format!("{} itens", estante.total()).into();
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.trocar_acervo(Arc::new(estante), janela, cx);
                });
            }
            Err(erro) => self.aviso = erro.to_string().into(),
        }
        cx.notify();
    }
}

struct Vazio;

impl Acervo for Vazio {
    fn total(&self) -> usize {
        0
    }

    fn quadro(&self, _indice: usize) -> rookery_ui::Quadro {
        rookery_ui::Quadro {
            largura: 1.0,
            altura: 1.0,
            cor: rookery_tokens::neutro::N100,
        }
    }

    fn miniatura(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }
}

impl Render for Galeria {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.tema();
        let (rotulo, seguinte) = match tema.modo {
            Modo::Claro => ("Escuro", Modo::Escuro),
            Modo::Escuro => ("Claro", Modo::Claro),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(tinta(tema.fundo.painel))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(px(espaco::E12))
                    .py(px(espaco::E8))
                    .child(Texto::novo(self.aviso.clone(), texto::CORPO_MEDIO))
                    .child(
                        Botao::novo("modo", rotulo)
                            .ao_clicar(move |_, _, cx| trocar_modo(cx, seguinte)),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.mosaico.clone()))
    }
}

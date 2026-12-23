use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Task, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px,
    size,
};
use rookery_cli::contar;
use rookery_store::{Erro, Leitor};
use rookery_tokens::{Marca, Modo, espaco, texto};
use rookery_ui::{
    Abas, Acervo, Botao, Busca, ComTema, Mosaico, Procurou, Texto, iniciar, tinta, trocar_modo,
};

use crate::estante::Estante;
use crate::pecas::{Exemplo, Pecas};
use crate::{Pedido, medicao};

const LARGURA: f32 = 1280.0;
const ALTURA: f32 = 800.0;
const LARGURA_DA_BUSCA: f32 = 320.0;
const LIMITE_DA_ESPERA: Duration = Duration::from_secs(3600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Vista {
    Mosaico,
    Pecas,
    Moldura,
}

const VISTAS: [(Vista, &str); 3] = [
    (Vista::Mosaico, "Mosaico"),
    (Vista::Pecas, "Peças"),
    (Vista::Moldura, "Moldura"),
];

pub(crate) struct Galeria {
    vista: Vista,
    pasta: PathBuf,
    busca: Entity<Busca>,
    leitura: Option<Task<()>>,
    mosaico: Entity<Mosaico>,
    pecas: Option<Entity<Pecas>>,
    exemplo: Option<Entity<Exemplo>>,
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
        let mosaico = cx.new(|cx| Mosaico::novo(Arc::new(Vazio), cx));
        if pedido.medir {
            medicao::iniciar(mosaico.clone(), abertura, janela, cx);
        }
        let busca = cx.new(|cx| Busca::nova("gato tipo:imagem estrelas:5", cx));
        cx.subscribe_in(&busca, janela, |galeria, _, _: &Procurou, janela, cx| {
            galeria.procurar(janela, cx);
        })
        .detach();
        acompanhar(pedido.pasta.clone(), janela, cx);
        let mut galeria = Self {
            vista: Vista::Mosaico,
            pasta: pedido.pasta,
            busca,
            leitura: None,
            mosaico,
            pecas: None,
            exemplo: None,
            aviso: "Abrindo".into(),
        };
        galeria.mostrar(pedido.vista, janela, cx);
        galeria.procurar(janela, cx);
        galeria
    }

    fn procurar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let pasta = self.pasta.clone();
        let escrito = self.busca.read(cx).texto(cx).to_owned();
        let leitura = cx
            .background_executor()
            .spawn(async move { Estante::procurar(&pasta, &escrito) });
        self.leitura = Some(cx.spawn_in(janela, async move |galeria, cx| {
            let estante = leitura.await;
            let _janela_fechou = galeria.update_in(cx, |galeria, janela, cx| {
                galeria.receber(estante, janela, cx);
            });
        }));
    }

    fn mostrar(&mut self, vista: Vista, janela: &mut Window, cx: &mut Context<Self>) {
        self.vista = vista;
        match vista {
            Vista::Mosaico => {}
            Vista::Pecas => {
                self.pecas
                    .get_or_insert_with(|| cx.new(|cx| Pecas::novas(janela, cx)));
            }
            Vista::Moldura => {
                self.exemplo.get_or_insert_with(|| cx.new(Exemplo::novo));
            }
        }
        cx.notify();
    }

    fn conteudo(&self) -> AnyElement {
        match (self.vista, &self.pecas, &self.exemplo) {
            (Vista::Pecas, Some(pecas), _) => pecas.clone().into_any_element(),
            (Vista::Moldura, _, Some(exemplo)) => exemplo.clone().into_any_element(),
            _ => self.mosaico.clone().into_any_element(),
        }
    }

    fn abas(&self, cx: &mut Context<Self>) -> Abas {
        let escolhida = VISTAS
            .iter()
            .position(|(vista, _)| *vista == self.vista)
            .unwrap_or_default();
        VISTAS
            .iter()
            .fold(
                Abas::novas("vistas", "Vistas da galeria", escolhida),
                |abas, (_, nome)| abas.aba(*nome),
            )
            .ao_escolher(cx.processor(|galeria, indice: usize, janela, cx| {
                galeria.mostrar(VISTAS[indice].0, janela, cx);
            }))
    }

    fn receber(
        &mut self,
        estante: Result<Estante, Erro>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match estante {
            Ok(estante) => {
                self.aviso = contar(estante.total(), "item", "itens").into();
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.trocar_acervo(Arc::new(estante), janela, cx);
                });
            }
            Err(erro) => self.aviso = erro.to_string().into(),
        }
        cx.notify();
    }
}

fn acompanhar(pasta: PathBuf, janela: &mut Window, cx: &mut Context<Galeria>) {
    let abrindo = cx
        .background_executor()
        .spawn(async move { Leitor::abrir(pasta)?.vigia() });
    cx.spawn_in(janela, async move |galeria, cx| {
        let mut vigia = abrindo.await;
        while let Ok(mut acordado) = vigia {
            let espera = cx
                .background_executor()
                .spawn(async move { (acordado.esperar(LIMITE_DA_ESPERA), acordado) });
            let (mudou, de_volta) = espera.await;
            vigia = mudou.and(Ok(de_volta));
            let janela_aberta = galeria.update_in(cx, Galeria::procurar);
            if janela_aberta.is_err() {
                return;
            }
        }
    })
    .detach();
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
                    .gap(px(espaco::E12))
                    .child(Texto::novo(self.aviso.clone(), texto::CORPO_MEDIO))
                    .child(div().w(px(LARGURA_DA_BUSCA)).child(self.busca.clone()))
                    .child(self.abas(cx))
                    .child(
                        Botao::novo("modo", rotulo)
                            .ao_clicar(move |_, _, cx| trocar_modo(cx, seguinte)),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.conteudo()))
    }
}

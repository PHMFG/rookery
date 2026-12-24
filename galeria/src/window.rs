use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render,
    SharedString, Styled, Task, TitlebarOptions, WeakEntity, Window, WindowBounds, WindowOptions,
    div, px, size,
};
use rookery_cli::contar;
use rookery_store::{Error, Reader};
use rookery_tokens::{Brand, ColorMode, space, text};
use rookery_ui::{
    Backdrop, Button, EmptyState, Icon, IconButton, Label, ListColumn, Mosaic, SearchBox, Searched,
    SegmentedControl, Slider, Stage, State, Tabs, ThemeExt, TileSource, init, set_color_mode,
};

use crate::components::{Assunto, Exemplo, Pecas};
use crate::image_page::Imagem;
use crate::motions::Movimentos;
use crate::shelf::Estante;
use crate::{Pedido, measurement};

const LARGURA: f32 = 1280.0;
const ALTURA: f32 = 800.0;
const LARGURA_DA_BUSCA: f32 = 280.0;
const LARGURA_DO_DESLIZANTE: f32 = 96.0;
const LARGURA_DAS_MEDIDAS: f32 = 96.0;
const LIMITE_DA_ESPERA: Duration = Duration::from_secs(3600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Vista {
    Mosaico,
    Pecas,
    Movimentos,
    Imagem,
    Moldura,
}

const VISTAS: [(Vista, &str); 5] = [
    (Vista::Mosaico, "Mosaico"),
    (Vista::Pecas, "Peças"),
    (Vista::Movimentos, "Movimentos"),
    (Vista::Imagem, "Imagem"),
    (Vista::Moldura, "Moldura"),
];

pub(crate) struct Galeria {
    vista: Vista,
    pasta: PathBuf,
    busca: Entity<SearchBox>,
    leitura: Option<Task<()>>,
    mosaico: Entity<Mosaic>,
    pecas: Option<Entity<Pecas>>,
    movimentos: Option<Entity<Movimentos>>,
    imagem: Option<Entity<Imagem>>,
    exemplo: Option<Entity<Exemplo>>,
    favoritos: HashSet<usize>,
    aviso: SharedString,
    nada_achado: bool,
}

pub(crate) fn abrir(pedido: Pedido, abertura: Instant) {
    gpui_platform::application().run(move |cx: &mut App| {
        let modo = if pedido.escuro {
            ColorMode::Dark
        } else {
            ColorMode::Light
        };
        if let Err(erro) = init(cx, Brand::NEUTRAL, modo) {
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
            let galeria = cx.new(|cx| Galeria::nova(pedido, abertura, janela, cx));
            cx.new(|cx| Stage::new(galeria, janela, cx))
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
        let galeria = cx.weak_entity();
        let mosaico = cx.new(|cx| {
            let mut mosaico = Mosaic::new(Arc::new(SemItens), cx)
                .with_actions(move |indice, cx| vec![estrela(&galeria, indice, cx)]);
            mosaico.show_columns(
                [ListColumn::new("Medidas", LARGURA_DAS_MEDIDAS).number()],
                cx,
            );
            mosaico
        });
        cx.observe(&mosaico, |_, _, cx| cx.notify()).detach();
        if pedido.medir {
            measurement::iniciar(mosaico.clone(), abertura, janela, cx);
        }
        let busca = cx.new(|cx| SearchBox::new("gato tipo:imagem estrelas:5", cx));
        cx.subscribe_in(&busca, janela, |galeria, _, _: &Searched, janela, cx| {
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
            movimentos: None,
            imagem: None,
            exemplo: None,
            favoritos: HashSet::new(),
            aviso: "Abrindo".into(),
            nada_achado: false,
        };
        galeria.mostrar(pedido.vista, janela, cx);
        galeria.procurar(janela, cx);
        galeria
    }

    pub fn alternar_vista(&mut self, _janela: &mut Window, cx: &mut Context<Self>) {
        self.mosaico.update(cx, |mosaico, cx| {
            let outra = match mosaico.view() {
                rookery_ui::ViewMode::Mosaic => rookery_ui::ViewMode::List,
                rookery_ui::ViewMode::Grid | rookery_ui::ViewMode::List => {
                    rookery_ui::ViewMode::Mosaic
                }
            };
            mosaico.set_view(outra, cx);
        });
    }

    pub fn procurar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        let pasta = self.pasta.clone();
        let escrito = self.busca.read(cx).text(cx).to_owned();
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
                    .get_or_insert_with(|| cx.new(|cx| Pecas::novas(Assunto::TODOS, janela, cx)));
            }
            Vista::Movimentos => {
                self.movimentos
                    .get_or_insert_with(|| Movimentos::novos(janela, cx));
            }
            Vista::Imagem => {
                self.imagem.get_or_insert_with(|| cx.new(Imagem::nova));
            }
            Vista::Moldura => {
                self.exemplo.get_or_insert_with(|| cx.new(Exemplo::novo));
            }
        }
        cx.notify();
    }

    fn conteudo(&self) -> AnyElement {
        let escolhida = match self.vista {
            Vista::Mosaico => None,
            Vista::Pecas => self.pecas.clone().map(IntoElement::into_any_element),
            Vista::Movimentos => self.movimentos.clone().map(IntoElement::into_any_element),
            Vista::Imagem => self.imagem.clone().map(IntoElement::into_any_element),
            Vista::Moldura => self.exemplo.clone().map(IntoElement::into_any_element),
        };
        escolhida.unwrap_or_else(|| self.itens())
    }

    fn itens(&self) -> AnyElement {
        let recado = self.nada_achado.then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .child(EmptyState::new(
                    Icon::Search,
                    "Nada encontrado",
                    "Tente uma palavra mais curta ou apague um filtro.",
                ))
        });
        div()
            .relative()
            .size_full()
            .child(self.mosaico.clone())
            .children(recado)
            .into_any_element()
    }

    fn abas(&self, cx: &mut Context<Self>) -> Tabs {
        let escolhida = VISTAS
            .iter()
            .position(|(vista, _)| *vista == self.vista)
            .unwrap_or_default();
        VISTAS
            .iter()
            .fold(
                Tabs::new("vistas", "Vistas da galeria", escolhida),
                |abas, (_, nome)| abas.tab(*nome),
            )
            .on_choose(cx.processor(|galeria, indice: usize, janela, cx| {
                galeria.mostrar(VISTAS[indice].0, janela, cx);
            }))
    }

    fn ferramentas_do_mosaico(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.vista != Vista::Mosaico {
            return Vec::new();
        }
        let (vista, coluna) = {
            let mosaico = self.mosaico.read(cx);
            (mosaico.view(), mosaico.column_width())
        };
        let mosaico = self.mosaico.clone();
        let tamanho = Slider::new("tamanho", "Tamanho das miniaturas", coluna, 120.0..=320.0)
            .step(10.0)
            .describe(|pontos| format!("{pontos:.0} pontos"))
            .on_change(move |nova, _, cx| {
                mosaico.update(cx, |mosaico, cx| mosaico.set_column_width(nova, cx));
            });
        let mosaico = self.mosaico.clone();
        let vistas = [
            rookery_ui::ViewMode::Mosaic,
            rookery_ui::ViewMode::Grid,
            rookery_ui::ViewMode::List,
        ];
        let escolhida = vistas.iter().position(|outra| *outra == vista);
        let troca = SegmentedControl::new("vista", "Vista", escolhida.unwrap_or_default())
            .option_with_icon(Icon::Mosaic, "Mosaico")
            .option_with_icon(Icon::Grid, "Grade")
            .option_with_icon(Icon::List, "Lista")
            .on_choose(move |nova, _, cx| {
                mosaico.update(cx, |mosaico, cx| mosaico.set_view(vistas[nova], cx));
            });
        vec![
            div()
                .w(px(LARGURA_DO_DESLIZANTE))
                .child(tamanho)
                .into_any_element(),
            troca.into_any_element(),
        ]
    }

    fn receber(
        &mut self,
        estante: Result<Estante, Error>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match estante {
            Ok(estante) => {
                self.favoritos.clear();
                self.aviso = contar(estante.total(), "item", "itens").into();
                self.nada_achado = estante.total() == 0;
                self.mosaico.update(cx, |mosaico, cx| {
                    mosaico.set_source(Arc::new(estante), janela, cx);
                });
            }
            Err(erro) => self.aviso = erro.to_string().into(),
        }
        cx.notify();
    }
}

fn estrela(galeria: &WeakEntity<Galeria>, indice: usize, cx: &App) -> IconButton {
    let favorito = galeria
        .upgrade()
        .is_some_and(|galeria| galeria.read(cx).favoritos.contains(&indice));
    let estado = if favorito {
        State::Active
    } else {
        State::Normal
    };
    let galeria = galeria.clone();
    IconButton::new("favorito", Icon::Star, "Favorito")
        .state(estado)
        .sparkle()
        .on_click(move |_, _, cx| {
            let _janela_fechou = galeria.update(cx, |galeria, cx| {
                if !galeria.favoritos.remove(&indice) {
                    galeria.favoritos.insert(indice);
                }
                cx.notify();
            });
        })
}

fn acompanhar(pasta: PathBuf, janela: &mut Window, cx: &mut Context<Galeria>) {
    let abrindo = cx
        .background_executor()
        .spawn(async move { Reader::open(pasta)?.watcher() });
    cx.spawn_in(janela, async move |galeria, cx| {
        let mut vigia = abrindo.await;
        while let Ok(mut acordado) = vigia {
            let espera = cx
                .background_executor()
                .spawn(async move { (acordado.wait(LIMITE_DA_ESPERA), acordado) });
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

struct SemItens;

impl TileSource for SemItens {
    fn total(&self) -> usize {
        0
    }

    fn tile(&self, _indice: usize) -> rookery_ui::Tile {
        rookery_ui::Tile {
            width: 1.0,
            height: 1.0,
            color: rookery_tokens::neutral::N100,
        }
    }

    fn thumbnail(&self, _indice: usize) -> Option<Vec<u8>> {
        None
    }
}

impl Render for Galeria {
    fn render(&mut self, _janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme();
        let (rotulo, seguinte) = match tema.mode {
            ColorMode::Light => ("Escuro", ColorMode::Dark),
            ColorMode::Dark => ("Claro", ColorMode::Light),
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(Backdrop::new(|tema| tema.background.panel))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(px(space::S12))
                    .py(px(space::S8))
                    .gap(px(space::S12))
                    .child(Label::new(self.aviso.clone(), text::BODY_MEDIUM))
                    .child(div().w(px(LARGURA_DA_BUSCA)).child(self.busca.clone()))
                    .children(self.ferramentas_do_mosaico(cx))
                    .child(self.abas(cx))
                    .child(
                        Button::new("modo", rotulo)
                            .on_click(move |_, _, cx| set_color_mode(cx, seguinte)),
                    ),
            )
            .child(div().flex_1().min_h_0().child(self.conteudo()))
    }
}

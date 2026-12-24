pub(crate) mod photos;
mod scenes;

use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{radius, space, text};
use rookery_ui::{
    Button, Label, LoadState, Mosaic, Notices, PopupMenu, Preview, SearchBox, TextField, ThemeExt,
    to_hsla,
};

pub(crate) use scenes::CENAS;

pub(crate) const LARGURA: f32 = 344.0;
pub(crate) const ALTURA: f32 = 260.0;

type Desenhar = fn(&mut Demonstracao, &mut Window, &mut Context<Demonstracao>) -> AnyElement;
type Repetir = fn(&mut Demonstracao, &mut Window, &mut Context<Demonstracao>);
type Preparar = fn(&mut Demonstracao, &mut Window, &mut Context<Demonstracao>);

#[derive(Clone, Copy)]
pub(crate) enum Gatilho {
    Botao(Repetir),
    Mao(&'static str),
}

#[derive(Clone, Copy)]
pub(crate) struct Cena {
    pub nome: &'static str,
    pub gesto: &'static str,
    pub gatilho: Gatilho,
    pub preparar: Preparar,
    pub desenhar: Desenhar,
}

#[derive(Default)]
struct Atores {
    mosaico: Option<Entity<Mosaic>>,
    menu: Option<Entity<PopupMenu>>,
    avisos: Option<Entity<Notices>>,
    previa: Option<Entity<Preview>>,
    campo: Option<Entity<TextField>>,
    busca: Option<Entity<SearchBox>>,
}

pub(crate) struct Demonstracao {
    cena: &'static Cena,
    volta: usize,
    ligado: bool,
    carga: LoadState,
    volumes: Vec<f32>,
    atores: Atores,
}

impl Demonstracao {
    pub fn nova(cena: &'static Cena, janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut demonstracao = Self {
            cena,
            volta: 0,
            ligado: false,
            carga: LoadState::Ready,
            volumes: Vec::new(),
            atores: Atores::default(),
        };
        (cena.preparar)(&mut demonstracao, janela, cx);
        demonstracao
    }

    pub fn repetir(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        if let Gatilho::Botao(repetir) = self.cena.gatilho {
            self.volta += 1;
            repetir(self, janela, cx);
            cx.notify();
        }
    }

    fn depois(&self, espera: Duration, cx: &mut Context<Self>, fazer: fn(&mut Self)) {
        cx.spawn(async move |demonstracao, cx| {
            cx.background_executor().timer(espera).await;
            let _tela_fechou = demonstracao.update(cx, |demonstracao, cx| {
                fazer(demonstracao);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Demonstracao {
    fn render(&mut self, janela: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tema = cx.theme();
        let cena = self.cena;
        let desenho = (cena.desenhar)(self, janela, cx);
        let rodape = match cena.gatilho {
            Gatilho::Botao(_) => Button::new("repetir", "Repetir")
                .on_click(cx.listener(|demonstracao, _, janela, cx| {
                    demonstracao.repetir(janela, cx);
                }))
                .into_any_element(),
            Gatilho::Mao(instrucao) => Label::new(instrucao, text::LABEL_SMALL)
                .color(tema.text.medium)
                .into_any_element(),
        };
        div()
            .id(cena.nome)
            .flex()
            .flex_col()
            .w(px(LARGURA))
            .h(px(ALTURA))
            .gap(px(space::S8))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(radius::FLOATING))
                    .border(px(rookery_tokens::stroke::THIN))
                    .border_color(to_hsla(tema.border.subtle))
                    .child(desenho),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .h(px(rookery_tokens::height::CONTROL))
                    .child(
                        div()
                            .flex()
                            .gap(px(space::S8))
                            .child(Label::new(cena.nome, text::LABEL_MEDIUM))
                            .child(
                                Label::new(cena.gesto, text::BODY_MEDIUM)
                                    .id(cena.gesto)
                                    .color(tema.text.weak),
                            ),
                    )
                    .child(rodape),
            )
    }
}

pub(crate) struct Movimentos {
    demonstracoes: Vec<Entity<Demonstracao>>,
}

impl Movimentos {
    pub fn novos(janela: &mut Window, cx: &mut App) -> Entity<Self> {
        let demonstracoes = CENAS
            .iter()
            .map(|cena| cx.new(|cx| Demonstracao::nova(cena, janela, cx)))
            .collect();
        cx.new(|_| Self { demonstracoes })
    }
}

impl Render for Movimentos {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("movimentos")
            .size_full()
            .overflow_y_scroll()
            .p(px(space::S24))
            .flex()
            .flex_wrap()
            .gap(px(space::S24))
            .children(self.demonstracoes.iter().cloned())
    }
}

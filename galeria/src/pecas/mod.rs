mod conteudo;
mod controles;
mod flutuantes;
mod moldura;
mod navegacao;

use gpui::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{espaco, texto};
use rookery_ui::{Avisos, Texto};

pub(crate) use moldura::Exemplo;

use controles::Controles;
use flutuantes::Flutuantes;
use navegacao::Navegacao;

const LARGURA_DO_NOME: f32 = 184.0;
const LARGURA_DA_PECA: f32 = 240.0;

pub(crate) struct Pecas {
    controles: Entity<Controles>,
    navegacao: Entity<Navegacao>,
    flutuantes: Entity<Flutuantes>,
    avisos: Entity<Avisos>,
}

impl Pecas {
    pub fn novas(janela: &mut Window, cx: &mut Context<Self>) -> Self {
        let avisos = cx.new(Avisos::novos);
        Self {
            controles: cx.new(|cx| Controles::novos(janela, cx)),
            navegacao: cx.new(|_| Navegacao::default()),
            flutuantes: cx.new(|cx| Flutuantes::novos(avisos.clone(), cx)),
            avisos,
        }
    }
}

impl Render for Pecas {
    fn render(&mut self, _janela: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("pecas")
                    .size_full()
                    .overflow_y_scroll()
                    .p(px(espaco::E24))
                    .flex()
                    .flex_col()
                    .gap(px(espaco::E16))
                    .child(self.controles.clone())
                    .child(self.navegacao.clone())
                    .child(conteudo::pecas())
                    .child(self.flutuantes.clone()),
            )
            .child(self.avisos.clone())
    }
}

fn grupo(linhas: Vec<AnyElement>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(espaco::E16))
        .children(linhas)
}

fn linha(nome: impl Into<SharedString>, exemplos: Vec<AnyElement>) -> AnyElement {
    let nome = nome.into();
    div()
        .flex()
        .gap(px(espaco::E16))
        .child(
            div()
                .flex_none()
                .w(px(LARGURA_DO_NOME))
                .child(Texto::novo(nome.clone(), texto::ROTULO_MEDIO).id(nome)),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .flex_wrap()
                .items_start()
                .gap(px(espaco::E12))
                .children(exemplos),
        )
        .into_any_element()
}

fn com_largura(peca: impl IntoElement) -> AnyElement {
    div().w(px(LARGURA_DA_PECA)).child(peca).into_any_element()
}

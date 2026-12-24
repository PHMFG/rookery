use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use rookery_tokens::{space, text};

use crate::appearance::ComTema;
use crate::icon::Icone;
use crate::label::Texto;
use crate::size;

#[derive(IntoElement)]
pub struct Vazio {
    icone: Icone,
    titulo: SharedString,
    frase: SharedString,
    acao: Option<AnyElement>,
}

impl Vazio {
    pub fn novo(
        icone: Icone,
        titulo: impl Into<SharedString>,
        frase: impl Into<SharedString>,
    ) -> Self {
        Self {
            icone,
            titulo: titulo.into(),
            frase: frase.into(),
            acao: None,
        }
    }

    pub fn acao(mut self, acao: impl IntoElement) -> Self {
        self.acao = Some(acao.into_any_element());
        self
    }
}

impl RenderOnce for Vazio {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::S16))
            .child(self.icone.no_tamanho(size::ICONE_DO_VAZIO, tema.text.weak))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::S4))
                    .child(Texto::novo(self.titulo, text::TITLE_SMALL))
                    .child(Texto::novo(self.frase, text::BODY_MEDIUM).cor(tema.text.medium)),
            )
            .children(self.acao)
    }
}

use gpui::{
    AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, px,
};
use rookery_tokens::{espaco, texto};

use crate::aparencia::ComTema;
use crate::icone::Icone;
use crate::medida;
use crate::texto::Texto;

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
            .gap(px(espaco::E16))
            .child(
                self.icone
                    .no_tamanho(medida::ICONE_DO_VAZIO, tema.texto.fraco),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(espaco::E4))
                    .child(Texto::novo(self.titulo, texto::TITULO_PEQUENO))
                    .child(Texto::novo(self.frase, texto::CORPO_MEDIO).cor(tema.texto.medio)),
            )
            .children(self.acao)
    }
}

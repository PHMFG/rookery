use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div};
use rookery_tokens::{Cor, Estilo};

use crate::aparencia::{ComTema, com_estilo, tinta};

#[derive(IntoElement)]
pub struct Texto {
    conteudo: SharedString,
    estilo: Estilo,
    cor: Option<Cor>,
}

impl Texto {
    pub fn novo(conteudo: impl Into<SharedString>, estilo: Estilo) -> Self {
        Self {
            conteudo: conteudo.into(),
            estilo,
            cor: None,
        }
    }

    pub fn cor(mut self, cor: Cor) -> Self {
        self.cor = Some(cor);
        self
    }
}

impl RenderOnce for Texto {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cor = self.cor.unwrap_or_else(|| cx.tema().texto.forte);
        com_estilo(div(), self.estilo)
            .text_color(tinta(cor))
            .child(self.conteudo)
    }
}

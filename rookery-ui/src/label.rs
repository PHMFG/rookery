use std::panic::Location;
use std::sync::Arc;

use gpui::{
    App, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Text, Window, div,
};
use rookery_tokens::{Color, TypeStyle};

use crate::appearance::{ComTema, com_estilo, tinta};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corte {
    Nenhum,
    NoFim,
    NoMeio,
}

#[derive(IntoElement)]
pub struct Texto {
    id: Option<ElementId>,
    conteudo: SharedString,
    estilo: TypeStyle,
    cor: Option<Color>,
    corte: Corte,
}

impl Texto {
    #[track_caller]
    pub fn novo(conteudo: impl Into<SharedString>, estilo: TypeStyle) -> Self {
        let conteudo = conteudo.into();
        let lugar = ElementId::CodeLocation(*Location::caller());
        Self {
            id: Some(ElementId::NamedChild(Arc::new(lugar), conteudo.clone())),
            conteudo,
            estilo,
            cor: None,
            corte: Corte::Nenhum,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn mudo(mut self) -> Self {
        self.id = None;
        self
    }

    pub fn cor(mut self, cor: Color) -> Self {
        self.cor = Some(cor);
        self
    }

    pub fn cortado(mut self) -> Self {
        self.corte = Corte::NoFim;
        self
    }

    pub fn cortado_no_meio(mut self) -> Self {
        self.corte = Corte::NoMeio;
        self
    }
}

impl RenderOnce for Texto {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cor = self.cor.unwrap_or_else(|| cx.tema().text.strong);
        let caixa = com_estilo(div(), self.estilo).text_color(tinta(cor));
        let caixa = match self.corte {
            Corte::Nenhum => caixa,
            Corte::NoFim => caixa.min_w_0().truncate(),
            Corte::NoMeio => caixa
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle(),
        };
        caixa.child(match self.id {
            Some(id) => Text::new(id, self.conteudo),
            None => Text::new_inaccessible(self.conteudo),
        })
    }
}

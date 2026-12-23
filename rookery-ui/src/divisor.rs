use gpui::{App, IntoElement, RenderOnce, SharedString, Styled, Window, div, px};
use gpui::{InteractiveElement, ParentElement, Role, StatefulInteractiveElement};
use rookery_tokens::{altura, espaco, texto, traco};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::peca::Onde;

#[derive(IntoElement)]
pub struct Divisor;

impl RenderOnce for Divisor {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .h(px(traco::FINO))
            .my(px(espaco::E4))
            .bg(tinta(cx.tema().borda.sutil))
    }
}

#[derive(IntoElement)]
pub struct TituloDeGrupo {
    nome: SharedString,
    onde: Onde,
}

impl TituloDeGrupo {
    pub fn novo(nome: impl Into<SharedString>) -> Self {
        Self {
            nome: nome.into(),
            onde: Onde::Painel,
        }
    }

    pub fn onde(mut self, onde: Onde) -> Self {
        self.onde = onde;
        self
    }
}

impl RenderOnce for TituloDeGrupo {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let cor = match self.onde {
            Onde::Painel => tema.texto.fraco,
            Onde::Chassi => tema.chassi.texto_medio,
            Onde::Placa => tema.sobre_acento,
        };
        com_estilo(div(), texto::ROTULO_PEQUENO)
            .id(self.nome.clone())
            .role(Role::Heading)
            .aria_label(self.nome.clone())
            .flex()
            .flex_none()
            .items_center()
            .h(px(altura::CONTROLE))
            .px(px(espaco::E8))
            .text_color(tinta(cor))
            .whitespace_nowrap()
            .child(self.nome)
    }
}

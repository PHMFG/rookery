use gpui::{App, Div, IntoElement, RenderOnce, SharedString, Styled, Window, div, px};
use gpui::{InteractiveElement, ParentElement, Role, StatefulInteractiveElement};
use rookery_tokens::{Color, height, space, stroke, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::Onde;

pub(crate) fn lugar_do_divisor() -> Div {
    div()
        .relative()
        .flex_none()
        .h(px(stroke::THIN))
        .my(px(space::S4))
}

pub(crate) fn lugar_do_titulo(cor: Color) -> Div {
    com_estilo(div(), text::LABEL_SMALL)
        .flex()
        .flex_none()
        .items_center()
        .h(px(height::CONTROL))
        .px(px(space::S8))
        .text_color(tinta(cor))
        .whitespace_nowrap()
}

#[derive(IntoElement)]
pub struct Divisor;

impl RenderOnce for Divisor {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        lugar_do_divisor().bg(tinta(cx.tema().border.subtle))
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
            Onde::Painel => tema.text.weak,
            Onde::Chassi => tema.chrome.text_medium,
            Onde::Placa => tema.on_accent,
        };
        lugar_do_titulo(cor)
            .id(self.nome.clone())
            .role(Role::Heading)
            .aria_label(self.nome.clone())
            .child(self.nome)
    }
}

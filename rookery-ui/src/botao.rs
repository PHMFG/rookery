use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{Cor, altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};

type AoClicar = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destaque {
    Primario,
    Secundario,
}

#[derive(IntoElement)]
pub struct Botao {
    id: ElementId,
    rotulo: SharedString,
    destaque: Destaque,
    ao_clicar: Option<AoClicar>,
}

struct Cores {
    fundo: Cor,
    hover: Cor,
    texto: Cor,
}

impl Botao {
    pub fn novo(id: impl Into<ElementId>, rotulo: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            rotulo: rotulo.into(),
            destaque: Destaque::Secundario,
            ao_clicar: None,
        }
    }

    pub fn destaque(mut self, destaque: Destaque) -> Self {
        self.destaque = destaque;
        self
    }

    pub fn ao_clicar(
        mut self,
        acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_clicar = Some(Box::new(acao));
        self
    }

    fn cores(&self, cx: &App) -> Cores {
        let tema = cx.tema();
        match self.destaque {
            Destaque::Primario => Cores {
                fundo: tema.acento,
                hover: tema.acento_hover,
                texto: tema.sobre_acento,
            },
            Destaque::Secundario => Cores {
                fundo: tema.fundo.controle,
                hover: tema.fundo.controle_hover,
                texto: tema.texto.forte,
            },
        }
    }
}

impl RenderOnce for Botao {
    fn render(self, _janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cores = self.cores(cx);
        let peca = com_estilo(div(), texto::ROTULO_MEDIO)
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .h(px(altura::CONTROLE))
            .px(px(espaco::E12))
            .rounded(px(raio::CONTROLE))
            .bg(tinta(cores.fundo))
            .text_color(tinta(cores.texto))
            .hover(|peca| peca.bg(tinta(cores.hover)))
            .child(self.rotulo);
        match self.ao_clicar {
            Some(acao) => peca.on_click(acao),
            None => peca,
        }
    }
}

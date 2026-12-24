use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, FocusHandle, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{Cor, altura, espaco, raio, texto};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Peca, Uso, alca};
use crate::icon::Icone;
use crate::motion::background::Tons;

pub(crate) type AoClicar = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destaque {
    Primario,
    Secundario,
    Fantasma,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tamanho {
    Medio,
    Grande,
}

impl Tamanho {
    fn altura(self) -> f32 {
        match self {
            Self::Medio => altura::CONTROLE,
            Self::Grande => altura::CONTROLE_GRANDE,
        }
    }
}

#[derive(IntoElement)]
pub struct Botao {
    id: ElementId,
    rotulo: SharedString,
    destaque: Destaque,
    tamanho: Tamanho,
    icone: Option<Icone>,
    uso: Uso,
    foco: Option<FocusHandle>,
    ao_clicar: Option<AoClicar>,
}

struct Cores {
    fundo: Option<Cor>,
    hover: Cor,
    bicada: Cor,
    texto: Cor,
}

impl Botao {
    pub fn novo(id: impl Into<ElementId>, rotulo: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            rotulo: rotulo.into(),
            destaque: Destaque::Secundario,
            tamanho: Tamanho::Medio,
            icone: None,
            uso: Uso::Livre,
            foco: None,
            ao_clicar: None,
        }
    }

    pub fn destaque(mut self, destaque: Destaque) -> Self {
        self.destaque = destaque;
        self
    }

    pub fn tamanho(mut self, tamanho: Tamanho) -> Self {
        self.tamanho = tamanho;
        self
    }

    pub fn icone(mut self, icone: Icone) -> Self {
        self.icone = Some(icone);
        self
    }

    pub fn desativado(mut self, motivo: impl Into<SharedString>) -> Self {
        self.uso = Uso::Desativado(motivo.into());
        self
    }

    pub fn foco(mut self, foco: &FocusHandle) -> Self {
        self.foco = Some(foco.clone());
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
                fundo: Some(tema.acento),
                hover: tema.acento_hover,
                bicada: tema.acento,
                texto: tema.sobre_acento,
            },
            Destaque::Secundario => Cores {
                fundo: Some(tema.fundo.controle),
                hover: tema.fundo.controle_hover,
                bicada: tema.fundo.controle,
                texto: tema.texto.forte,
            },
            Destaque::Fantasma => Cores {
                fundo: None,
                hover: tema.fundo.controle,
                bicada: tema.fundo.controle_hover,
                texto: tema.texto.forte,
            },
        }
    }
}

impl RenderOnce for Botao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let cores = self.cores(cx);
        let foco = match self.foco {
            Some(foco) => foco,
            None => alca(&self.id, janela, cx),
        };
        let respiro_da_esquerda = match self.icone {
            Some(_) => espaco::E8,
            None => espaco::E12,
        };
        let livre = self.uso.livre();
        Peca::nova(self.id, Role::Button, self.rotulo.clone(), raio::CONTROLE)
            .tons(Tons {
                repouso: cores.fundo,
                hover: Some(cores.hover),
                bicada: Some(cores.bicada),
            })
            .montar_com_foco(
                com_estilo(div(), texto::ROTULO_MEDIO),
                &self.uso,
                &foco,
                janela,
                cx,
            )
            .flex()
            .flex_none()
            .items_center()
            .gap(px(espaco::E4))
            .h(px(self.tamanho.altura()))
            .pl(px(respiro_da_esquerda))
            .pr(px(espaco::E12))
            .rounded(px(raio::CONTROLE))
            .whitespace_nowrap()
            .text_color(tinta(cores.texto))
            .children(self.icone.map(|icone| icone.desenhar(cores.texto)))
            .child(self.rotulo)
            .when_some(self.ao_clicar.filter(|_| livre), |peca, acao| {
                peca.on_click(acao)
            })
    }
}

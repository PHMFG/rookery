use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ClickEvent, ElementId, ExternalPaths, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{altura, espaco, raio, texto};

use crate::aparencia::{ComTema, com_estilo, tinta};
use crate::botao::AoClicar;
use crate::icone::Icone;
use crate::medida;
use crate::mosaico::ItensArrastados;
use crate::peca::{Estado, Onde, Peca, Uso};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NivelDaBarra {
    #[default]
    Primeiro,
    Segundo,
}

type AoReceber = Box<dyn Fn(&ItensArrastados, &mut Window, &mut App)>;
pub(crate) type AoSoltar = Box<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ItemDeNavegacao {
    id: ElementId,
    nome: SharedString,
    icone: Icone,
    contagem: Option<SharedString>,
    nivel: NivelDaBarra,
    estado: Estado,
    ao_clicar: Option<AoClicar>,
    ao_soltar: Option<AoSoltar>,
    ao_receber: Option<AoReceber>,
}

impl ItemDeNavegacao {
    pub fn novo(id: impl Into<ElementId>, icone: Icone, nome: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            icone,
            contagem: None,
            nivel: NivelDaBarra::Primeiro,
            estado: Estado::Comum,
            ao_clicar: None,
            ao_soltar: None,
            ao_receber: None,
        }
    }

    pub fn contagem(mut self, contagem: impl Into<SharedString>) -> Self {
        self.contagem = Some(contagem.into());
        self
    }

    pub fn nivel(mut self, nivel: NivelDaBarra) -> Self {
        self.nivel = nivel;
        self
    }

    pub fn estado(mut self, estado: Estado) -> Self {
        self.estado = estado;
        self
    }

    pub fn ao_clicar(
        mut self,
        acao: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_clicar = Some(Box::new(acao));
        self
    }

    pub fn ao_soltar(mut self, acao: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> Self {
        self.ao_soltar = Some(Box::new(acao));
        self
    }

    pub fn ao_receber(
        mut self,
        acao: impl Fn(&ItensArrastados, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.ao_receber = Some(Box::new(acao));
        self
    }
}

impl RenderOnce for ItemDeNavegacao {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let ativo = self.estado == Estado::Ativo;
        let (estilo, cor, cor_do_icone, cor_da_contagem, icone) = if ativo {
            (
                texto::ROTULO_MEDIO,
                tema.texto.forte,
                tema.texto_acento,
                tema.chassi.ativo_contagem,
                self.icone.cheio(),
            )
        } else {
            (
                texto::CORPO_MEDIO,
                tema.chassi.texto,
                tema.chassi.texto,
                tema.chassi.texto_medio,
                self.icone,
            )
        };
        let recuo = match self.nivel {
            NivelDaBarra::Primeiro => espaco::E4,
            NivelDaBarra::Segundo => medida::RECUO_DO_SEGUNDO_NIVEL,
        };
        Peca::nova(self.id, Role::Button, self.nome.clone(), raio::CONTROLE)
            .onde(if ativo { Onde::Painel } else { Onde::Chassi })
            .montar(com_estilo(div(), estilo), &Uso::Livre, janela, cx)
            .aria_selected(ativo)
            .when_some(self.contagem.clone(), |peca, contagem| {
                peca.aria_value(contagem)
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(px(espaco::E4))
            .w_full()
            .h(px(altura::CONTROLE))
            .pl(px(recuo))
            .pr(px(espaco::E8))
            .rounded(px(raio::CONTROLE))
            .text_color(tinta(cor))
            .map(|peca| {
                if ativo {
                    peca.bg(tinta(tema.chassi.ativo))
                } else {
                    peca.hover(|peca| peca.bg(tinta(tema.chassi.hover)))
                }
            })
            .child(icone.desenhar(cor_do_icone))
            .child(div().flex_1().min_w_0().truncate().child(self.nome))
            .children(self.contagem.map(|contagem| {
                com_estilo(div(), texto::ROTULO_PEQUENO)
                    .flex_none()
                    .text_color(tinta(cor_da_contagem))
                    .child(contagem)
            }))
            .when_some(self.ao_clicar, |peca, acao| peca.on_click(acao))
            .when_some(self.ao_receber, |peca, acao| {
                peca.drag_over::<ItensArrastados>(move |estilo, _, _, _| {
                    estilo.bg(tinta(tema.chassi.hover))
                })
                .on_drop(acao)
            })
            .when_some(self.ao_soltar, |peca, acao| {
                peca.drag_over::<ExternalPaths>(move |estilo, _, _, _| {
                    estilo.bg(tinta(tema.chassi.hover))
                })
                .on_drop(move |caminhos: &ExternalPaths, janela, cx| {
                    acao(caminhos.paths(), janela, cx);
                })
            })
    }
}

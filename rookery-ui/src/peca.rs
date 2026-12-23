use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement, ParentElement, Role, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::Cor;

use crate::aparencia::{ComTema, Papel, papel, tinta};
use crate::dica::Dica;
use crate::medida;
use crate::movimento::fundo::{Fundo, Tons};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Onde {
    #[default]
    Painel,
    Chassi,
    Placa,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Estado {
    #[default]
    Comum,
    Ativo,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Uso {
    #[default]
    Livre,
    Desativado(SharedString),
}

impl From<bool> for Estado {
    fn from(ativo: bool) -> Self {
        if ativo { Self::Ativo } else { Self::Comum }
    }
}

impl Uso {
    pub fn livre(&self) -> bool {
        matches!(self, Self::Livre)
    }
}

pub(crate) struct Peca {
    pub id: ElementId,
    pub papel: Role,
    pub nome: SharedString,
    pub raio: f32,
    pub onde: Onde,
    pub recuo_do_anel: f32,
    pub tons: Option<Tons>,
}

impl Peca {
    pub fn nova(
        id: impl Into<ElementId>,
        papel: Role,
        nome: impl Into<SharedString>,
        raio: f32,
    ) -> Self {
        Self {
            id: id.into(),
            papel,
            nome: nome.into(),
            raio,
            onde: Onde::Painel,
            recuo_do_anel: 0.0,
            tons: None,
        }
    }

    pub fn tons(mut self, tons: Tons) -> Self {
        self.tons = Some(tons);
        self
    }

    pub fn recuar_anel(mut self, recuo: f32) -> Self {
        self.recuo_do_anel = recuo;
        self
    }

    pub fn onde(mut self, onde: Onde) -> Self {
        self.onde = onde;
        self
    }

    pub fn montar(self, base: Div, uso: &Uso, janela: &mut Window, cx: &mut App) -> Stateful<Div> {
        let foco = alca(&self.id, janela, cx);
        self.montar_com_foco(base, uso, &foco, janela, cx)
    }

    pub fn montar_com_foco(
        self,
        base: Div,
        uso: &Uso,
        foco: &FocusHandle,
        janela: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let fundo = self.tons.map(|tons| {
            let tons = match uso {
                Uso::Livre => tons,
                Uso::Desativado(_) => Tons {
                    repouso: tons.repouso,
                    ..Tons::default()
                },
            };
            Fundo::novo(parte(&self.id, "fundo"), self.raio, tons)
        });
        let peca = base
            .relative()
            .children(fundo)
            .id(self.id)
            .role(self.papel)
            .aria_label(self.nome);
        match uso {
            Uso::Livre if papel(cx) == Some(Papel::Fantasma) => peca,
            Uso::Livre => peca
                .track_focus(foco)
                .when(foco_visivel(foco, janela), |peca| {
                    peca.child(
                        div()
                            .absolute()
                            .inset(px(self.recuo_do_anel))
                            .child(contorno(self.raio, self.onde, janela, cx)),
                    )
                }),
            Uso::Desativado(motivo) => desativar(peca, motivo.clone()),
        }
    }
}

pub(crate) fn desativar(peca: Stateful<Div>, motivo: SharedString) -> Stateful<Div> {
    peca.opacity(medida::DESATIVADO)
        .aria_description(motivo.clone())
        .a11y_synthetic_children(|arvore| arvore.parent_node().set_disabled())
        .tooltip(Dica::nova(motivo).ao_passar())
}

pub(crate) fn com_alvo_minimo(peca: Stateful<Div>, altura: f32) -> Stateful<Div> {
    let sobra = (medida::ALVO_MINIMO - altura) / 2.0;
    peca.p(px(sobra)).m(px(-sobra))
}

pub(crate) fn alca(id: &ElementId, janela: &mut Window, cx: &mut App) -> FocusHandle {
    janela
        .use_keyed_state(parte(id, "foco"), cx, |_, cx| {
            cx.focus_handle().tab_stop(true)
        })
        .read(cx)
        .clone()
}

pub(crate) fn parte(id: &ElementId, nome: &'static str) -> ElementId {
    ElementId::NamedChild(Arc::new(id.clone()), nome.into())
}

pub(crate) fn foco_visivel(foco: &FocusHandle, janela: &Window) -> bool {
    foco.is_focused(janela) && janela.last_input_was_keyboard()
}

pub(crate) fn contorno(raio: f32, onde: Onde, janela: &Window, cx: &App) -> Div {
    let tema = cx.tema();
    match onde {
        Onde::Painel => anel(raio, cor_do_anel(janela, cx)),
        Onde::Chassi => contorno_interno(raio, tema.chassi.texto),
        Onde::Placa => contorno_interno(raio, tema.sobre_acento),
    }
}

pub(crate) fn cor_do_anel(janela: &Window, cx: &App) -> Cor {
    let tema = cx.tema();
    if janela.is_window_active() {
        tema.texto_acento
    } else {
        tema.borda.forte
    }
}

pub(crate) fn anel(raio: f32, cor: Cor) -> Div {
    let fora = medida::ANEL + medida::FOLGA_DO_ANEL;
    div()
        .absolute()
        .inset(px(-fora))
        .rounded(px(raio + fora))
        .border(px(medida::ANEL))
        .border_color(tinta(cor))
}

pub(crate) fn contorno_interno(raio: f32, cor: Cor) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(raio))
        .border(px(medida::ANEL))
        .border_color(tinta(cor))
}

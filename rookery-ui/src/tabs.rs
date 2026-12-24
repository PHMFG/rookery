use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use rookery_tokens::{height, radius, space, text};

use crate::appearance::{ComTema, com_estilo, tinta};
use crate::control::{Peca, Uso, parte};
use crate::motion::background::{Fundo, Tons};
use crate::motion::leap::Salto;
use crate::segmented_control::{AoEscolher, com_setas};

#[derive(IntoElement)]
pub struct Abas {
    id: ElementId,
    nome: SharedString,
    escolhida: usize,
    abas: Vec<SharedString>,
    ao_escolher: Option<AoEscolher>,
}

impl Abas {
    pub fn novas(
        id: impl Into<ElementId>,
        nome: impl Into<SharedString>,
        escolhida: usize,
    ) -> Self {
        Self {
            id: id.into(),
            nome: nome.into(),
            escolhida,
            abas: Vec::new(),
            ao_escolher: None,
        }
    }

    pub fn aba(mut self, nome: impl Into<SharedString>) -> Self {
        self.abas.push(nome.into());
        self
    }

    pub fn ao_escolher(mut self, acao: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.ao_escolher = Some(Rc::new(acao));
        self
    }
}

impl RenderOnce for Abas {
    fn render(self, janela: &mut Window, cx: &mut App) -> impl IntoElement {
        let tema = cx.tema();
        let total = self.abas.len();
        let escolhida = self.escolhida;
        let acao = self.ao_escolher;
        let salto = Salto::da(parte(&self.id, "salto"), janela, cx);
        let abas: Vec<_> = self
            .abas
            .into_iter()
            .enumerate()
            .map(|(indice, nome)| {
                let ativa = indice == escolhida;
                let (estilo, cor) = if ativa {
                    (text::LABEL_MEDIUM, tema.text.strong)
                } else {
                    (text::BODY_MEDIUM, tema.text.medium)
                };
                com_estilo(div(), estilo)
                    .id(("aba", indice))
                    .role(Role::Tab)
                    .aria_label(nome.clone())
                    .aria_selected(ativa)
                    .aria_position_in_set(indice + 1)
                    .aria_size_of_set(total)
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(height::CONTROL))
                    .px(px(space::S12))
                    .relative()
                    .text_color(tinta(cor))
                    .whitespace_nowrap()
                    .child(salto.medir_opcao(indice))
                    .map(|peca| {
                        if ativa {
                            peca.aria_active_descendant()
                        } else {
                            peca.child(Fundo::novo(
                                ("hover", indice).into(),
                                radius::CONTROL,
                                Tons {
                                    hover: Some(tema.background.inset),
                                    ..Tons::default()
                                },
                            ))
                        }
                    })
                    .child(nome)
                    .when_some(acao.clone(), |peca, acao| {
                        peca.on_click(move |_, janela, cx| acao(indice, janela, cx))
                    })
            })
            .collect();
        Peca::nova(self.id, Role::TabList, self.nome, radius::CONTROL)
            .montar(div(), &Uso::Livre, janela, cx)
            .flex()
            .flex_none()
            .gap(px(space::S4))
            .rounded(px(radius::CONTROL))
            .child(salto.marca(escolhida, radius::CONTROL, tema.background.control))
            .children(abas)
            .when_some(acao, |peca, acao| {
                peca.on_key_down(com_setas(escolhida, total, acao))
            })
    }
}
